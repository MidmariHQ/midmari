//! What a Linux desktop offers over D-Bus: its look, the tray, an awake screen, notifications, and the
//! word that the computer sleeps. See docs/adr/0013-linux-desktop.md.
//!
//! Each call can wait for another app, so none of them runs on the thread of the windows. The tests run
//! on every system, against a desktop without a screen.

use crate::phrases::phrases;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use zbus::blocking::connection::Builder;
use zbus::blocking::{Connection, MessageIterator};
use zbus::fdo::{RequestNameFlags, RequestNameReply};
use zbus::message::Type;
use zbus::names::BusName;
use zbus::zvariant::{DynamicType, OwnedFd, OwnedObjectPath, OwnedValue, Value};
use zbus::{MatchRule, Message, Result};

/// The name of the file in the menu of apps, without its ending. The windows and the notifications
/// carry it, so the desktop knows the icon.
pub const APP: &str = "midmari";
/// The name on the bus. Only one Midmari of a person has it.
const NAME: &str = "com.midmari.desktop";
/// The place of the app on the bus, made from its name.
const PLACE: &str = "/com/midmari/desktop";
const APPLICATION: &str = "org.freedesktop.Application";

const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const PORTAL: Service = Service {
    name: "org.freedesktop.portal.Desktop",
    path: "/org/freedesktop/portal/desktop",
};
const SCREEN: Service = Service {
    name: "org.freedesktop.ScreenSaver",
    path: "/org/freedesktop/ScreenSaver",
};
const TRAY: Service = Service {
    name: "org.kde.StatusNotifierWatcher",
    path: "/StatusNotifierWatcher",
};
const NOTES: Service = Service {
    name: "org.freedesktop.Notifications",
    path: "/org/freedesktop/Notifications",
};
const LOGIN: Service = Service {
    name: "org.freedesktop.login1",
    path: "/org/freedesktop/login1",
};
const BUS_ITSELF: Service = Service {
    name: "org.freedesktop.DBus",
    path: "/org/freedesktop/DBus",
};
/// The start of the name of every player, and of its interfaces.
const PLAYER: &str = "org.mpris.MediaPlayer2.";
const SETTINGS: &str = "org.freedesktop.portal.Settings";
const INHIBIT: &str = "org.freedesktop.portal.Inhibit";
const MANAGER: &str = "org.freedesktop.login1.Manager";
/// The portal can stop several things. This is the one that dims and locks the screen.
const IDLE: u32 = 8;

/// An app on the bus that does something for others.
struct Service {
    name: &'static str,
    path: &'static str,
}

impl Service {
    fn call<B>(&self, bus: &Connection, interface: &str, method: &str, body: &B) -> Result<Message>
    where
        B: serde::Serialize + DynamicType,
    {
        let name = BusName::try_from(self.name)?;
        bus.call_method(Some(name), self.path, Some(interface), method, body)
    }

    fn property(&self, bus: &Connection, interface: &str, name: &str) -> Result<OwnedValue> {
        let answer = self.call(bus, PROPERTIES, "Get", &(interface, name))?;
        answer.body().deserialize()
    }

    /// The signals of one kind, from now on.
    fn signals(&self, bus: &Connection, interface: &str, name: &str) -> Result<MessageIterator> {
        let rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .path(self.path)?
            .interface(interface)?
            .member(name)?
            .build();
        MessageIterator::for_match_rule(rule, bus, None)
    }
}

/// What the app takes over from the desktop.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub dark: bool,
    pub less_motion: bool,
    /// Whether an app can keep the screen awake.
    pub holds_awake: bool,
}

impl Look {
    /// Until the desktop answers, and where it does not.
    pub const UNKNOWN: Self = Self {
        dark: true,
        less_motion: false,
        holds_awake: false,
    };
}

fn setting(bus: &Connection, group: &str, key: &str) -> Option<OwnedValue> {
    // Debian 12 and Ubuntu 22.04 have only the older call, which puts one value inside another.
    let answer = PORTAL
        .call(bus, SETTINGS, "ReadOne", &(group, key))
        .or_else(|_| PORTAL.call(bus, SETTINGS, "Read", &(group, key)))
        .ok()?;
    let value: OwnedValue = answer.body().deserialize().ok()?;
    match &*value {
        Value::Value(inner) => inner.try_to_owned().ok(),
        _ => Some(value),
    }
}

