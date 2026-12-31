//! The calls to Slack. The token goes only into a header, and never into an address or a message.

use midmari_core::status::{Found, Status};
use serde_json::{Value, json};
use std::time::Duration;
use ureq::http::Response;
use ureq::{Agent, Body};

const PAUSE: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Failure {
    /// No answer, or one that is no answer of Slack.
    Offline,
    /// The token is missing, or Slack does not take it any more.
    NotConnected,
    /// Too many calls. Slack says how long to wait.
    Busy(Duration),
    /// Slack understood the call and said no.
    Refused,
}

pub struct Api {
    agent: Agent,
    base: String,
}

impl Api {
    pub fn new(base: &str) -> Self {
        Self {
            agent: crate::web::agent(0),
            base: base.into(),
        }
    }

    fn get(&self, token: &str, method: &str) -> Result<Value, Failure> {
        let call = self.agent.get(format!("{}/{method}", self.base));
        read(
            call.header("Authorization", format!("Bearer {token}"))
                .call(),
        )
    }

    fn post(&self, token: &str, method: &str, body: &Value) -> Result<Value, Failure> {
        let call = self.agent.post(format!("{}/{method}", self.base));
        read(
            call.header("Authorization", format!("Bearer {token}"))
                .send_json(body),
        )
    }

    /// Without a token, to get one.
    pub fn form(&self, method: &str, fields: &[(&str, &str)]) -> Result<Value, Failure> {
        let call = self.agent.post(format!("{}/{method}", self.base));
        read(call.send_form(fields.iter().copied()))
    }

    /// The status, and with `quiet` the pause of the notifications.
    pub fn found(&self, token: &str, quiet: bool) -> Result<Found, Failure> {
        let answer = self.get(token, "users.profile.get")?;
        let profile = &answer["profile"];
        let text = |name: &str| profile[name].as_str().unwrap_or_default().to_owned();
        let status = Status {
            text: plain(&text("status_text")),
            emoji: text("status_emoji"),
            until: profile["status_expiration"].as_i64().filter(|x| *x > 0),
        };
        let mut quiet_until = None;
        if quiet {
            let answer = self.get(token, "dnd.info")?;
            if answer["snooze_enabled"] == true {
                quiet_until = answer["snooze_endtime"].as_i64();
            }
        }
        Ok(Found {
            status,
            quiet_until,
        })
    }

    pub fn set(&self, token: &str, status: &Status) -> Result<(), Failure> {
        let profile = json!({
            "status_text": escaped(&status.text),
            "status_emoji": status.emoji,
            "status_expiration": status.until.unwrap_or(0),
        });
        let body = json!({ "profile": profile });
        self.post(token, "users.profile.set", &body).map(drop)
    }

    /// Pauses the notifications, and gives the time when the pause ends.
    pub fn pause(&self, token: &str, minutes: i64) -> Result<Option<i64>, Failure> {
        let body = json!({ "num_minutes": minutes.to_string() });
        let answer = self.post(token, "dnd.setSnooze", &body)?;
        Ok(answer["snooze_endtime"].as_i64())
    }

    pub fn end_pause(&self, token: &str) -> Result<(), Failure> {
        self.post(token, "dnd.endSnooze", &json!({})).map(drop)
    }
}

fn read(answer: Result<Response<Body>, ureq::Error>) -> Result<Value, Failure> {
    let mut answer = answer.map_err(|_| Failure::Offline)?;
    if answer.status() == 429 {
        let wait = answer.headers().get("Retry-After");
        let secs = wait.and_then(|w| w.to_str().ok()?.parse().ok());
        return Err(Failure::Busy(secs.map_or(PAUSE, Duration::from_secs)));
    }
    let answer: Value = answer
        .body_mut()
        .read_json()
        .map_err(|_| Failure::Offline)?;
    if answer["ok"] == true {
        return Ok(answer);
    }
    Err(match answer["error"].as_str() {
        None => Failure::Offline,
        Some("ratelimited") => Failure::Busy(PAUSE),
        Some(
            "invalid_auth" | "not_authed" | "token_revoked" | "token_expired" | "account_inactive"
            | "missing_scope",
        ) => Failure::NotConnected,
        Some(_) => Failure::Refused,
    })
}

/// Slack writes these three signs in another way.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn plain(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}
