//! Windows. Its messages arrive only at a window, so the app owns a hidden one for them.

pub use super::others::tells_others;
use super::{Alert, Login, Permission, Signal};
use midmari_core::shortcut::{Shortcut, key_name};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, Win32WindowHandle, WindowHandle,
};
use std::cell::RefCell;
use std::io::{Error, ErrorKind, Result};
use std::num::NonZeroIsize;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread::{sleep, spawn};
use std::time::Duration;
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{
    NotificationSetting, ToastNotification, ToastNotificationManager, ToastNotifier,
};
use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, GetLastError, HANDLE, HWND, LPARAM, LRESULT, RECT,
    WIN32_ERROR, WPARAM,
};
use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{
    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, GetSystemPowerStatus,
    RegisterSuspendResumeNotification, SYSTEM_POWER_STATUS, SetThreadExecutionState,
};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_ROUTINE_FLAGS, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD,
    RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentThreadId};
use windows::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTimePrecise;
use windows::Win32::UI::Shell::{
    FOLDERID_Downloads, FOLDERID_LocalAppData, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CreateWindowExW, DEVICE_NOTIFY_WINDOW_HANDLE, DefWindowProcW,
    DispatchMessageW, EnumThreadWindows, FindWindowW, GetMessageW, GetWindowRect,
    GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible, KillTimer, MSG,
    PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND, PostMessageW, RegisterClassW,
    SPI_GETCLIENTAREAANIMATION, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOZORDER,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetForegroundWindow, SetTimer, SetWindowPos,
    SystemParametersInfoW, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_ENDSESSION, WM_POWERBROADCAST,
    WM_SETTINGCHANGE, WM_TIMER, WNDCLASSW, WS_OVERLAPPED,
};
use windows::core::{BOOL, GUID, HSTRING, PCWSTR, PWSTR, h, w};

/// The name of the lock that only one Midmari of the person can hold.
const LOCK: PCWSTR = w!("Local\\com.midmari.desktop");
/// The hidden window that takes the messages of the system.
const EAR: PCWSTR = w!("com.midmari.desktop.messages");
/// The milliseconds without a message about a setting, after which a change is over.
const SETTLED: u32 = 300;
/// Another start of the app asks this one to open its window.
const COME_FRONT: u32 = WM_APP;
/// The app ends by itself well within this time. The system ends it when its window answers.
const TO_END: Duration = Duration::from_secs(4);

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
/// What the person decided about it in the settings of the system.
const RUN_ALLOWED: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
const RUN_NAME: PCWSTR = w!("Midmari");
/// The app, as the system names it over its notifications.
const APP: PCWSTR = w!("com.midmari.desktop");
const APP_KEY: PCWSTR = w!("Software\\Classes\\AppUserModelId\\com.midmari.desktop");

const LOOKS: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");

/// The seconds on a clock that never jumps. It stands still while the computer sleeps.
/// The clock of the standard library goes on then, on this system.
pub fn steady() -> f64 {
    // SAFETY: the call takes nothing.
    let ticks = unsafe { QueryUnbiasedInterruptTimePrecise() };
    Duration::from_nanos(ticks.saturating_mul(100)).as_secs_f64()
}

/// The bytes of a value that the registry keeps for the person, or nothing without one that fits.
fn kept<const N: usize>(key: PCWSTR, name: PCWSTR, kind: REG_ROUTINE_FLAGS) -> Option<[u8; N]> {
    let mut value = [0_u8; N];
    let mut size = N as u32;
    // SAFETY: both pointers are to values that live longer than the call, and `size` is the room in `value`.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            kind,
            None,
            Some(value.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    read.is_ok().then_some(value)
}

/// Keeps a text for the person in the registry.
fn write_text(key: PCWSTR, name: PCWSTR, text: &str) -> WIN32_ERROR {
    let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // SAFETY: the pointer and the size are the ones of `text`, which lives longer than the call.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            REG_SZ.0,
            Some(text.as_ptr().cast()),
            size_of_val(text.as_slice()) as u32,
        )
    }
}

/// Whether the app can keep the screen awake.
pub fn keeps_awake() -> bool {
    true
}

