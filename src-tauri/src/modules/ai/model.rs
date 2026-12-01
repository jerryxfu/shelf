//! A model to ask, on a server that speaks the OpenAI chat protocol: LM Studio, Ollama, llama.cpp's server and
//! others all do.
//!
//! One kind of request is sent: `POST /v1/chat/completions` with the shape the answer must have, as a JSON schema.
//! The schema is what keeps a model that "thinks" from thinking: its answer has to be the JSON from the first
//! letter. On LM Studio 0.4.28, Qwen3.6 35B answered in under 2 seconds this way, and Gemma 4 26B in under 1. The
//! other ways tried there (`reasoning_effort`, `enable_thinking`, `/no_think`, LM Studio's own `"reasoning": "off"`)
//! did not switch Qwen's thinking off.

use std::time::Duration;

use serde_json::{Value, json};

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
    /// The shape of the answer, as a JSON schema.
    pub shape: Value,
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
                Some(&model.request(question).to_string()),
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

    /// The request for a question.
    fn request(&self, question: &Question) -> Value {
        let mut request = json!({
            "messages": [
                { "role": "system", "content": question.task },
                { "role": "user", "content": question.about },
            ],
            "max_tokens": question.most_tokens,
            // The same answer every time for the same question.
            "temperature": 0,
            "response_format": {
                "type": "json_schema",
                "json_schema": { "name": "answer", "strict": true, "schema": question.shape },
            },
            "ttl": KEEP_LOADED,
        });
        if !self.name.is_empty() {
            request["model"] = json!(self.name);
        }
        request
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
    use super::{
        super::http::tests::{ok, serve_once},
        *,
    };

    fn question() -> Question {
        Question {
            task: "Sort the file.".to_owned(),
            about: "File: lab.pdf".to_owned(),
            shape: json!({ "type": "object" }),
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
        assert_eq!(body["response_format"]["json_schema"]["schema"]["type"], "object");

        // With no name, none is sent: the server picks.
        let unnamed = Model {
            server: String::new(),
            name: String::new(),
        };
        assert!(unnamed.request(&question()).get("model").is_none());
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