/// Whether the screen saver of the desktop lets an app hold it. Some have the name without the call.
fn saver_holds(bus: &Connection) -> bool {
    let introspect = "org.freedesktop.DBus.Introspectable";
    let answer = SCREEN.call(bus, introspect, "Introspect", &());
    let words = answer.and_then(|a| a.body().deserialize::<String>());
    words.is_ok_and(|words| words.contains(r#""Inhibit""#))
}

/// Asks for everything again. The settings change rarely, so one way to read them is enough.
pub fn look(bus: &Connection) -> Look {
    let number =
        |key| setting(bus, "org.freedesktop.appearance", key).and_then(|v| u32::try_from(v).ok());
    // GNOME has a switch of its own for animations, which is older than the shared one.
    let animations = setting(bus, "org.gnome.desktop.interface", "enable-animations");
    let still = animations.and_then(|v| bool::try_from(v).ok()) == Some(false);
    Look {
        // Without a wish, a desktop is light.
        dark: number("color-scheme").map_or(Look::UNKNOWN.dark, |scheme| scheme == 1),
        less_motion: still || number("reduced-motion") == Some(1),
        holds_awake: saver_holds(bus) || PORTAL.property(bus, INHIBIT, "version").is_ok(),
    }
}

/// Tells the look now, and again after each change of a setting, until the bus closes.
pub fn follow_look(bus: &Connection, mut tell: impl FnMut(Look)) -> Result<()> {
    let changes = PORTAL.signals(bus, SETTINGS, "SettingChanged")?;
    let mut last = look(bus);
    tell(last);
    for change in changes {
        change?;
        let now = look(bus);
        if now != last {
            tell(now);
            last = now;
        }
    }
    Ok(())
}

/// Whether a player on the bus plays now. Each one has a name of its own with the same start.
pub fn plays(bus: &Connection) -> bool {
    let names = BUS_ITSELF.call(bus, BUS_ITSELF.name, "ListNames", &());
    let names = names.and_then(|answer| answer.body().deserialize::<Vec<String>>());
    let players = names.unwrap_or_default().into_iter();
    let mut players = players.filter(|name| name.starts_with(PLAYER));
    players.any(|name| is_playing(bus, &name).unwrap_or_default())
}

fn is_playing(bus: &Connection, player: &str) -> Result<bool> {
    let of_player = (format!("{PLAYER}Player"), "PlaybackStatus");
    let name = BusName::try_from(player)?;
    let place = "/org/mpris/MediaPlayer2";
    let answer = bus.call_method(Some(name), place, Some(PROPERTIES), "Get", &of_player)?;
    let state: OwnedValue = answer.body().deserialize()?;
    Ok(String::try_from(state)? == "Playing")
}

/// Whether the desktop shows the icons of the tray now.
pub fn shows_tray(bus: &Connection) -> bool {
    TRAY.property(bus, TRAY.name, "IsStatusNotifierHostRegistered")
        .is_ok_and(|shows| bool::try_from(shows).unwrap_or_default())
}

/// One signal comes when something starts to show the icons, and one when the list of them gets an owner.
/// After a login, the app can be there before both.
pub fn tray_signals(bus: &Connection) -> Result<[MessageIterator; 2]> {
    let owner = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender("org.freedesktop.DBus")?
        .interface("org.freedesktop.DBus")?
        .member("NameOwnerChanged")?
        .add_arg(TRAY.name)?
        .build();
    Ok([
        TRAY.signals(bus, TRAY.name, "StatusNotifierHostRegistered")?,
        MessageIterator::for_match_rule(owner, bus, None)?,
    ])
}

/// The screen stays awake until this goes back to `release`, or the app ends.
#[derive(Debug)]
pub enum Hold {
    Saver(u32),
    Portal(OwnedObjectPath),
}

/// Most desktops have the older service. The portal is for the others, and for an app in a sandbox.
pub fn hold_awake(bus: &Connection) -> Result<Hold> {
    let words = phrases();
    let why = words.on_screen.as_str();
    if let Ok(answer) = SCREEN.call(bus, SCREEN.name, "Inhibit", &("Midmari", why)) {
        return Ok(Hold::Saver(answer.body().deserialize()?));
    }
    let options = HashMap::from([("reason", Value::from(why))]);
    let answer = PORTAL.call(bus, INHIBIT, "Inhibit", &("", IDLE, options))?;
    Ok(Hold::Portal(answer.body().deserialize()?))
}

pub fn release(bus: &Connection, hold: &Hold) -> Result<()> {
    match hold {
        Hold::Saver(cookie) => SCREEN.call(bus, SCREEN.name, "UnInhibit", cookie)?,
        Hold::Portal(request) => bus.call_method(
            Some(PORTAL.name),
            request,
            Some("org.freedesktop.portal.Request"),
            "Close",
            &(),
        )?,
    };
    Ok(())
}

/// What the desktop can do with a notification, or nothing when it shows none.
fn abilities(bus: &Connection) -> Option<Vec<String>> {
    let answer = NOTES.call(bus, NOTES.name, "GetCapabilities", &()).ok()?;
    answer.body().deserialize().ok()
}

pub fn shows_notes(bus: &Connection) -> bool {
    abilities(bus).is_some()
}

/// Some desktops read the text as markup, so a routine named "<b>" needs other letters there.
fn as_markup(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Shows a notification in the place of the one before. The number in `last` tells which one that is.
pub fn post(bus: &Connection, last: &AtomicU32, title: &str, text: &str) -> Result<()> {
    let markup = abilities(bus).is_some_and(|all| all.iter().any(|a| a == "body-markup"));
    let text = if markup { as_markup(text) } else { text.into() };
    // The name "default" stands for a click on the notification itself.
    let words = phrases();
    let actions = ["default", &words.open];
    let hints = HashMap::from([
        ("desktop-entry", Value::from(APP)),
        // The app plays its own sound.
        ("suppress-sound", Value::from(true)),
    ]);
    let before = last.load(Ordering::Relaxed);
    let body = (
        "Midmari",
        before,
        APP,
        title,
        text.as_str(),
        &actions[..],
        hints,
        -1_i32,
    );
    let answer = NOTES.call(bus, NOTES.name, "Notify", &body)?;
    last.store(answer.body().deserialize()?, Ordering::Relaxed);
    Ok(())
}

/// Calls back for each click on the last notification, until the bus closes.
pub fn follow_clicks(bus: &Connection, last: &AtomicU32, click: impl Fn()) -> Result<()> {
    for action in NOTES.signals(bus, NOTES.name, "ActionInvoked")? {
        let (note, action): (u32, String) = action?.body().deserialize()?;
        // Every app hears the clicks on the notifications of all apps.
        if note == last.load(Ordering::Relaxed) && action == "default" {
            click();
        }
    }
    Ok(())
}

/// Tells before the computer sleeps, with `true`, and after it wakes. The computer waits until `tell`
/// comes back, but for 5 seconds at most.
pub fn follow_sleep(bus: &Connection, tell: impl Fn(bool)) -> Result<()> {
    let signals = LOGIN.signals(bus, MANAGER, "PrepareForSleep")?;
    let wait = || -> Option<OwnedFd> {
        let words = phrases();
        let why = ("sleep", "Midmari", words.pauses.as_str(), "delay");
        let answer = LOGIN.call(bus, MANAGER, "Inhibit", &why).ok()?;
        answer.body().deserialize().ok()
    };
    let mut held = wait();
    for signal in signals {
        let sleeps: bool = signal?.body().deserialize()?;
        tell(sleeps);
        // The computer goes on to sleep when this closes.
        drop(held.take());
        if !sleeps {
            held = wait();
        }
    }
    Ok(())
}

/// The app on the bus, for the desktop and for a second start.
struct Application<F>(F);

#[zbus::interface(name = "org.freedesktop.Application")]
impl<F: Fn() + Send + Sync + 'static> Application<F> {
    fn activate(&self, _data: HashMap<String, OwnedValue>) {
        (self.0)();
    }

    fn open(&self, _files: Vec<String>, _data: HashMap<String, OwnedValue>) {
        (self.0)();
    }

    fn activate_action(
        &self,
        _action: &str,
        _values: Vec<OwnedValue>,
        _data: HashMap<String, OwnedValue>,
    ) {
    }
}

/// Calls back when a person starts the app again. The place is there before the connection is, because a
/// call that comes while the library still sets up a place gets no answer.
pub fn offer(bus: Builder<'_>, open: impl Fn() + Send + Sync + 'static) -> Result<Builder<'_>> {
    bus.serve_at(PLACE, Application(open))
}

/// Takes the name of the app on a bus with an `offer`. When another app has the name, this asks that one
/// to open its window, and is false.
pub fn claim(bus: &Connection) -> Result<bool> {
    match bus.request_name_with_flags(NAME, RequestNameFlags::DoNotQueue.into()) {
        Ok(RequestNameReply::Exists) | Err(zbus::Error::NameTaken) => {
            let nothing = HashMap::<&str, Value<'_>>::new();
            let name = Some(NAME);
            bus.call_method(name, PLACE, Some(APPLICATION), "Activate", &nothing)?;
            Ok(false)
        }
        answer => answer.map(|_| true),
    }
}

/// The file that opens the app at login.
pub fn login_entry(app: &Path) -> Option<String> {
    let mut path = String::new();
    for letter in app.to_str()?.chars() {
        match letter {
            // The file has one line for each key.
            '\n' | '\r' => return None,
            // First for the command, and then for the text of the file.
            '\\' => path.push_str(r"\\\\"),
            '"' | '`' | '$' => path.extend([r"\\", letter.encode_utf8(&mut [0; 4])]),
            '%' => path.push_str("%%"),
            _ => path.push(letter),
        }
    }
    Some(format!(
        "[Desktop Entry]\nType=Application\nName=Midmari\nIcon={APP}\nExec=\"{path}\"\nTerminal=false\n"
    ))
}

/// Whether the file opens the app at login. A desktop turns it off inside the file.
pub fn opens_at_login(entry: &str) -> bool {
    !entry.lines().any(|line| {
        let line: String = line.split_whitespace().collect();
        matches!(
            line.as_str(),
            "Hidden=true" | "X-GNOME-Autostart-enabled=false"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use zbus::fdo;
    use zbus::zvariant::ObjectPath;

    /// What an app asked the desktop for.
    type Asked = Arc<Mutex<Vec<String>>>;

    struct Portal {
        settings: Arc<Mutex<HashMap<&'static str, Value<'static>>>>,
    }

    #[zbus::interface(name = "org.freedesktop.portal.Settings")]
    impl Portal {
        fn read_one(&self, _group: &str, key: &str) -> fdo::Result<Value<'static>> {
            let settings = self.settings.lock().expect("the settings");
            let found = settings.get(key).map(|v| v.try_clone().expect("a copy"));
            found.ok_or_else(|| fdo::Error::Failed("no such setting".into()))
        }
    }

    /// The portal of Debian 12 and Ubuntu 22.04.
    struct OldPortal;

    #[zbus::interface(name = "org.freedesktop.portal.Settings")]
    impl OldPortal {
        fn read(&self, _group: &str, key: &str) -> fdo::Result<Value<'static>> {
            match key {
                "color-scheme" => Ok(Value::Value(Box::new(Value::from(2_u32)))),
                "enable-animations" => Ok(Value::Value(Box::new(Value::from(false)))),
                _ => Err(fdo::Error::Failed("no such setting".into())),
            }
        }
    }

    struct Inhibit(Asked);

    #[zbus::interface(name = "org.freedesktop.portal.Inhibit")]
    impl Inhibit {
        fn inhibit(
            &self,
            window: &str,
            flags: u32,
            _options: HashMap<String, OwnedValue>,
        ) -> OwnedObjectPath {
            let asked = format!("portal {window:?} {flags}");
            self.0.lock().expect("the list").push(asked);
            ObjectPath::from_static_str_unchecked("/request/1").into()
        }

        #[zbus(property, name = "version")]
        fn version(&self) -> u32 {
            3
        }
    }

    struct Request(Asked);

    #[zbus::interface(name = "org.freedesktop.portal.Request")]
    impl Request {
        fn close(&self) {
            self.0.lock().expect("the list").push("close".into());
        }
    }

    struct Saver(Asked);

    #[zbus::interface(name = "org.freedesktop.ScreenSaver")]
    impl Saver {
        fn inhibit(&self, app: &str, _why: &str) -> u32 {
            self.0
                .lock()
                .expect("the list")
                .push(format!("saver {app}"));
            7
        }

        fn un_inhibit(&self, cookie: u32) {
            self.0
                .lock()
                .expect("the list")
                .push(format!("end {cookie}"));
        }
    }

    struct Tray(bool);

    #[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
    impl Tray {
        #[zbus(property)]
        fn is_status_notifier_host_registered(&self) -> bool {
            self.0
        }
    }

    /// The list of names that the bus itself has.
    struct Names(Vec<String>);

    #[zbus::interface(name = "org.freedesktop.DBus")]
    impl Names {
        fn list_names(&self) -> Vec<String> {
            self.0.clone()
        }
    }

    struct Player(&'static str);

    #[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
    impl Player {
        #[zbus(property)]
        fn playback_status(&self) -> String {
            self.0.into()
        }
    }

    #[test]
    fn a_player_that_plays_is_heard() {
        let found = |name: &str, state| {
            let names = Names(vec![":1.7".into(), name.into()]);
            let (app, _desktop) = line(move |b| {
                b.serve_at(BUS_ITSELF.path, names)?
                    .serve_at("/org/mpris/MediaPlayer2", Player(state))
            });
            plays(&app)
        };
        assert!(found("org.mpris.MediaPlayer2.vlc", "Playing"));
        assert!(!found("org.mpris.MediaPlayer2.vlc", "Paused"));
        assert!(!found("org.example.Clock", "Playing"));
    }

    struct Notes(Asked, Vec<String>);

    #[zbus::interface(name = "org.freedesktop.Notifications")]
    impl Notes {
        fn get_capabilities(&self) -> Vec<String> {
            self.1.clone()
        }

        #[allow(clippy::too_many_arguments)] // The desktop defines them.
        fn notify(
            &self,
            _app: &str,
            replaces: u32,
            _icon: &str,
            title: &str,
            text: &str,
            actions: Vec<String>,
            hints: HashMap<String, OwnedValue>,
            time: i32,
        ) -> u32 {
            let entry = <&str>::try_from(&hints["desktop-entry"]).expect("a text");
            let asked = format!("{replaces} {title}: {text} {actions:?} {entry} {time}");
            self.0.lock().expect("the list").push(asked);
            40 + replaces % 40 + 1
        }
    }

    struct Login(Asked);

    #[zbus::interface(name = "org.freedesktop.login1.Manager")]
    impl Login {
        fn inhibit(&self, what: &str, _who: &str, _why: &str, mode: &str) -> OwnedFd {
            let asked = format!("{what} {mode}");
            self.0.lock().expect("the list").push(asked);
            let file = std::fs::File::open("/dev/null").expect("a file");
            std::os::fd::OwnedFd::from(file).into()
        }
    }

    /// The app, and a desktop at the other end of the line.
    fn line(
        desktop: impl FnOnce(Builder<'static>) -> Result<Builder<'static>> + Send + 'static,
    ) -> (Connection, Connection) {
        line_of(Ok, desktop)
    }

    fn line_of(
        app: impl FnOnce(Builder<'static>) -> Result<Builder<'static>>,
        desktop: impl FnOnce(Builder<'static>) -> Result<Builder<'static>> + Send + 'static,
    ) -> (Connection, Connection) {
        let (near, far) = UnixStream::pair().expect("a line");
        let far = std::thread::spawn(move || {
            let guid = zbus::Guid::generate();
            let builder = Builder::async_io_unix_stream(far).server(guid)?.p2p();
            // Without any place to call, the other end would not answer at all.
            desktop(builder)?
                .serve_at("/", Request(Asked::default()))?
                .build()
        });
        let near = Builder::async_io_unix_stream(near)
            .p2p()
            .method_timeout(Duration::from_secs(5));
        let app = app(near).and_then(Builder::build).expect("the app");
        (app, far.join().expect("a thread").expect("the desktop"))
    }

    fn list(asked: &Asked) -> Vec<String> {
        std::mem::take(&mut asked.lock().expect("the list"))
    }

    /// Runs one of the calls that wait for signals, and gives what it tells.
    fn follow<T: Send + 'static>(run: impl FnOnce(Sender<T>) + Send + 'static) -> Receiver<T> {
        let (tell, told) = channel();
        std::thread::spawn(move || run(tell));
        told
    }

    fn next<T>(told: &Receiver<T>) -> T {
        told.recv_timeout(Duration::from_secs(5))
            .expect("an answer")
    }

    #[test]
    fn a_desktop_without_services_offers_nothing() {
        let (app, _desktop) = line(Ok);
        assert_eq!(look(&app), Look::UNKNOWN);
        assert!(!shows_tray(&app));
        assert!(!shows_notes(&app));
        assert!(hold_awake(&app).is_err());
        assert!(post(&app, &AtomicU32::new(0), "Focus", "25 min").is_err());
    }

    #[test]
    fn the_look_follows_the_settings() {
        let settings = Arc::new(Mutex::new(HashMap::from([
            ("color-scheme", Value::from(1_u32)),
            ("reduced-motion", Value::from(0_u32)),
        ])));
        let of_desktop = settings.clone();
        let (app, desktop) = line(|b| {
            b.serve_at(
                PORTAL.path,
                Portal {
                    settings: of_desktop,
                },
            )
        });
        let told = follow(move |tell| {
            let _ = follow_look(&app, |look| {
                let _ = tell.send(look);
            });
        });
        let first = next(&told);
        assert!(first.dark && !first.less_motion && !first.holds_awake);
        let change = |key: &'static str, value: Value<'static>| {
            let copy = value.try_clone().expect("a copy");
            settings.lock().expect("the settings").insert(key, copy);
            let body = ("any group", key, value);
            desktop
                .emit_signal(
                    None::<BusName<'_>>,
                    PORTAL.path,
                    SETTINGS,
                    "SettingChanged",
                    &body,
                )
                .expect("a signal");
        };
        change("color-scheme", Value::from(0_u32));
        assert!(!next(&told).dark, "without a wish, a desktop is light");
        change("enable-animations", Value::from(false));
        assert!(next(&told).less_motion);
        change("enable-animations", Value::from(true));
        assert!(!next(&told).less_motion);
        change("reduced-motion", Value::from(1_u32));
        assert!(next(&told).less_motion);
    }

    #[test]
    fn an_older_desktop_tells_its_look_too() {
        let (app, _desktop) = line(|b| b.serve_at(PORTAL.path, OldPortal));
        let look = look(&app);
        assert!(!look.dark && look.less_motion);
    }

    #[test]
    fn a_tray_that_comes_later_tells_the_app() {
        let (app, desktop) = line(Ok);
        let [mut hosts, _owner] = tray_signals(&app).expect("the signals");
        let name = "StatusNotifierHostRegistered";
        desktop
            .emit_signal(None::<BusName<'_>>, TRAY.path, TRAY.name, name, &())
            .expect("a signal");
        assert!(hosts.next().is_some_and(|signal| signal.is_ok()));
    }

    #[test]
    fn the_screen_stays_awake_until_the_release() {
        let asked = Asked::default();
        let (saver, inhibit) = (asked.clone(), asked.clone());
        let (app, _desktop) = line(|b| {
            b.serve_at(SCREEN.path, Saver(saver))?
                .serve_at(PORTAL.path, Inhibit(inhibit))
        });
        assert!(look(&app).holds_awake);
        let hold = hold_awake(&app).expect("a hold");
        release(&app, &hold).expect("the end");
        assert_eq!(list(&asked), ["saver Midmari", "end 7"]);
    }

    #[test]
    fn the_portal_keeps_the_screen_awake_where_nothing_else_does() {
        let asked = Asked::default();
        let (inhibit, request) = (asked.clone(), asked.clone());
        let (app, _desktop) = line(|b| {
            b.serve_at(PORTAL.path, Inhibit(inhibit))?
                .serve_at("/request/1", Request(request))
        });
        assert!(look(&app).holds_awake);
        let hold = hold_awake(&app).expect("a hold");
        release(&app, &hold).expect("the end");
        assert_eq!(list(&asked), ["portal \"\" 8", "close"]);
    }

    #[test]
    fn a_tray_counts_only_when_something_shows_it() {
        for shows in [true, false] {
            let (app, _desktop) = line(move |b| b.serve_at(TRAY.path, Tray(shows)));
            assert_eq!(shows_tray(&app), shows);
        }
    }

    #[test]
    fn a_notification_takes_the_place_of_the_last_one() {
        let asked = Asked::default();
        let notes = Notes(asked.clone(), vec!["body-markup".into()]);
        let (app, _desktop) = line(|b| b.serve_at(NOTES.path, notes));
        assert!(shows_notes(&app));
        let last = AtomicU32::new(0);
        post(&app, &last, "Focus", "<b> & 25 min").expect("a notification");
        post(&app, &last, "Rest", "5 min").expect("a notification");
        assert_eq!(
            list(&asked),
            [
                r#"0 Focus: &lt;b&gt; &amp; 25 min ["default", "Open"] midmari -1"#,
                r#"41 Rest: 5 min ["default", "Open"] midmari -1"#,
            ]
        );
    }

    #[test]
    fn a_desktop_without_markup_gets_the_plain_text() {
        let asked = Asked::default();
        let notes = Notes(asked.clone(), Vec::new());
        let (app, _desktop) = line(|b| b.serve_at(NOTES.path, notes));
        post(&app, &AtomicU32::new(0), "Focus", "<b>").expect("a notification");
        assert!(list(&asked)[0].starts_with("0 Focus: <b> ["));
    }

    #[test]
    fn only_a_click_on_our_notification_opens_the_app() {
        let (app, desktop) = line(Ok);
        let told = follow(move |tell| {
            let _ = follow_clicks(&app, &AtomicU32::new(41), || {
                let _ = tell.send(());
            });
        });
        let click = |note: u32, action: &str| {
            desktop
                .emit_signal(
                    None::<BusName<'_>>,
                    NOTES.path,
                    NOTES.name,
                    "ActionInvoked",
                    &(note, action),
                )
                .expect("a signal");
        };
        // The app starts to listen at some moment, so the first clicks can be lost.
        let heard = (0..100).any(|_| {
            click(41, "default");
            told.recv_timeout(Duration::from_millis(50)).is_ok()
        });
        assert!(heard);
        while told.recv_timeout(Duration::from_millis(200)).is_ok() {}
        click(12, "default");
        click(41, "settings");
        assert!(told.recv_timeout(Duration::from_millis(200)).is_err());
    }

    #[test]
    fn the_computer_waits_for_the_app_before_it_sleeps() {
        let asked = Asked::default();
        let login = Login(asked.clone());
        let (app, desktop) = line(|b| b.serve_at(LOGIN.path, login));
        let told = follow(move |tell| {
            let _ = follow_sleep(&app, |sleeps| {
                let _ = tell.send(sleeps);
            });
        });
        let until = |count: usize| {
            for _ in 0..100 {
                if asked.lock().expect("the list").len() >= count {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            panic!("the app does not ask the computer to wait");
        };
        until(1);
        let sleep = |start: bool| {
            desktop
                .emit_signal(
                    None::<BusName<'_>>,
                    LOGIN.path,
                    MANAGER,
                    "PrepareForSleep",
                    &start,
                )
                .expect("a signal");
        };
        sleep(true);
        assert!(next(&told));
        sleep(false);
        assert!(!next(&told));
        until(2);
        assert_eq!(list(&asked), ["sleep delay", "sleep delay"]);
    }

    #[test]
    fn a_second_start_opens_the_first_app() {
        let (tell, told) = channel();
        let open = move || {
            let _ = tell.send(());
        };
        let (app, second) = line_of(|b| offer(b, open), Ok);
        assert!(claim(&app).expect("a name"));
        let nothing = HashMap::<&str, Value<'_>>::new();
        second
            .call_method(Some(NAME), PLACE, Some(APPLICATION), "Activate", &nothing)
            .expect("an answer");
        next(&told);
    }

    #[test]
    fn the_login_entry_holds_any_path() {
        let entry = login_entry(Path::new("/opt/My apps/100% \"$x\\/midmari")).expect("an entry");
        let line = r#"Exec="/opt/My apps/100%% \\"\\$x\\\\/midmari""#;
        assert!(entry.lines().any(|l| l == line), "{entry}");
        assert!(login_entry(Path::new("/opt/a\nb")).is_none());
        assert!(opens_at_login(&entry));
        assert!(!opens_at_login(&(entry.clone() + "Hidden=true\n")));
        assert!(!opens_at_login(
            &(entry + "X-GNOME-Autostart-enabled=false\n")
        ));
    }
}
