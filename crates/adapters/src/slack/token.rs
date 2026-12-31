//! The token of Slack, as it is in the secret store. Some tokens end after hours, and come with a second
//! one that gets the next.

use super::Failure;
use super::api::Api;
use serde_json::{Value, json};

/// Slack says 12 hours. It counts only when an answer leaves the time out.
const LIFE: i64 = 12 * 3600;
/// A token this close to its end is replaced, so it does not end during a call.
const EARLY: i64 = 5 * 60;

#[derive(Clone, PartialEq)]
pub struct Token {
    pub access: String,
    /// What gets the next token, and the end of this one, in seconds since 1970.
    next: Option<(String, i64)>,
}

impl Token {
    /// From the answer of Slack. The token of a person is in a part of its own, or at the top.
    pub fn of_answer(answer: &Value, now: i64) -> Option<Self> {
        let user = &answer["authed_user"];
        let part = if user["access_token"].is_string() {
            user
        } else {
            answer
        };
        let life = part["expires_in"].as_i64().unwrap_or(LIFE);
        let next = part["refresh_token"].as_str();
        Some(Self {
            access: part["access_token"].as_str()?.into(),
            next: next.map(|next| (next.into(), now + life)),
        })
    }

    pub fn of_text(text: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(text).ok()?;
        let next = value["refresh"].as_str().zip(value["until"].as_i64());
        Some(Self {
            access: value["access"].as_str()?.into(),
            next: next.map(|(next, until)| (next.into(), until)),
        })
    }

    pub fn text(&self) -> String {
        let (refresh, until) = self.next.clone().unzip();
        json!({ "access": self.access, "refresh": refresh, "until": until }).to_string()
    }

    /// The next token, when this one is about to end.
    pub fn renewed(&self, api: &Api, client: &str, now: i64) -> Result<Option<Self>, Failure> {
        let Some((refresh, _)) = self.next.as_ref().filter(|(_, end)| end - EARLY <= now) else {
            return Ok(None);
        };
        let fields = [
            ("client_id", client),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh),
        ];
        match api.form("oauth.v2.access", &fields) {
            Ok(answer) => Self::of_answer(&answer, now)
                .map(Some)
                .ok_or(Failure::NotConnected),
            Err(Failure::Refused) => Err(Failure::NotConnected),
            Err(failure) => Err(failure),
        }
    }
}
