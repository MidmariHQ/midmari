//! What the app asks of the system: to open at login, and for keys that work in every app.

use crate::connect::on;
use crate::controller::{App, Shared};
use crate::words::{self, tr};
use crate::{Notices, SettingsPanel, TimerWindow};
use midmari_adapters::platform::{self, Login, MODIFIERS};
use midmari_core::shortcut::{Refusal, Shortcut};
use slint::{ComponentHandle, SharedString};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Default)]
pub(crate) struct General {
    /// The next keys that a person presses in the settings become the shortcut.
    pub keying: bool,
    problem: SharedString,
}

/// The window is closed, so a person cannot see what the app asks.
fn is_hidden(w: &TimerWindow) -> bool {
    !w.window().is_visible()
}

impl App {
    /// Starts or pauses from outside the window: the shortcut, or the tray icon.
    pub fn toggle_from_outside(&mut self) {
        self.toggle();
        self.after_belt();
        // The belt needs a person who reads the warning or the problem first.
        let asks = |w: &TimerWindow| {
            use Notices::{Back, Starts, Trouble};
            matches!(w.get_notice().kind, Starts | Trouble | Back)
        };
        if self
            .window
            .upgrade()
            .is_some_and(|w| is_hidden(&w) && asks(&w))
        {
            self.open_window();
        }
    }

    /// Asks the system for these keys. Without a system, as in a check, it always gives them.
    fn hold_keys(&mut self, keys: Option<&Shortcut>) -> bool {
        self.keys.as_mut().is_none_or(|all| all.set(keys))
    }

    /// Takes the keys of the settings file.
    pub fn use_shortcut(&mut self) {
        let keys = self.settings.shortcut.as_deref();
        let keys = keys.and_then(|text| text.parse::<Shortcut>().ok());
        self.general.problem = if self.hold_keys(keys.as_ref()) {
            SharedString::new()
        } else {
            tr!("Another app uses this shortcut. Choose another one.")
        };
        self.show_settings();
    }

    fn ask_for_keys(&mut self) {
        self.general.keying = true;
        self.general.problem = SharedString::new();
        // The old keys reach the window as any others.
        self.hold_keys(None);
        self.show_settings();
    }

    pub fn leave_keys(&mut self) {
        if std::mem::take(&mut self.general.keying) {
            self.use_shortcut();
        }
    }

    fn remove_keys(&mut self) {
        self.settings.shortcut = None;
        self.use_shortcut();
        self.use_settings();
    }

    /// The keys that a person pressed for the shortcut.
    #[cfg_attr(any(target_os = "android", target_os = "ios"), expect(dead_code))] // A phone has no shortcut.
    pub fn take_keys(&mut self, keys: &Shortcut) {
        self.general.problem = match keys.check() {
            Err(Refusal::HoldMore) => tr!("Hold two of these keys: {0}", words::name(MODIFIERS)),
            Err(Refusal::Key) => tr!("This key can't be used in a shortcut. Choose another one."),
            Ok(()) if platform::system_uses(keys) => {
                tr!("Your system uses this shortcut. Choose another one.")
            }
            Ok(()) if !self.hold_keys(Some(keys)) => {
                tr!("Another app uses this shortcut. Choose another one.")
            }
            Ok(()) => {
                self.general.keying = false;
                self.settings.shortcut = Some(keys.to_string());
                SharedString::new()
            }
        };
        self.use_settings();
    }

    fn set_login(&mut self, on: bool) {
        if let Err(e) = platform::set_login(on) {
            eprintln!("The system does not change what opens at login: {e}");
        }
        self.show_settings();
    }

    pub fn show_general(&self, w: &SettingsPanel) {
        w.set_downloads(platform::HAS_DOWNLOADS);
        let login = platform::login();
        w.set_login(matches!(login, Login::On | Login::Waits));
        w.set_login_waits(login == Login::Waits);
        w.set_can_login(login != Login::Missing);
        let keys = self.settings.shortcut.as_deref();
        let keys = keys.and_then(|text| text.parse::<Shortcut>().ok());
        w.set_keys(
            keys.map_or(String::new(), |k| {
                platform::keys_name(&k, |key| words::name(key).into())
            })
            .into(),
        );
        w.set_keys_problem(self.general.problem.as_str().into());
        w.set_keying(self.general.keying);
        w.set_can_keys(platform::has_keys());
        w.set_modifiers(words::name(MODIFIERS));
        w.set_version(VERSION.into());
    }
}

pub(crate) fn connect(window: &TimerWindow, app: &Shared) {
    let panel = window.global::<SettingsPanel>();
    on!(app, panel, on_set_login, |a, on| a.set_login(on));
    on!(app, panel, on_set_keys, |a| a.ask_for_keys());
    on!(app, panel, on_leave_keys, |a| a.leave_keys());
    on!(app, panel, on_remove_keys, |a| a.remove_keys());
    panel.on_allow_login(platform::open_login_settings);
    crate::window::listen(window, app);
}
