//! A model to ask, on a server that speaks the OpenAI chat protocol: LM Studio, Ollama, llama.cpp's server and
//! others all do.
//!
//! One kind of request is sent: `POST /v1/chat/completions` with the shape the answer must have, as a JSON schema.
//! The schema is what keeps a model that "thinks" from thinking: its answer has to be the JSON from the first
//! letter. On LM Studio 0.4.28, Qwen3.6 35B answered in under 2 seconds this way, and Gemma 4 26B in under 1. The
//! other ways tried there (`reasoning_effort`, `enable_thinking`, `/no_think`, LM Studio's own `"reasoning": "off"`)
//! did not switch Qwen's thinking off.

use std::time::Duration;

use serde::{Serialize, Serializer};
use serde_json::Value;

use super::http::{self, Error};

/// How long the list of models may take.
const LIST_WAIT: Duration = Duration::from_secs(3);
/// How long an answer may take. The first question can find the model not loaded yet: a large one takes half a
/// minute to load.
const ANSWER_WAIT: Duration = Duration::from_secs(120);
/// How long the server keeps a model it loaded for this question, in seconds, once nothing asks any more. LM Studio
/// reads it. Other servers pass over it.
const KEEP_LOADED: u32 = 300;

/// A model to ask.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    /// The server's address, as `http://localhost:1234`.
    pub server: String,
    /// The model's name on that server. Empty: the model that is loaded, or else the first on the server's list.
    pub name: String,
}

/// A question for a model.
pub struct Question {
    /// What the model is to do, the same for every question of its kind.
    pub task: String,
    /// What this question is about.
    pub about: String,
    /// The fields of the answer, in the order the model is to write them: each one's name, and what it may be, as
    /// a JSON schema. The order counts: a model writes its answer from left to right, so what it wrote first is
    /// what it goes by for the rest.
    pub fields: Vec<(&'static str, Value)>,
    /// The most tokens the answer may take. A token is about three quarters of a word.
    pub most_tokens: u32,
}

impl Model {
    /// Asks the model, and gives its answer as text: JSON of the shape asked for, when the server holds to it.
    ///
    /// Call it away from the main thread: it waits for the answer.
    pub fn ask(&self, question: &Question) -> Result<String, Error> {
        let send = |model: &Self| {
            http::send(
                &model.server,
                "/v1/chat/completions",
                Some(&model.request(question)),
                ANSWER_WAIT,
            )
        };
        let answer = match send(self) {
            // With no model named, LM Studio asks the one that is loaded, and refuses when none is: it unloads a
            // model nobody has asked for a few minutes. The first model on its list is then asked by name, which
            // loads it.
            Err(Error::Refused(..)) if self.name.is_empty() => {
                let first = models(&self.server)?.into_iter().next();
                let name = first.ok_or_else(|| Error::Unreadable("the server has no model".to_owned()))?;
                send(&Self {
                    server: self.server.clone(),
                    name,
                })
            }
            answer => answer,
        }?;
        said(&answer)
    }

    /// The request for a question, as the JSON text to send.
    fn request(&self, question: &Question) -> String {
        let request = Request {
            model: (!self.name.is_empty()).then_some(&self.name),
            messages: [
                Message {
                    role: "system",
                    content: &question.task,
                },
                Message {
                    role: "user",
                    content: &question.about,
                },
            ],
            max_tokens: question.most_tokens,
            // The same answer every time for the same question.
            temperature: 0,
            response_format: Format {
                kind: "json_schema",
                json_schema: Shape {
                    name: "answer",
                    strict: true,
                    schema: Schema {
                        kind: "object",
                        properties: InOrder(&question.fields),
                        required: question.fields.iter().map(|(name, _)| *name).collect(),
                    },
                },
            },
            ttl: KEEP_LOADED,
        };
        // These types are made of texts and numbers only, which can always be written as JSON.
        serde_json::to_string(&request).expect("a request can be written as JSON")
    }
}

// The request, piece by piece, as the OpenAI chat protocol names them. `Serialize` writes each as JSON. They are
// written out as types, and not with `json!`, for one reason: `json!` sorts the names in a JSON object by the
// alphabet, and the fields of the answer must stay in the order the question gives them.

#[derive(Serialize)]
struct Request<'a> {
    /// Left out when no model is named: the server then picks.
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<&'a String>,
    messages: [Message<'a>; 2],
    max_tokens: u32,
    temperature: u8,
    response_format: Format<'a>,
    ttl: u32,
}

#[derive(Serialize)]
struct Message<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Serialize)]
struct Format<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    json_schema: Shape<'a>,
}

