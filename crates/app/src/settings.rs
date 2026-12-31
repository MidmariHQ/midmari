//! The settings panel: it shows the settings of the app, and changes them at once.

use crate::connect::on;
use crate::controller::{App, Shared, command};
use crate::view_model::{self as view, position};
use crate::words::{self, tr};
use crate::{SettingsPanel, TimerWindow};
use midmari_adapters::audio::Cue;
use midmari_adapters::platform::{self, Permission};
use midmari_adapters::settings::Appearance;
use midmari_core::language::Language;
use midmari_core::routine::Sound;
use slint::{ComponentHandle, SharedString};
use std::rc::Rc;

const LOOKS: [Appearance; 3] = [Appearance::System, Appearance::Dark, Appearance::Light];
/// The choices for the free minutes around a meeting.
const AROUND: [u32; 4] = [0, 5, 10, 15];
/// One step of the working hours, in minutes.
const HOURS_STEP: f64 = 15.0;

impl App {
    /// Slides the settings into the window, on their first page.
    pub fn open_settings(&mut self) {
        if self.panel_is_open() {
            return;
        }
        let Some(window) = self.window.upgrade() else {
            return;
        };
        // The mini window has no room for the panel.
        self.leave_mini();
        window.global::<SettingsPanel>().set_open(true);
        window.global::<SettingsPanel>().set_about(false);
        self.turn_to(0);
        self.turn_mills(0);
        self.show_settings();
    }

    pub fn open_about(&mut self) {
        self.open_settings();
        if let Some(window) = self.window.upgrade() {
            window.global::<SettingsPanel>().set_about(true);
        }
    }

    pub fn close_settings(&mut self) {
        if let Some(window) = self.window.upgrade() {
            window.global::<SettingsPanel>().set_open(false);
        }
        self.leave_keys();
        self.stop_seeking();
        self.listen(None);
    }

    fn panel_is_open(&self) -> bool {
        let window = self.window.upgrade();
        window.is_some_and(|w| w.global::<SettingsPanel>().get_open())
    }

    /// Shows the settings of the app in the panel. A closed panel shows them when it opens.
    pub(crate) fn show_settings(&self) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let w = window.global::<SettingsPanel>();
        if !w.get_open() {
            return;
        }
        let (a, s) = (self, &self.settings);
        let system = platform::asks_for_less_motion();
        w.set_system_less_motion(system);
        w.set_less_motion(s.less_motion || system);
        w.set_look(position(&LOOKS, &s.theme));
        // The system is the first choice.
        let language = s.language.map_or(0, |l| 1 + position(&Language::ALL, &l));
        w.set_language(language);
        w.set_scene(a.all_scenes_number());
        w.set_save_battery(s.save_battery);
        w.set_awake(s.keep_awake);
        w.set_can_keep_awake(platform::keeps_awake());
        w.set_sound(a.sound_number(s.sound.unwrap_or(Sound::Bell)));
        w.set_alerts(!s.mute_alerts);
        w.set_alert_volume((s.alert_volume * 100.0).round());
        w.set_scene_sound(!s.mute_scenes);
        w.set_can_make_way(platform::tells_others());
        w.set_makes_way(s.makes_way);
        w.set_scene_volume((s.scene_volume * 100.0).round());
        w.set_notify(s.notifications);
        w.set_can_notify(a.permission != Permission::Missing);

        let (note, action) = match a.permission {
            Permission::Allowed => (
                tr!("When a new step starts and Midmari is in the background"),
                SharedString::new(),
            ),
            Permission::NotAsked => (
                tr!("Shows every step change when Midmari is in the background"),
                tr!("Turn on"),
            ),
            Permission::Refused => (tr!("Blocked in your system settings"), tr!("Open settings")),
            Permission::Missing => (tr!("Not available on this system"), SharedString::new()),
        };
        a.show_general(&w);
        a.show_mills();
        w.set_accounts(a.accounts);
        a.show_slack(&w);
        a.show_calendars(&w);
        w.set_work_starts(view::clock(f64::from(s.work_starts)).into());
        w.set_work_ends(view::clock(f64::from(s.work_ends)).into());
        w.set_free_around(position(&AROUND, &s.free_around));
        let own = a.routines.iter().filter(|r| !r.preset).count();
        let calendars = s.calendar_links.len() + usize::from(s.calendar == Some(true));
        let calendars = if a.accounts { calendars } else { 0 };
        let kept = crate::data::counted(&[
            (a.records.len(), words::sessions),
            (own, words::routines),
            (a.scenes.own().len(), words::scenes),
            (a.sounds.own().len(), words::sounds),
            (a.goals.len(), words::goals),
            (a.tasks.len(), words::tasks),
            (a.day.plans.len(), words::planned_routines),
            (a.day.by_hand.len(), words::meetings),
            (s.treadmills.list().len(), words::treadmills),
            (calendars, words::calendars),
        ]);
        let slack = s.slack.as_ref().filter(|_| a.accounts);
        let slack = slack.map(|_| "Slack".into());
        w.set_kept(words::list(kept.into_iter().chain(slack)));
        w.set_notify_note(note);
        w.set_notify_action(action);
    }
}

