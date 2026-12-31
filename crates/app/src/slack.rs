//! Slack in the app: when the status changes, the connection, and what a person sees when it fails.
//! The rules of the status are in `core`.

use crate::controller::{App, Handle, News};
use crate::words::{self, tr};
use crate::{SettingsPanel, view_model as view};
use midmari_adapters::secrets::{Secret, Stored};
use midmari_adapters::settings::Settings;
use midmari_adapters::slack::{
    API, Asks, Failure, Login, NoLogin, PAGE, PORT, SETTLE, Slack, Wish,
};
use midmari_core::planner::Meeting;
use midmari_core::status::{Kept, Status, focus_until, moved};
use slint::SharedString;

/// The ID of the Slack app, which is no secret. A build without it cannot connect.
const CLIENT: Option<&str> = option_env!("MIDMARI_SLACK_CLIENT_ID");
const TOKEN: Stored = Stored("slack");

#[derive(Default)]
pub(crate) struct SlackState {
    worker: Option<Slack>,
    login: Option<Login>,
    /// The end that the worker knows.
    last: Option<i64>,
    failed: Option<Failure>,
    /// Why the last connection did not work.
    refused: Option<NoLogin>,
    /// A person hears of a failure once, and not at each step.
    warned: bool,
}

pub(crate) enum SlackNews {
    Connected(Result<String, NoLogin>),
    Changed(Result<(), Failure>),
}

impl App {
    /// Starts the thread of Slack. `kept` is a status that did not come back at the last run.
    fn start_slack(&mut self, kept: Option<Kept>) {
        let (Some(storage), true) = (&self.storage, self.outside) else {
            return;
        };
        let app = Handle::of(self);
        let tell = move |result| app.tell(News::Slack(SlackNews::Changed(result)));
        let keep = storage.slack_keeper();
        let client = CLIENT.unwrap_or_default();
        self.slack.worker = Some(Slack::start(API, client, SETTLE, TOKEN, kept, keep, tell));
    }

    /// After a crash, the earlier status comes back.
    pub fn recover_slack(&mut self, kept: Option<Kept>) {
        if kept.is_some() && self.settings.slack.is_some() {
            self.start_slack(kept);
        }
    }

    /// Tells Slack when the focus begins, moves its end, or stops.
    pub fn follow_focus(&mut self) {
        if !self.accounts || self.settings.slack.is_none() {
            return;
        }
        let now = self.moment();
        let busy = |m: &Meeting| (m.from..m.to).contains(&now.minute);
        let until = focus_until(&self.session, now.unix, self.meetings.iter().any(busy));
        if !moved(self.slack.last, until) {
            return;
        }
        self.slack.last = until;
        if self.slack.worker.is_none() {
            self.start_slack(None);
        }
        let wish = until.map(|until| {
            let clock = view::clock(now.minute + self.session.left / 60.0);
            let words = words_of(&self.settings.slack_status);
            Wish {
                status: Status::focus(
                    &words,
                    |words| tr!("{0} until {1}", words, clock).into(),
                    until,
                ),
                until,
                quiet: self.settings.slack_quiet,
            }
        });
        if let Some(worker) = &self.slack.worker {
            worker.want(wish);
        }
    }

    pub fn connect_slack(&mut self) {
        let (Some(client), true) = (CLIENT, self.outside) else {
            return;
        };
        let asks = Asks {
            client: client.into(),
            page: PAGE.into(),
            base: API.into(),
            port: PORT,
        };
        let app = Handle::of(self);
        let tell = move |result| app.tell(News::Slack(SlackNews::Connected(result)));
        let open = midmari_adapters::platform::open_page;
        self.slack.refused = None;
        self.slack.login = Some(Login::start(asks, TOKEN, open, tell));
        self.show_settings();
    }

    pub fn leave_slack_login(&mut self) {
        self.slack.login = None;
        self.show_settings();
    }