#[derive(Serialize)]
struct Shape<'a> {
    name: &'a str,
    strict: bool,
    schema: Schema<'a>,
}

#[derive(Serialize)]
struct Schema<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    properties: InOrder<'a>,
    required: Vec<&'a str>,
}

/// The fields of an answer, written as one JSON object in the order they are given.
struct InOrder<'a>(&'a [(&'static str, Value)]);

impl Serialize for InOrder<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(name, kind)| (name, kind)))
    }
}

/// What the model said, from the server's answer.
fn said(answer: &str) -> Result<String, Error> {
    let unreadable = |why: &str| Error::Unreadable(why.to_owned());
    let answer: Value = serde_json::from_str(answer).map_err(|error| Error::Unreadable(error.to_string()))?;
    let message = &answer["choices"][0]["message"];
    // LM Studio files what a thinking model says under "reasoning_content", even when the schema left it no room
    // to think: the answer is there, and "content" is empty.
    let text = ["content", "reasoning_content"]
        .iter()
        .filter_map(|key| message[key].as_str())
        .find(|text| !text.trim().is_empty());
    text.map(str::to_owned)
        .ok_or_else(|| unreadable("the model said nothing"))
}

/// The names of the models the server offers, in its order. Models that only turn text into numbers ("embedding"
/// models) are left out: they cannot answer.
///
/// Call it away from the main thread.
pub fn models(server: &str) -> Result<Vec<String>, Error> {
    let answer = http::send(server, "/v1/models", None, LIST_WAIT)?;
    let answer: Value = serde_json::from_str(&answer).map_err(|error| Error::Unreadable(error.to_string()))?;
    let list = answer["data"]
        .as_array()
        .ok_or_else(|| Error::Unreadable("it lists no models".to_owned()))?;
    Ok(list
        .iter()
        .filter_map(|model| model["id"].as_str())
        .filter(|name| !name.to_lowercase().contains("embed"))
        .map(str::to_owned)
        .collect())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        super::http::tests::{ok, serve_once},
        *,
    };

    fn question() -> Question {
        Question {
            task: "Sort the file.".to_owned(),
            about: "File: lab.pdf".to_owned(),
            fields: vec![
                ("reason", json!({ "type": "string" })),
                ("folder", json!({ "type": "integer" })),
            ],
            most_tokens: 120,
        }
    }

    #[test]
    fn a_question_is_one_chat_request_with_the_shape_of_the_answer() {
        let (server, served) = serve_once(ok(r#"{"choices":[{"message":{"content":"{\"folder\": 4}"}}]}"#));
        let model = Model {
            server,
            name: "small-one".to_owned(),
        };

        assert_eq!(model.ask(&question()).unwrap(), "{\"folder\": 4}");

        let request = served.join().unwrap();
        let body: Value = serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(body["model"], "small-one");
        assert_eq!(body["messages"][0]["content"], "Sort the file.");
        assert_eq!(body["messages"][1]["content"], "File: lab.pdf");
        assert_eq!(body["max_tokens"], 120);
        // The fields of the answer are in the question's order, not the alphabet's: the model is to say why
        // before it picks.
        assert!(
            request.contains(
                r#""schema":{"type":"object","properties":{"reason":{"type":"string"},"folder":{"type":"integer"}},"required":["reason","folder"]}"#
            ),
            "{request}"
        );

        // With no name, none is sent: the server picks.
        let unnamed = Model {
            server: String::new(),
            name: String::new(),
        };
        assert!(!unnamed.request(&question()).contains("\"model\""));
    }

    #[test]
    fn the_answer_of_a_thinking_model_is_found_where_lm_studio_puts_it() {
        let thinking = r#"{"choices":[{"message":{"content":"","reasoning_content":"{\"folder\": 4}"}}]}"#;
        assert_eq!(said(thinking).unwrap(), "{\"folder\": 4}");

        let silent = r#"{"choices":[{"message":{"content":""}}]}"#;
        assert!(matches!(said(silent), Err(Error::Unreadable(_))));
    }

    #[test]
    fn the_models_that_cannot_answer_are_left_out_of_the_list() {
        let (server, _served) = serve_once(ok(
            r#"{"data":[{"id":"gemma-4-e4b"},{"id":"text-embedding-nomic"},{"id":"qwen3.5-4b"}]}"#,
        ));

        assert_eq!(models(&server).unwrap(), ["gemma-4-e4b", "qwen3.5-4b"]);
    }
}
