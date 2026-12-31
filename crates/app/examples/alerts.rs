//! Measures how well alerts arrive on macOS with no window open, and when the computer sleeps.
//! It is not part of the app that ships. Start it with `scripts/alerts.sh`.
//!
//! For each time it does three things:
//! - `timer`: a timer of the app, as the session uses it.
//! - `planned`: a notification that macOS holds until its time.
//! - `careful`: the same, but the app removes it when the computer is about to sleep.

#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    macos::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("This test is for macOS.");
}

#[cfg(target_os = "macos")]
mod macos {
    use block2::RcBlock;
    use objc2::runtime::Bool;
    use objc2_app_kit::{
        NSWorkspace, NSWorkspaceDidWakeNotification, NSWorkspaceWillSleepNotification,
    };
    use objc2_foundation::{NSArray, NSError, NSNotification, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNMutableNotificationContent, UNNotification,
        UNNotificationRequest, UNNotificationSettings, UNNotificationSound,
        UNTimeIntervalNotificationTrigger, UNUserNotificationCenter,
    };
    use slint::{Timer, TimerMode};
    use std::cell::Cell;
    use std::fs::File;
    use std::io::Write;
    use std::ptr::NonNull;
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    static OUT: OnceLock<Mutex<File>> = OnceLock::new();
    static START: OnceLock<f64> = OnceLock::new();