    pub fn disconnect_slack(&mut self) {
        self.settings.slack = None;
        let state = std::mem::take(&mut self.slack);
        let keep = self.storage.as_ref().map(|storage| storage.slack_keeper());
        if !self.outside {
            return self.use_settings();
        }
        // The earlier status comes back before the token goes. Both can wait for others.
        std::thread::spawn(move || {
            drop(state);
            if let Some(keep) = keep {
                keep(None);
            }
            if let Err(e) = TOKEN.delete() {
                eprintln!("The token of Slack is still in the secret store: {e}");
            }
        });
        self.use_settings();
    }

    /// Lets go of Slack, and of what a person wrote for it.
    pub fn forget_slack(&mut self) {
        if self.settings.slack.is_some() || self.slack.login.is_some() {
            self.disconnect_slack();
        }
        let usual = Settings::default();
        self.settings.slack_status = usual.slack_status;
        self.settings.slack_quiet = usual.slack_quiet;
    }

    pub fn hear_slack(&mut self, news: SlackNews) {
        match news {
            SlackNews::Connected(Ok(team)) => {
                if let Some(worker) = self.slack.worker.take() {
                    // Its end waits for Slack. The connection counts after the earlier status is back.
                    let app = Handle::of(self);
                    std::thread::spawn(move || {
                        drop(worker);
                        app.tell(News::Slack(SlackNews::Connected(Ok(team))));
                    });
                    return;
                }
                // The new thread reads the new token.
                self.slack = SlackState::default();
                self.settings.slack = Some(team);
                self.use_settings();
                self.say(tr!("Connected to Slack"));
            }
            SlackNews::Connected(Err(why)) => {
                self.slack.login = None;
                self.slack.refused = Some(why);
            }
            SlackNews::Changed(result) => {
                self.slack.failed = result.err();
                if self.slack.failed.is_none() {
                    self.slack.warned = false;
                } else if !std::mem::replace(&mut self.slack.warned, true) {
                    let text = tr!("Slack isn't responding. The session continues.");
                    self.offer(text, tr!("Settings"), |a| a.open_settings_later());
                }
            }
        }
        self.show_settings();
    }

    /// The editor says it when a routine wants Slack and nobody connected it.
    pub fn miss_slack(&mut self) {
        if self.settings.slack.is_none() {
            let text = tr!("Slack isn't connected yet");
            self.offer(text, tr!("Settings"), |a| a.open_settings_later());
        }
    }

    /// The settings open after the command that asks for them.
    pub fn open_settings_later(&self) {
        let _ = self
            .window
            .upgrade_in_event_loop(|w| w.invoke_open_settings());
    }

    pub fn show_slack(&self, w: &SettingsPanel) {
        let team = self.settings.slack.as_deref().unwrap_or_default();
        w.set_slack_name(team.into());
        w.set_slack_offered(CLIENT.is_some() || !self.outside);
        w.set_slack_waits(self.slack.login.is_some());
        let problem = match (self.slack.refused, self.slack.failed) {
            (Some(NoLogin::Declined), _) => tr!("Access wasn't granted in your browser"),
            (Some(NoLogin::TooLate), _) => tr!("Browser sign-in timed out"),
            (Some(NoLogin::NoPort), _) => tr!("Another app is blocking Slack sign-in"),
            (Some(NoLogin::NoStore), _) => {
                tr!("Couldn't save your sign-in securely")
            }
            (Some(NoLogin::Slack(_)), _) => tr!("Slack denied access"),
            (_, Some(Failure::NotConnected)) => tr!("Slack needs you to reconnect"),
            (_, Some(_)) => tr!("Not responding. Sessions continue without it."),
            _ => SharedString::new(),
        };
        w.set_slack_problem(problem);
        w.set_slack_again(matches!(self.slack.failed, Some(Failure::NotConnected)));
        w.set_slack_status(words::name(&self.settings.slack_status));
        w.set_slack_quiet(self.settings.slack_quiet);
    }
}

/// The words of the status. A person can leave them empty.
fn words_of(kept: &str) -> SharedString {
    if kept.trim().is_empty() {
        tr!("Focusing")
    } else {
        words::name(kept)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_status_without_words_still_says_that_you_focus() {
        assert_eq!(super::words_of("  "), "Focusing");
        assert_eq!(super::words_of("In the zone"), "In the zone");
    }
}