/// Holds the screen awake until it is dropped. The system also lets go when the app ends.
pub struct Awake(#[expect(dead_code)] Sender<()>); // Its drop ends the thread.

impl Awake {
    pub fn start() -> Result<Self> {
        let (awake, end) = channel::<()>();
        // The hold belongs to the thread that asks for it.
        spawn(move || {
            // SAFETY: the call takes only these numbers.
            let held = unsafe {
                SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED)
            };
            if held.0 == 0 {
                eprintln!("The screen can sleep: the system refused.");
            }
            let _ = end.recv();
            // SAFETY: as above.
            unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        });
        Ok(Self(awake))
    }
}

/// Whether the app goes on in the tray after its window closes.
pub fn stays_in_tray() -> bool {
    true
}

/// Whether this is the only Midmari of the person. When another one runs, that one opens its window.
/// Two of them would write to one history.
pub fn is_only() -> bool {
    // SAFETY: the name is a fixed text. The lock stays open, so the system frees it when the app ends.
    let (lock, before) = unsafe { (CreateMutexW(None, false, LOCK), GetLastError()) };
    if let Err(e) = lock {
        eprintln!("The app does not know whether another one runs: {e}");
        return true;
    }
    if before != ERROR_ALREADY_EXISTS {
        return true;
    }
    // SAFETY: the window belongs to the other Midmari, and each call copes with one that is gone.
    let asked = unsafe {
        FindWindowW(EAR, None).and_then(|ear| {
            let mut other = 0;
            GetWindowThreadProcessId(ear, Some(&mut other));
            // The system lets an app come to the front only when the app in front allows it.
            let _ = AllowSetForegroundWindow(other);
            PostMessageW(Some(ear), COME_FRONT, WPARAM(0), LPARAM(0))
        })
    };
    if let Err(e) = asked {
        eprintln!("The other Midmari does not open its window: {e}");
    }
    false
}

/// A folder that the system keeps for the person.
fn folder(which: &GUID) -> Option<PathBuf> {
    // SAFETY: the system gives a text that ends, and the app frees it after the copy.
    unsafe {
        let path = SHGetKnownFolderPath(which, KF_FLAG_DEFAULT, None).ok()?;
        let copy = path.to_hstring();
        CoTaskMemFree(Some(path.0.cast()));
        Some(PathBuf::from(copy.to_os_string()))
    }
}

pub fn downloads_folder() -> Option<PathBuf> {
    folder(&FOLDERID_Downloads)
}

pub fn settings_folder() -> Option<PathBuf> {
    data_folder()
}

pub fn data_folder() -> Option<PathBuf> {
    Some(folder(&FOLDERID_LocalAppData)?.join("Midmari"))
}

/// Whether the system asks every app to move less.
pub fn asks_for_less_motion() -> bool {
    let mut moves = BOOL(1);
    // SAFETY: the pointer is to a value that lives longer than the call, and has the type that this question needs.
    let asked = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut moves).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    asked.is_ok() && !moves.as_bool()
}

/// The language of the texts of the system, such as "ar-EG".
pub fn language() -> String {
    let (mut count, mut size) = (0, 0);
    // SAFETY: without a place for the texts, the system only tells how much room they need. Then it gets that much.
    let all = unsafe {
        GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut size).and_then(|()| {
            let mut all = vec![0_u16; size as usize];
            let place = Some(PWSTR(all.as_mut_ptr()));
            GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, place, &mut size)?;
            Ok(all)
        })
    };
    let all = all.unwrap_or_default();
    // A zero ends each language. The first one counts.
    let first = all.split(|unit| *unit == 0).next().unwrap_or_default();
    String::from_utf16_lossy(first)
}

/// Whether the system has a dark look for its apps.
pub fn is_dark() -> bool {
    kept(LOOKS, w!("AppsUseLightTheme"), RRF_RT_REG_DWORD) == Some(0_u32.to_ne_bytes())
}

/// Whether the computer runs on its battery now.
pub fn is_on_battery() -> bool {
    let mut power = SYSTEM_POWER_STATUS::default();
    // SAFETY: the pointer is to a value that lives longer than the call.
    let asked = unsafe { GetSystemPowerStatus(&mut power) };
    asked.is_ok() && power.ACLineStatus == 0
}

