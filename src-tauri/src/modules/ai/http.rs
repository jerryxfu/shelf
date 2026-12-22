//! A very small HTTP client: one request, one answer, over plain `http://`.
//!
//! The model server is meant to run on this machine and speaks plain HTTP, so Rust's standard library is enough and
//! no library is added. One on another machine works too, and the AI page then says that files are sent there.

use std::{
    fmt,
    io::{self, Read, Write},
    net::{IpAddr, TcpStream, ToSocketAddrs},
    time::Duration,
};

/// How long to wait for the server to take the connection. A server that is not running refuses at once.
const CONNECT: Duration = Duration::from_secs(2);

/// Why a request gave no answer to use.
#[derive(Debug, PartialEq)]
pub enum Error {
    /// The address is not one this client can call. The text says why.
    Address(String),
    /// Nothing answers at the address: no server runs there, or it took too long.
    NoAnswer,
    /// The server answered with an error. Its status, and the start of what it said.
    Refused(u16, String),
    /// The answer could not be read.
    Unreadable(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Address(why) => write!(f, "{why}"),
            Self::NoAnswer => write!(f, "No answer at this address."),
            Self::Refused(status, said) => write!(f, "The server refused ({status}): {said}"),
            Self::Unreadable(why) => write!(f, "The server's answer could not be read: {why}"),
        }
    }
}

/// An address as `http://localhost:1234`, taken apart.
#[derive(Debug, PartialEq)]
struct Address {
    host: String,
    port: u16,
    /// What comes after the port, with no `/` at its end. Empty most of the time.
    base: String,
}

fn address(server: &str) -> Result<Address, Error> {
    let server = server.trim();
    let Some(rest) = server.strip_prefix("http://") else {
        return Err(Error::Address(
            "The address must start with http://, as http://localhost:1234.".to_owned(),
        ));
    };
    let (place, base) = match rest.find('/') {
        Some(slash) => (&rest[..slash], rest[slash..].trim_end_matches('/')),
        None => (rest, ""),
    };
    let (host, port) = match place.rsplit_once(':') {
        Some((host, port)) => (
            host,
            port.parse()
                .map_err(|_| Error::Address(format!("{port} is not a port number.")))?,
        ),
        None => (place, 80),
    };
    if host.is_empty() {
        return Err(Error::Address("The address names no machine.".to_owned()));
    }
    Ok(Address {
        host: host.to_owned(),
        port,
        base: base.to_owned(),
    })
}

/// Whether `server` is on another machine: what is asked there leaves this one. An address that cannot be called is
/// not, as nothing is sent. This machine's own name on the network counts as another machine.
pub fn is_elsewhere(server: &str) -> bool {
    let Ok(at) = address(server) else {
        return false;
    };
    let host = at.host.trim_matches(['[', ']']);
    let here = host.eq_ignore_ascii_case("localhost") || host.parse().is_ok_and(|ip: IpAddr| ip.is_loopback());
    !here
}

/// Sends one request to `server` and gives the body of the answer. With a `body` it is a POST of JSON, without one a
/// GET. `wait` is how long the server may stay silent before the request is given up.
///
/// Call it away from the main thread: it waits.
pub fn send(server: &str, path: &str, body: Option<&str>, wait: Duration) -> Result<String, Error> {
    let at = address(server)?;
    let mut stream = connect(&at)?;
    let _ = stream.set_read_timeout(Some(wait));
    let _ = stream.set_write_timeout(Some(wait));

    let method = if body.is_some() { "POST" } else { "GET" };
    let body = body.unwrap_or_default();
    // `Connection: close` has the server end the connection after its answer, so reading to the end reads it all.
    let request = format!(
        "{method} {}{path} HTTP/1.1\r\nHost: {}:{}\r\nAccept: application/json\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        at.base,
        at.host,
        at.port,
        body.len(),
    );
    stream.write_all(request.as_bytes()).map_err(|_| Error::NoAnswer)?;

    let mut answer = Vec::new();
    match stream.read_to_end(&mut answer) {
        Ok(_) => {}
        // The server went silent for longer than `wait`.
        Err(error) if matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {
            return Err(Error::NoAnswer);
        }
        Err(error) => return Err(Error::Unreadable(error.to_string())),
    }
    read(&answer)
}

/// Tries each address the host's name stands for: `localhost` is two, the old kind and the new.
fn connect(at: &Address) -> Result<TcpStream, Error> {
    let addresses = (at.host.as_str(), at.port)
        .to_socket_addrs()
        .map_err(|_| Error::NoAnswer)?;
    for address in addresses {
        if let Ok(stream) = TcpStream::connect_timeout(&address, CONNECT) {
            return Ok(stream);
        }
    }
    Err(Error::NoAnswer)
}

/// The body of an answer, from everything the server sent.
fn read(answer: &[u8]) -> Result<String, Error> {
    let unreadable = |why: &str| Error::Unreadable(why.to_owned());
    let end = (answer.windows(4))
        .position(|bytes| bytes == b"\r\n\r\n")
        .ok_or_else(|| unreadable("it has no headers"))?;
    let head = String::from_utf8_lossy(&answer[..end]);
    let mut lines = head.split("\r\n");
    // `HTTP/1.1 200 OK`
    let status: u16 = (lines.next())
        .and_then(|line| line.split(' ').nth(1))
        .and_then(|status| status.parse().ok())
        .ok_or_else(|| unreadable("it has no status"))?;
    let chunked = lines.any(|line| {
        let line = line.to_ascii_lowercase();
        line.starts_with("transfer-encoding:") && line.contains("chunked")
    });

    let body = &answer[end + 4..];
    let body = if chunked {
        unchunk(body).ok_or_else(|| unreadable("its pieces do not add up"))?
    } else {
        body.to_vec()
    };
    let body = String::from_utf8_lossy(&body).into_owned();
    if (200..300).contains(&status) {
        Ok(body)
    } else {
        Err(Error::Refused(status, body.chars().take(200).collect()))
    }
}