    fn now() -> f64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64())
    }

    /// Writes one line with the seconds since the start on the wall clock.
    fn log(line: &str) {
        let at = now() - START.get_or_init(now);
        if let Some(Ok(mut out)) = OUT.get().map(Mutex::lock) {
            let _ = writeln!(out, "{at:8.2}  {line}");
        }
    }

    fn arg(n: usize) -> Option<String> {
        std::env::args().nth(n)
    }

    /// The first argument is the file for the results, the second the times in seconds.
    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let path = arg(1).ok_or("Give a file for the results.")?;
        let _ = OUT.set(Mutex::new(File::create(path)?));
        let times: Vec<u32> = arg(2)
            .unwrap_or_else(|| "20,60,180".into())
            .split(',')
            .map(str::parse)
            .collect::<Result<_, _>>()?;
        log("started, no window");
        // A window that never opens starts the same event loop as the app.
        let _window = midmari::TimerWindow::new()?;
        let careful: Vec<String> = times.iter().map(|t| format!("careful {t}")).collect();
        watch_sleep(careful);
        ask(times);
        slint::run_event_loop_until_quit()?;
        Ok(())
    }

    fn ask(times: Vec<u32>) {
        let center = UNUserNotificationCenter::currentNotificationCenter();
        let answer = RcBlock::new(move |granted: Bool, error: *mut NSError| {
            // SAFETY: the system passes null or an error that lives for this call.
            let error = unsafe { error.as_ref() }.map(|e| e.localizedDescription().to_string());
            log(&format!("allowed: {}, error: {error:?}", granted.as_bool()));
            let times = times.clone();
            let _ = slint::invoke_from_event_loop(move || plan(&times));
        });
        center.requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
            &answer,
        );
        let settings = RcBlock::new(|s: NonNull<UNNotificationSettings>| {
            // SAFETY: the system passes settings that live for this call.
            let s = unsafe { s.as_ref() };
            log(&format!(
                "settings: permission {:?}, alerts {:?}, sound {:?}",
                s.authorizationStatus(),
                s.alertSetting(),
                s.soundSetting()
            ));
        });
        center.getNotificationSettingsWithCompletionHandler(&settings);
    }

    fn plan(times: &[u32]) {
        let begin = now();
        let awake = Instant::now();
        let center = UNUserNotificationCenter::currentNotificationCenter();
        center.removeAllDeliveredNotifications();
        for &t in times {
            for kind in ["planned", "careful"] {
                send(&format!("{kind} {t}"), f64::from(t));
            }
            let target = begin + f64::from(t);
            Timer::single_shot(Duration::from_secs(t.into()), move || {
                log(&format!("timer {t}: {:+.2} s", now() - target));
            });
        }
        send("removed", 10.0);
        Timer::single_shot(Duration::from_secs(5), || remove(&["removed".into()]));
        log("planned");

        // The session wakes the app once a second, also without a window.
        let last = f64::from(times.iter().copied().max().unwrap_or(0));
        let (before, worst) = (Cell::new((begin, awake)), Cell::new(0.0_f64));
        let done = Cell::new(false);
        let tick = Box::leak(Box::new(Timer::default()));
        tick.start(TimerMode::Repeated, Duration::from_secs(1), move || {
            let (wall, clock) = before.replace((now(), Instant::now()));
            let (wall, clock) = (now() - wall, clock.elapsed().as_secs_f64());
            if wall - clock > 1.0 {
                log(&format!("slept for {:.1} s", wall - clock));
            }
            worst.set(worst.get().max(clock - 1.0));
            if now() > begin + last + 10.0 && !done.replace(true) {
                log(&format!("the tick was at most {:.2} s late", worst.get()));
                report(begin);
            }
        });
    }

    fn send(id: &str, secs: f64) {
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str("Midmari alert test"));
        content.setBody(&NSString::from_str(id));
        content.setSound(Some(&UNNotificationSound::defaultSound()));
        let trigger =
            UNTimeIntervalNotificationTrigger::triggerWithTimeInterval_repeats(secs, false);
        let id = NSString::from_str(id);
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &id,
            &content,
            Some(&trigger),
        );
        let answer = RcBlock::new(|error: *mut NSError| {
            // SAFETY: the system passes null or an error that lives for this call.
            if let Some(e) = unsafe { error.as_ref() } {
                log(&format!("not planned: {}", e.localizedDescription()));
            }
        });
        UNUserNotificationCenter::currentNotificationCenter()
            .addNotificationRequest_withCompletionHandler(&request, Some(&answer));
    }

    fn remove(ids: &[String]) {
        let ids: Vec<_> = ids.iter().map(|id| NSString::from_str(id)).collect();
        UNUserNotificationCenter::currentNotificationCenter()
            .removePendingNotificationRequestsWithIdentifiers(&NSArray::from_retained_slice(&ids));
    }

    fn watch_sleep(careful: Vec<String>) {
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        let sleep = RcBlock::new(move |_: NonNull<NSNotification>| {
            remove(&careful);
            log("about to sleep: removed the careful ones");
        });
        let wake = RcBlock::new(|_: NonNull<NSNotification>| log("awake again"));
        // SAFETY: both names come from the system, no object is passed, and the blocks run on this thread.
        unsafe {
            for (name, block) in [
                (NSWorkspaceWillSleepNotification, &sleep),
                (NSWorkspaceDidWakeNotification, &wake),
            ] {
                let observer = center.addObserverForName_object_queue_usingBlock(
                    Some(name),
                    None,
                    None,
                    block,
                );
                std::mem::forget(observer);
            }
        }
    }

    /// Lists what macOS delivered, with the difference to the time that was asked for, and ends.
    fn report(begin: f64) {
        let list = RcBlock::new(move |all: NonNull<NSArray<UNNotification>>| {
            // SAFETY: the system passes an array that lives for this call.
            let all = unsafe { all.as_ref() };
            let mut lines: Vec<(f64, String)> = all
                .iter()
                .map(|n| {
                    let id = n.request().identifier().to_string();
                    let at = n.date().timeIntervalSince1970() - begin;
                    let asked = id.rsplit(' ').next().and_then(|t| t.parse::<f64>().ok());
                    let late = asked.map_or(String::new(), |t| format!(": {:+.2} s", at - t));
                    (at, format!("delivered {id}{late}"))
                })
                .collect();
            lines.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, line) in &lines {
                log(line);
            }
            log(&format!("done, {} delivered", lines.len()));
            let _ = slint::quit_event_loop();
        });
        UNUserNotificationCenter::currentNotificationCenter()
            .getDeliveredNotificationsWithCompletionHandler(&list);
    }
}