/// Does something with each open window of the app. Call it on the thread of the windows.
fn each_window(act: unsafe extern "system" fn(HWND, LPARAM) -> BOOL, with: LPARAM) {
    // SAFETY: the system gives `act` the windows of this thread and `with`, and nothing else.
    let _ = unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(act), with) };
}

/// Brings the open window of the app in front of the others. Call it on the thread of the windows.
pub fn to_front() {
    unsafe extern "system" fn show(window: HWND, _: LPARAM) -> BOOL {
        // SAFETY: the system gives a window of this thread.
        unsafe {
            if IsWindowVisible(window).as_bool() && has_title(window) {
                let _ = SetForegroundWindow(window);
            }
        }
        true.into()
    }
    each_window(show, LPARAM(0));
}

/// The open window of the app. A dialog that belongs to it stays in front of it, and the window waits for the answer.
pub struct Owner(NonZeroIsize);

impl HasWindowHandle for Owner {
    fn window_handle(&self) -> std::result::Result<WindowHandle<'_>, HandleError> {
        // SAFETY: the window lives as long as the app, which only hides it.
        Ok(unsafe { WindowHandle::borrow_raw(Win32WindowHandle::new(self.0).into()) })
    }
}

impl HasDisplayHandle for Owner {
    fn display_handle(&self) -> std::result::Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::windows())
    }
}

/// The window that a dialog belongs to. Call it on the thread of the windows.
pub fn owner() -> Option<Owner> {
    unsafe extern "system" fn keep(window: HWND, found: LPARAM) -> BOOL {
        // SAFETY: the system gives a window of this thread, and the pointer of the call below, which waits for the end.
        unsafe {
            if IsWindowVisible(window).as_bool() && has_title(window) {
                *(found.0 as *mut isize) = window.0 as isize;
            }
        }
        true.into()
    }
    let mut found = 0_isize;
    each_window(keep, LPARAM(&raw mut found as isize));
    NonZeroIsize::new(found).map(Owner)
}

/// The hidden helpers of the libraries count as visible too, and have no title.
fn has_title(window: HWND) -> bool {
    // SAFETY: the call copes with any window.
    unsafe { GetWindowTextLengthW(window) > 0 }
}

/// Gives the title bar the look of the app, which can differ from the look of the system.
/// Call it on the thread of the windows.
pub fn color_title(light: bool) {
    unsafe extern "system" fn color(window: HWND, dark: LPARAM) -> BOOL {
        let dark = BOOL::from(dark.0 != 0);
        let size = size_of::<BOOL>() as u32;
        // SAFETY: the system gives a window of this thread, and the pointer is to a value of this size that lives longer.
        unsafe {
            if has_title(window) {
                let what = DWMWA_USE_IMMERSIVE_DARK_MODE;
                let _ = DwmSetWindowAttribute(window, what, (&raw const dark).cast(), size);
            }
        }
        true.into()
    }
    each_window(color, LPARAM((!light).into()));
}

/// Puts a new window where all of it shows. The system can place it partly below the edge of the screen.
/// Call it on the thread of the windows.
pub fn place_window() {
    unsafe extern "system" fn place(window: HWND, _: LPARAM) -> BOOL {
        let mut now = RECT::default();
        let mut screen = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: the system gives a window of this thread, and both pointers are to values that live longer.
        unsafe {
            let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
            if IsWindowVisible(window).as_bool()
                && has_title(window)
                && GetWindowRect(window, &mut now).is_ok()
                && GetMonitorInfoW(monitor, &mut screen).as_bool()
            {
                // Without the taskbar.
                let (x, y, wide, high) = inside(now, screen.rcWork);
                let how = SWP_NOZORDER | SWP_NOACTIVATE;
                let _ = SetWindowPos(window, None, x, y, wide, high, how);
            }
        }
        true.into()
    }
    each_window(place, LPARAM(0));
}

/// The place and the size of a window that fits on the screen, as near as it gets to where it is.
fn inside(window: RECT, screen: RECT) -> (i32, i32, i32, i32) {
    let wide = (window.right - window.left).min(screen.right - screen.left);
    let high = (window.bottom - window.top).min(screen.bottom - screen.top);
    let x = window.left.clamp(screen.left, screen.right - wide);
    let y = window.top.clamp(screen.top, screen.bottom - high);
    (x, y, wide, high)
}