/// A body sent in pieces, put back together. Each piece comes after a line that says its length in hexadecimal, and
/// a piece of length 0 ends the body.
fn unchunk(mut rest: &[u8]) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let line_end = rest.windows(2).position(|bytes| bytes == b"\r\n")?;
        let line = std::str::from_utf8(&rest[..line_end]).ok()?;
        // Anything after a `;` on that line is a note for the client, of no use here.
        let length = usize::from_str_radix(line.split(';').next()?.trim(), 16).ok()?;
        rest = &rest[line_end + 2..];
        if length == 0 {
            return Some(body);
        }
        body.extend_from_slice(rest.get(..length)?);
        rest = rest.get(length + 2..)?;
    }
}

#[cfg(test)]
pub mod tests {
    use std::{net::TcpListener, thread};

    use super::*;

    /// A server that takes one request and answers with `answer`, as it is. Gives its address, and the request it
    /// got once it has answered.
    pub fn serve_once(answer: impl Into<String>) -> (String, thread::JoinHandle<String>) {
        let answer = answer.into();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = format!("http://{}", listener.local_addr().unwrap());
        let served = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut buffer = [0; 1024];
            // Until the whole request is here: its headers, then as many bytes as they announce.
            loop {
                let read = stream.read(&mut buffer).unwrap();
                request.extend_from_slice(&buffer[..read]);
                let text = String::from_utf8_lossy(&request);
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let length: usize = (head.lines())
                        .find_map(|line| line.strip_prefix("Content-Length: "))
                        .map_or(0, |length| length.parse().unwrap());
                    if body.len() >= length {
                        break;
                    }
                }
                if read == 0 {
                    break;
                }
            }
            stream.write_all(answer.as_bytes()).unwrap();
            String::from_utf8(request).unwrap()
        });
        (server, served)
    }

    /// An answer that went well, with `body` in it.
    pub fn ok(body: &str) -> String {
        format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len())
    }

    const WAIT: Duration = Duration::from_secs(5);

    #[test]
    fn a_request_reaches_the_server_whole_and_its_answer_comes_back() {
        let (server, served) = serve_once(ok("{\"ok\":true}"));

        let answer = send(&server, "/v1/chat/completions", Some("{\"é\":1}"), WAIT);

        assert_eq!(answer.unwrap(), "{\"ok\":true}");
        let request = served.join().unwrap();
        assert!(
            request.starts_with("POST /v1/chat/completions HTTP/1.1\r\n"),
            "{request}"
        );
        // The length is in bytes, not in letters: `é` is two.
        assert!(request.contains("\r\nContent-Length: 8\r\n"), "{request}");
        assert!(request.ends_with("\r\n\r\n{\"é\":1}"), "{request}");
    }

    #[test]
    fn an_answer_sent_in_pieces_is_put_back_together() {
        let (server, served) = serve_once(
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n6\r\n{\"data\r\n5;note\r\n\":[]}\r\n0\r\n\r\n",
        );

        assert_eq!(send(&server, "/v1/models", None, WAIT).unwrap(), "{\"data\":[]}");
        assert!(served.join().unwrap().starts_with("GET /v1/models HTTP/1.1\r\n"));
    }

    #[test]
    fn a_server_that_is_not_there_or_says_no_is_told_apart() {
        // A port that was just free: nothing listens on it now.
        let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert_eq!(
            send(&format!("http://{free}"), "/v1/models", None, WAIT),
            Err(Error::NoAnswer)
        );

        let (server, _served) = serve_once("HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\n\r\nnot here.");
        assert_eq!(
            send(&server, "/v1/models", None, WAIT),
            Err(Error::Refused(404, "not here.".to_owned()))
        );
    }

    #[test]
    fn a_server_on_another_machine_is_told_from_one_here() {
        for here in [
            "http://localhost:1234",
            "http://LOCALHOST",
            "http://127.0.0.1:80/v1",
            "http://[::1]:1234",
        ] {
            assert!(!is_elsewhere(here), "{here}");
        }
        for elsewhere in [
            "http://192.168.1.20:1234",
            "http://localhost.example.com",
            "http://127.0.0.1.example.com",
        ] {
            assert!(is_elsewhere(elsewhere), "{elsewhere}");
        }
        assert!(!is_elsewhere("https://example.com"));
    }

    #[test]
    fn only_a_plain_http_address_is_called() {
        assert_eq!(
            address("http://localhost:1234/").unwrap(),
            Address {
                host: "localhost".to_owned(),
                port: 1234,
                base: String::new()
            }
        );
        assert_eq!(address(" http://10.0.0.5/lm ").unwrap().base, "/lm");
        assert_eq!(address("http://10.0.0.5/lm").unwrap().port, 80);
        for refused in [
            "https://api.example.com",
            "localhost:1234",
            "http://:1234",
            "http://localhost:lots",
        ] {
            assert!(matches!(address(refused), Err(Error::Address(_))), "{refused}");
        }
    }
}