/// Takes the values of the panel into the settings.
fn read(a: &mut App, w: &SettingsPanel) {
    let scene = a.choice_of_all(w.get_scene());
    let sound = a.settings.sound.unwrap_or(Sound::Bell);
    let sound = a.choice_of_sound(sound, w.get_sound());
    let s = &mut a.settings;
    s.theme = LOOKS[w.get_look() as usize];
    s.language = match w.get_language() {
        0 => None,
        n => Some(Language::ALL[n as usize - 1]),
    };
    s.scene = scene;
    s.save_battery = w.get_save_battery();
    s.keep_awake = w.get_awake();
    if !w.get_system_less_motion() {
        s.less_motion = w.get_less_motion();
    }
    s.sound = Some(sound);
    s.mute_alerts = !w.get_alerts();
    s.alert_volume = w.get_alert_volume() / 100.0;
    s.mute_scenes = !w.get_scene_sound();
    s.scene_volume = w.get_scene_volume() / 100.0;
    s.makes_way = w.get_makes_way();
    s.notifications = w.get_notify();
    let status = w.get_slack_status();
    if status != words::name(&s.slack_status) {
        s.slack_status = status.into();
    }
    s.slack_quiet = w.get_slack_quiet();
    s.free_around = AROUND[w.get_free_around() as usize];
}

fn set_hours(a: &mut App, end: bool, minute: f64) {
    let mut hours = a.my_day().hours;
    if end {
        hours.end_at(minute);
    } else {
        hours.start_at(minute);
    }
    a.settings.work_starts = hours.from as u32;
    a.settings.work_ends = hours.to as u32;
    a.use_settings();
    a.show_my_day();
}

pub(crate) fn connect(window: &TimerWindow, app: &Shared) {
    let panel = window.global::<SettingsPanel>();
    let (weak, shared) = (window.as_weak(), Rc::downgrade(app));
    panel.on_changed_by_hand(move || {
        if let (Some(w), Some(app)) = (weak.upgrade(), shared.upgrade()) {
            command(&app, |a| {
                read(a, &w.global::<SettingsPanel>());
                a.use_settings();
            });
        }
    });
    on!(app, panel, on_leave, |a| a.close_settings());
    crate::general::connect(window, app);
    crate::scenes::connect(window, app);
    crate::sounds::connect(window, app);
    crate::treadmills::connect(window, app);
    crate::data::connect(window, app);
    on!(app, panel, on_export, |a| a.export());
    on!(app, panel, on_delete_all, |a| a.delete_all());
    on!(app, panel, on_connect_slack, |a| a.connect_slack());
    on!(app, panel, on_leave_slack, |a| a.leave_slack_login());
    on!(app, panel, on_disconnect_slack, |a| a.disconnect_slack());
    on!(app, panel, on_connect_calendar, |a| a.connect_calendar());
    on!(app, panel, on_leave_calendar, |a| a.leave_calendar());
    on!(app, panel, on_pick_own_calendar, |a, n| a
        .pick_own_calendar(n as usize));
    on!(app, panel, on_read_calendars, |a| a.read_calendars_again());
    on!(app, panel, on_remove_link, |a, n| a
        .remove_calendar_link(n as usize));
    on!(app, panel, on_add_link, |a, text| a
        .add_calendar_link(&text));
    let shared = Rc::downgrade(app);
    panel.on_show_calendar(move |n, on| {
        if let Some(app) = shared.upgrade() {
            command(&app, |a| a.show_calendar(n as usize, on));
        }
    });
    let shared = Rc::downgrade(app);
    panel.on_step_hours(move |end, n| {
        if let Some(app) = shared.upgrade() {
            command(&app, |a| {
                let s = &a.settings;
                let now = f64::from(if end { s.work_ends } else { s.work_starts });
                set_hours(a, end, now + f64::from(n) * HOURS_STEP);
            });
        }
    });
    let shared = Rc::downgrade(app);
    panel.on_enter_hours(move |end, text| {
        if let (Some(app), Some(minute)) = (shared.upgrade(), view::parse_clock(&text)) {
            command(&app, |a| set_hours(a, end, minute));
        }
    });
    let shared = Rc::downgrade(app);
    panel.on_listen(move |n| {
        if let Some(app) = shared.upgrade() {
            app.borrow()
                .play([Cue::Focus, Cue::Rest, Cue::Finish][n as usize]);
        }
    });
    let shared = Rc::downgrade(app);
    panel.on_allow_notifications(move || {
        if let Some(app) = shared.upgrade() {
            let a = app.borrow();
            if a.permission == Permission::Refused {
                platform::open_notification_settings();
            } else {
                a.ask_for_notifications();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use crate::controller::{Controller, Outside};
    use crate::{SceneBook, SettingsPanel, Theme};
    use slint::ComponentHandle;

    #[test]
    fn the_settings_open_on_their_first_page_with_the_values_of_now() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let panel = c.window.global::<SettingsPanel>();
        let book = c.window.global::<SceneBook>();
        c.window.invoke_open_settings();
        book.invoke_turn(1);
        book.invoke_open(2);
        // Opening it again leaves a person where they are.
        c.window.invoke_open_settings();
        assert_eq!((panel.get_open(), book.get_page()), (true, 2));
        panel.invoke_leave();
        assert!(!panel.get_open());

        // A change on the timer, while the settings are closed.
        c.set_settings(|s| s.keep_awake = !panel.get_awake());
        let before = panel.get_awake();
        c.window.invoke_open_settings();
        assert_eq!((panel.get_awake(), book.get_page()), (!before, 0));

        // A choice in the panel shows on the timer at once.
        let theme = c.window.global::<Theme>();
        for (choice, is_light) in [(2, true), (1, false)] {
            panel.set_look(choice);
            panel.invoke_changed_by_hand();
            assert_eq!(theme.get_light(), is_light);
        }
    }
}