/// The taskbar shows only open windows.
pub fn to_tray() {}

pub fn open_notification_settings() {
    open_page("ms-settings:notifications");
}

pub fn open_bluetooth_settings() {
    open_page("ms-settings:bluetooth");
}

/// The system asks no person before a desktop app uses Bluetooth.
pub fn bluetooth() -> Permission {
    Permission::Allowed
}

/// Whether Bluetooth is on. The Bluetooth library says it on this system, so there is no answer here.
pub fn bluetooth_is_on() -> Option<bool> {
    None
}

pub fn ask_for_bluetooth() {}

/// The menu would stand inside the window. The screens, the tray icon, and the keys hold every choice.
pub const HAS_MENU: bool = false;

/// A session pauses while the computer sleeps.
pub const RUNS_ASLEEP: bool = false;

/// The word on the button that helps to switch Bluetooth on.
pub const TURN_ON_BLUETOOTH: Option<&str> = Some("Open settings");

pub fn turn_on_bluetooth() {
    open_bluetooth_settings();
}

pub fn open_calendar_settings() {}

/// Opens a page in the browser, or in the system settings.
pub fn open_page(url: &str) {
    let url = HSTRING::from(url);
    // SAFETY: the texts live longer than the call.
    let opened = unsafe { ShellExecuteW(None, w!("open"), &url, None, None, SW_SHOWNORMAL) };
    // The call is so old that it answers with a number: up to 32, it is an error.
    if opened.0 as usize <= 32 {
        eprintln!("A page does not open: {}", Error::last_os_error());
    }
}

pub fn login() -> Login {
    // The value is a path of any length, and only whether it is there counts.
    let mut size = 0;
    // SAFETY: the pointer is to a value that lives longer than the call.
    let entry = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            RUN_NAME,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
    };
    if entry.is_err() {
        return Login::Off;
    }
    // The first number is odd when the person switched it off in the settings of the system.
    match kept::<12>(RUN_ALLOWED, RUN_NAME, RRF_RT_REG_BINARY) {
        Some(answer) if answer[0] % 2 == 1 => Login::Waits,
        _ => Login::On,
    }
}

pub fn set_login(on: bool) -> Result<()> {
    if !on {
        // SAFETY: the texts are fixed.
        let gone = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, RUN_NAME) };
        return match gone {
            ERROR_FILE_NOT_FOUND => Ok(()),
            _ => gone.ok().map_err(Error::other),
        };
    }
    let app = std::env::current_exe()?;
    let app = app.to_str().ok_or(ErrorKind::InvalidInput)?;
    // The quotes keep a path with spaces in one piece.
    let written = write_text(RUN, RUN_NAME, &format!("\"{app}\""));
    written.ok().map_err(Error::other)
}

pub fn open_login_settings() {
    open_page("ms-settings:startupapps");
}

/// Whether an app can have keys that work in every app.
pub fn has_keys() -> bool {
    true
}

/// The keys to hold in a shortcut, for a message.
pub const MODIFIERS: &str = "Control, Alt, and Windows";

/// The keys as Windows writes them, such as "Ctrl+Alt+M".
/// `shown` gives the word of a key in the language of the app.
pub fn keys_name(keys: &Shortcut, shown: impl Fn(&str) -> String) -> String {
    let held = [
        (keys.command, "Win"),
        (keys.control, "Ctrl"),
        (keys.option, "Alt"),
        (keys.shift, "Shift"),
    ];
    let held = held.iter().filter(|(on, _)| *on).map(|(_, word)| *word);
    let words = held.chain(key_name(&keys.key)).map(shown);
    words.collect::<Vec<_>>().join("+")
}

/// Whether the system uses these keys itself. Windows refuses them when an app asks.
pub fn system_uses(_: &Shortcut) -> bool {
    false
}

type Listener = Box<dyn Fn(Signal)>;

thread_local! {
    /// The app, for the hidden window. Only the thread of that window has it.
    static LISTENER: RefCell<Option<Listener>> = const { RefCell::new(None) };
}

fn tell(signal: Signal) {
    LISTENER.with_borrow(|call| {
        if let Some(call) = call {
            call(signal);
        }
    });
}

