//! The Slack status during a focus step. One thread makes the calls, so the screen never waits for them.

mod api;
mod login;
mod token;

use crate::secrets::Secret;
use api::Api;
pub use api::Failure;
pub use login::{Asks, Login, NoLogin, PORT};
use midmari_core::status::{Kept, Status};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant, SystemTime};
use token::Token;

pub const API: &str = "https://slack.com/api";
pub const PAGE: &str = "https://slack.com/oauth/v2/authorize";

/// A quick pause and resume sends nothing. Slack allows ten changes of a status in a minute.
pub const SETTLE: Duration = Duration::from_secs(1);
const AGAIN: Duration = Duration::from_secs(30);
/// The longest wait at the end of the app. After it, the next start brings the status back.
const LAST: Duration = Duration::from_secs(3);

/// What others should see now.
#[derive(Clone, PartialEq, Debug)]
pub struct Wish {
    pub status: Status,
    /// The end of the step, in seconds since 1970.
    pub until: i64,
    /// Whether the notifications of Slack pause until then.
    pub quiet: bool,
}

enum Order {
    Want(Option<Wish>),
    End,
}

/// The connection. Dropping it brings the earlier status back.
pub struct Slack {
    orders: Sender<Order>,
    done: Receiver<()>,
}

impl Slack {
    /// `client` is the ID of the Slack app. `kept` is a status that did not come back at the last run. `keep` saves such a status, and answers
    /// whether it did. `tell` hears how each change went, on the thread of Slack.
    pub fn start(
        base: &str,
        client: &str,
        settle: Duration,
        secret: impl Secret + 'static,
        kept: Option<Kept>,
        keep: impl Fn(Option<&Kept>) -> bool + Send + 'static,
        tell: impl Fn(Result<(), Failure>) + Send + 'static,
    ) -> Self {
        let (orders, inbox) = channel();
        let (finished, done) = channel();
        let (api, client) = (Api::new(base), client.to_owned());
        std::thread::spawn(move || {
            let mut worker = Worker {
                api,
                client,
                secret,
                token: None,
                unsaved: false,
                kept,
                keep,
            };
            worker.run(&inbox, settle, tell);
            let _ = finished.send(());
        });
        Self { orders, done }
    }

    /// Only the newest wish counts.
    pub fn want(&self, wish: Option<Wish>) {
        let _ = self.orders.send(Order::Want(wish));
    }
}

impl Drop for Slack {
    fn drop(&mut self) {
        let _ = self.orders.send(Order::End);
        let _ = self.done.recv_timeout(LAST);
    }
}

fn now() -> i64 {
    let passed = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    passed.map_or(0, |d| d.as_secs() as i64)
}

struct Worker<S, K> {
    api: Api,
    client: String,
    secret: S,
    token: Option<Token>,
    /// The secret store did not take this token yet.
    unsaved: bool,
    kept: Option<Kept>,
    keep: K,
}

impl<S: Secret, K: Fn(Option<&Kept>) -> bool> Worker<S, K> {
    fn run(
        &mut self,
        inbox: &Receiver<Order>,
        settle: Duration,
        tell: impl Fn(Result<(), Failure>),
    ) {
        // The wish that is not done yet, and the time to do it.
        let mut next = self.kept.is_some().then(|| (None, Instant::now()));
        let mut closed_until = Instant::now();
        loop {
            let order = match &next {
                Some((_, at)) => inbox.recv_timeout(at.saturating_duration_since(Instant::now())),
                None => inbox.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match order {
                Ok(Order::Want(wish)) => {
                    next = Some((wish, closed_until.max(Instant::now() + settle)));
                }
                Err(RecvTimeoutError::Timeout) => {
                    let Some((wish, _)) = next.take() else {
                        continue;
                    };
                    let result = self.apply(wish.as_ref());
                    if let Err(failure) = result {
                        let pause = match failure {
                            Failure::Offline => Some(AGAIN),
                            Failure::Busy(wait) => Some(wait),
                            Failure::NotConnected | Failure::Refused => None,
                        };
                        if let Some(pause) = pause {
                            closed_until = Instant::now() + pause;
                            next = Some((wish, closed_until));
                        }
                    }
                    tell(result);
                }
                Ok(Order::End) | Err(RecvTimeoutError::Disconnected) => {
                    if closed_until <= Instant::now() {
                        let _ = self.apply(None);
                    }
                    return;
                }
            }
        }
    }

    fn token(&mut self) -> Result<String, Failure> {
        if self.token.is_none() {
            let text = self.secret.read().unwrap_or_else(|e| {
                eprintln!("The secret store does not answer: {e}");
                None
            });
            self.token = text.and_then(|text| Token::of_text(&text));
        }
        let token = self.token.as_ref().ok_or(Failure::NotConnected)?;
        if let Some(next) = token.renewed(&self.api, &self.client, now())? {
            self.token = Some(next);
            self.unsaved = true;
        }
        let token = self.token.as_ref().ok_or(Failure::NotConnected)?;
        // Slack takes the old one only once, so the new one is saved before its first use, or as soon as the store takes it.
        if self.unsaved {
            let saved = self.secret.write(&token.text());
            self.unsaved = saved.is_err();
            if let Err(e) = saved {
                eprintln!("The secret store does not take the new token: {e}");
            }
        }
        Ok(token.access.clone())
    }

    fn keep(&mut self, kept: Option<Kept>) -> Result<(), Failure> {
        if !(self.keep)(kept.as_ref()) {
            return Err(Failure::Refused);
        }
        self.kept = kept;
        Ok(())
    }

    fn apply(&mut self, wish: Option<&Wish>) -> Result<(), Failure> {
        match wish.filter(|wish| wish.until > now()) {
            Some(wish) => self.show(wish),
            None => self.bring_back(),
        }
    }

    fn show(&mut self, wish: &Wish) -> Result<(), Failure> {
        let token = self.token()?;
        let found = self.api.found(&token, wish.quiet)?;
        let kept = Kept::of(&found, self.kept.as_ref(), wish.status.clone(), now());
        // The earlier status is safe before the app changes anything.
        self.keep(Some(kept.clone()))?;
        self.api.set(&token, &wish.status)?;
        if wish.quiet && (found.quiet_until.is_none() || kept.is_our_quiet(&found)) {
            let minutes = (wish.until - now()).max(1) as u64;
            let quiet_until = self.api.pause(&token, minutes.div_ceil(60) as i64)?;
            self.keep(Some(Kept {
                quiet_until,
                ..kept
            }))?;
        }
        Ok(())
    }

    fn bring_back(&mut self) -> Result<(), Failure> {
        let Some(kept) = self.kept.clone() else {
            return Ok(());
        };
        let token = self.token()?;
        let found = self.api.found(&token, kept.quiet_until.is_some())?;
        // The notifications come first: a missed one costs more than an old status.
        if kept.is_our_quiet(&found) {
            match self.api.end_pause(&token) {
                // It ends by itself with the step.
                Err(Failure::Refused) => {}
                result => result?,
            }
        }
        if let Some(status) = kept.restore(&found, now()) {
            self.api.set(&token, &status)?;
        }
        self.keep(None)
    }
}

#[cfg(test)]
mod tests;