/// What the hidden window does with each message.
unsafe extern "system" fn hear(window: HWND, message: u32, what: WPARAM, more: LPARAM) -> LRESULT {
    match (message, what.0 as u32) {
        (COME_FRONT, _) => tell(Signal::Front),
        (WM_POWERBROADCAST, PBT_APMSUSPEND) => tell(Signal::Sleep),
        (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC) => tell(Signal::Wake),
        // The system sends this many times for one change, and the window library then colors the title bar like the
        // system. So the app looks after the last one, and colors its title bar again.
        // SAFETY: the timer belongs to this window.
        (WM_SETTINGCHANGE, _) => unsafe {
            SetTimer(Some(window), 0, SETTLED, None);
        },
        (WM_TIMER, _) => {
            // SAFETY: as above.
            let _ = unsafe { KillTimer(Some(window), 0) };
            tell(Signal::Look);
        }
        // The person logs out. The system ends the app when this comes back, so the app gets the time to do it itself.
        (WM_ENDSESSION, 1..) => {
            tell(Signal::Quit);
            sleep(TO_END);
        }
        // Nobody closes a window that nobody sees.
        (WM_CLOSE, _) => return LRESULT(0),
        _ => {}
    }
    // SAFETY: these are the values that the system gave.
    unsafe { DefWindowProcW(window, message, what, more) }
}

/// Opens the hidden window, and passes its messages on until the app ends.
fn listen() -> windows::core::Result<()> {
    // SAFETY: the texts are fixed, `hear` lives as long as the app, and the window stays on this thread.
    unsafe {
        let app = GetModuleHandleW(None)?.into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(hear),
            hInstance: app,
            lpszClassName: EAR,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(windows::core::Error::from_thread());
        }
        // The system sends a change of the look and a logout only to a window of this kind, so it cannot be one
        // that takes messages alone.
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            EAR,
            None,
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(app),
            None,
        )?;
        // A computer that rests with a dark screen tells its sleep only to the ones that ask.
        if let Err(e) =
            RegisterSuspendResumeNotification(HANDLE(window.0), DEVICE_NOTIFY_WINDOW_HANDLE)
        {
            eprintln!("The computer does not tell each sleep: {e}");
        }
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

/// Calls back when the system tells the app something, as long as the app runs.
pub struct Watch;

impl Watch {
    /// It calls back on another thread.
    pub fn start(call: impl Fn(Signal) + Send + Sync + 'static) -> Self {
        spawn(move || {
            LISTENER.set(Some(Box::new(call)));
            if let Err(e) = listen() {
                eprintln!("The app does not hear the system: {e}");
            }
        });
        Self
    }
}

enum Note {
    Show(String, String),
    Permission(Box<dyn Fn(Permission) + Send>),
}

/// The place where the app shows its notifications.
fn notes() -> windows::core::Result<ToastNotifier> {
    // The system shows a notification only of an app that it knows, and an entry with a name is enough for that.
    write_text(APP_KEY, w!("DisplayName"), "Midmari").ok()?;
    // A notification without its icon still tells what it has to.
    if let Some(icon) = data_folder().map(|folder| folder.join("icon.png"))
        && std::fs::write(&icon, include_bytes!("../../../../assets/icon.png")).is_ok()
    {
        let _ = write_text(APP_KEY, w!("IconUri"), &icon.to_string_lossy());
    }
    // SAFETY: the name is a fixed text.
    let name = unsafe { APP.to_hstring() };
    ToastNotificationManager::CreateToastNotifierWithId(&name)
}

/// Shows a notification in the place of the one before. It is silent, because the app makes the sound.
fn show(
    place: &ToastNotifier,
    title: &str,
    text: &str,
    click: &Arc<dyn Fn() + Send + Sync>,
) -> windows::core::Result<ToastNotification> {
    let page = XmlDocument::new()?;
    page.LoadXml(h!(
        "<toast><visual><binding template='ToastGeneric'><text/><text/></binding></visual><audio silent='true'/></toast>"
    ))?;
    let lines = page.GetElementsByTagName(h!("text"))?;
    for (line, words) in (0..).zip([title, text]) {
        let words = page.CreateTextNode(&HSTRING::from(words))?;
        lines.Item(line)?.AppendChild(&words)?;
    }
    let note = ToastNotification::CreateToastNotification(&page)?;
    note.SetTag(h!("alert"))?;
    let click = click.clone();
    note.Activated(&TypedEventHandler::new(move |_, _| {
        click();
        Ok(())
    }))?;
    place.Show(&note)?;
    Ok(note)
}

/// Shows notifications, from a thread of its own.
pub struct Notifier(Sender<Note>);

impl Notifier {
    /// Hands the next alerts to the system. This one lets the app run, so the app posts each itself.
    pub fn plan(&self, _: &[Alert], _: bool) -> bool {
        false
    }

    /// Takes back the alerts that the system has.
    pub fn forget(&self) {}

    /// Takes the sound from the next alert, because the app makes it. It is false when the app cannot do that.
    pub fn quiet_next(&self) -> bool {
        false
    }

    /// Calls back when a person clicks a notification, on another thread.
    pub fn start(click: impl Fn() + Send + Sync + 'static) -> Self {
        let (sender, all) = channel();
        spawn(move || {
            let click: Arc<dyn Fn() + Send + Sync> = Arc::new(click);
            let place = notes()
                .inspect_err(|e| eprintln!("There are no notifications: {e}"))
                .ok();
            // The system tells a click only while the app holds the notification.
            let mut _last = None;
            for note in all {
                match (note, &place) {
                    (Note::Show(title, text), Some(place)) => {
                        match show(place, &title, &text, &click) {
                            Ok(shown) => _last = Some(shown),
                            Err(e) => eprintln!("The notification does not show: {e}"),
                        }
                    }
                    (Note::Show(..), None) => {}
                    (Note::Permission(tell), place) => {
                        tell(match place.as_ref().map(ToastNotifier::Setting) {
                            Some(Ok(NotificationSetting::Enabled)) => Permission::Allowed,
                            Some(Ok(_)) => Permission::Refused,
                            // Before the first notification, the system does not know the app.
                            Some(Err(_)) => Permission::Allowed,
                            None => Permission::Missing,
                        });
                    }
                }
            }
        });
        Self(sender)
    }

    pub fn permission(&self, tell: impl Fn(Permission) + Send + 'static) {
        let _ = self.0.send(Note::Permission(Box::new(tell)));
    }

    /// The system asks no person. It shows the notifications until the person switches them off.
    pub fn ask(&self, tell: impl Fn(Permission) + Send + 'static) {
        self.permission(tell);
    }

    pub fn post(&self, title: &str, text: &str, _: bool, _: bool) {
        let _ = self.0.send(Note::Show(title.into(), text.into()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_reads_as_windows_writes_it() {
        let keys: Shortcut = "control+option+shift+command+KeyM"
            .parse()
            .expect("a shortcut");
        assert_eq!(keys_name(&keys, str::to_owned), "Win+Ctrl+Alt+Shift+M");
    }

    #[test]
    fn the_system_names_its_folders_and_its_language() {
        assert!(downloads_folder().is_some_and(|path| path.is_absolute()));
        assert!(data_folder().is_some_and(|path| path.ends_with("Midmari")));
        assert!(language().starts_with(|first: char| first.is_ascii_lowercase()));
    }

    #[test]
    fn the_app_brings_the_time_zones() {
        assert!(jiff::tz::TimeZone::get("Africa/Cairo").is_ok());
    }

    #[test]
    fn a_window_fits_on_the_screen() {
        let place = |left, top, right, bottom| RECT {
            left,
            top,
            right,
            bottom,
        };
        let screen = place(0, 0, 1500, 860);
        assert_eq!(
            inside(place(180, 180, 600, 1000), screen),
            (180, 40, 420, 820)
        );
        assert_eq!(inside(place(20, 20, 440, 840), screen), (20, 20, 420, 820));
        let small = place(0, 0, 1366, 720);
        assert_eq!(inside(place(20, 20, 440, 840), small), (20, 0, 420, 720));
    }

    #[test]
    fn the_steady_clock_counts_seconds() {
        let start = steady();
        sleep(Duration::from_millis(200));
        assert!((0.1..5.0).contains(&(steady() - start)));
    }

    #[test]
    fn a_value_that_is_not_there_is_nothing() {
        let value = kept::<4>(LOOKS, w!("No such value"), RRF_RT_REG_DWORD);
        assert_eq!(value, None);
    }
}
