//! Connects the session, the screen, and the clock. It holds no rules of its own.

use crate::away::Away;
use crate::calendars::CalendarState;
use crate::clock::Moment;
use crate::connect::{connect, connect_tray};
use crate::data::DataNews;
use crate::day::{self, DayState};
use crate::editor::{self, Editor};
use crate::general::General;
use crate::keeper::{Data, Mark};
use crate::pictures::{PictureNews, Pictures};
use crate::scenes::Book;
use crate::show::{LINES, SCENE};
use crate::slack::{SlackNews, SlackState};
use crate::sounds::SoundNews;
use crate::stats::{self, StatsView};
use crate::treadmill::Mills;
use crate::welcome;
use crate::words::{self, tr};
use crate::{Theme, TimerWindow, Tray, view_model as view};
use midmari_adapters::audio::{Audio, Cue};
use midmari_adapters::calendar::News as CalendarNews;
use midmari_adapters::phrases::{self, Phrases};
use midmari_adapters::platform::{self, Awake, Keys, Notifier, Permission, Signal, Watch};
use midmari_adapters::settings::{Appearance, Settings, SettingsFile};
use midmari_adapters::storage::{Saved, Storage};
use midmari_adapters::treadmill::News as MillNews;
use midmari_adapters::treadmill::{Device, Marker, log};
use midmari_core::belt::{Belt, UNWATCHED};
use midmari_core::history::{Goal, Record};
use midmari_core::language::Language;
use midmari_core::planner::{Meeting, Planned};
use midmari_core::repeat::Repeat;
use midmari_core::routine::{Kind, Routine, Scene, Sound, presets, short_rest};
use midmari_core::scene::{self, Scenes};
use midmari_core::session::{Event, SHORTEST, Session, State, slept};
use midmari_core::sound::{OwnSound, Sounds};
use midmari_core::task::Task;
use slint::{ComponentHandle, ModelRc, PlatformError, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime};

/// What the app uses outside itself. The checks leave parts of it out.
#[derive(Default)]
pub struct Outside {
    /// The folder of the settings. Without one, nothing is saved.
    pub settings: Option<PathBuf>,
    /// The folder of the database. Without one, nothing is kept.
    pub data: Option<PathBuf>,
    /// The folder for the pictures of a person's scenes.
    pub pictures: Option<PathBuf>,
    /// The folder for the sounds of a person.
    pub sounds: Option<PathBuf>,
    /// Whether a sound reaches the speakers.
    pub sound: bool,
    /// The tray icon, the notifications of the system, and its wish for less motion.
    pub system: bool,
    /// Calendars and Slack. The app does not offer them, so only the checks turn them on.
    pub accounts: bool,
    /// A fixed time in minutes after midnight, for pictures that never change.
    pub now: Option<f64>,
    /// The meetings and the planned routines of a day that is the same in every picture.
    pub scenes: Vec<scene::Look>,
    pub own_sounds: Vec<OwnSound>,
    pub meetings: Vec<Meeting>,
    pub plans: Vec<Planned>,
    pub tasks: Vec<Task>,
    pub records: Vec<Record>,
}

impl Outside {
    /// Everything that a person uses.
    pub fn real() -> Self {
        Self {
            settings: platform::settings_folder(),
            data: platform::data_folder(),
            pictures: platform::data_folder().map(|folder| folder.join("pictures")),
            sounds: platform::data_folder().map(|folder| folder.join("sounds")),
            sound: true,
            system: true,
            ..Self::default()
        }
    }
}

/// The time between two looks at the power supply.
const BATTERY: Duration = Duration::from_secs(15);

/// The time to pause the session and to stop the belt before the computer sleeps.
const BEFORE_SLEEP: Duration = Duration::from_secs(4);
/// A time without the app that the log mentions while a belt needs it, in seconds.
const GAP: f64 = 2.0;

/// What a session is for: a planned routine that it takes the place of, and a task.
#[derive(Clone, Default, Debug)]
pub(crate) struct Purpose {
    pub plan: Option<String>,
    pub task: Option<String>,
}

pub(crate) struct App {
    pub window: slint::Weak<TimerWindow>,
    pub settings: Settings,
    /// The language on the screen.
    speaks: Option<Language>,
    pub permission: Permission,
    pub file: Option<SettingsFile>,
    pub audio: Option<Audio>,
    pub notifier: Option<Notifier>,
    pub tray: Option<Tray>,
    /// The app itself, for what comes later, such as the tray icon.
    pub me: Weak<RefCell<App>>,
    pub awake: Option<Awake>,
    /// The keys that work in every app.
    pub keys: Option<Keys>,
    pub general: General,
    pub welcome: welcome::Choice,
    /// The presets, and then yours.
    pub routines: Vec<Routine>,
    /// The scenes that a person made or changed, and their pictures.
    pub scenes: Scenes,
    pub pictures: Pictures,
    pub book: Book,
    /// The sounds that a person added, and the folder of their files.
    pub sounds: Sounds,
    pub sound_folder: Option<PathBuf>,
    /// The picture of the scene is on the way.
    pub scene_waits: bool,
    pub data: Data,
    pub storage: Option<Storage>,
    pub goals: Vec<Goal>,
    pub tasks: Vec<Task>,
    /// The ID of the task of the session.
    pub task: Option<String>,
    /// The planned routine that the session took the place of.
    pub planned: Option<String>,
    pub repeats: Vec<Repeat>,
    /// The sessions that are over.
    pub records: Vec<Record>,
    /// The record of the session that is live.
    pub open: Option<Record>,
    pub saved: Option<(Mark, Instant)>,
    /// The record of the last session that ended, for the finish.
    pub kept: Option<String>,
    pub editor: Editor,
    pub stats: StatsView,
    /// What the button of the message at the bottom does.
    pub undo: Option<Undo>,
    pub inbox: Receiver<News>,
    pub news: Sender<News>,
    pub session: Session,
    pub belt: Belt,
    pub mills: Mills,
    pub slack: SlackState,
    /// Whether the computer ran on its battery at the last look, and when that was.
    pub battery: (bool, Option<Instant>),
    /// The app may use the devices of a person.
    pub outside: bool,
    /// The routine that comes back after a rest on its own.
    pub before: Option<Routine>,
    /// The steady clock at the last look.
    pub last: f64,
    /// The wall clock at `last`, to notice that the computer slept.
    pub last_wall: SystemTime,
    /// The session runs until the computer sleeps, and then asks whether to go on.
    pub held: bool,
    /// The seconds of the last sleep.
    pub asleep: f64,
    /// The time while a phone shows another app, or its screen is off.
    pub away: Away,
    pub question: Option<Question>,
    pub fixed_now: Option<f64>,
    /// The meetings of today from every place, in the order of the day.
    pub meetings: Vec<Meeting>,
    pub calendars: CalendarState,
    /// Whether the app offers calendars and Slack.
    pub accounts: bool,
    pub day: DayState,
    /// When the session started.
    pub began: Moment,
    pub speed: f64,
    pub counted: Option<u32>,
    pub digits: [String; 4],
    pub rolling: Option<Instant>,
    pub ring_at: f64,
    pub lines: f64,
    pub scene: f64,
    pub waves: Rc<VecModel<SharedString>>,
    pub timer: Timer,
    pub note: Timer,
}

/// A question of the dialog.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Question {
    Slept,
    Recovered,
}

/// An action that a message offers for a few seconds.
pub(crate) type Undo = Box<dyn FnOnce(&mut App)>;

/// What another thread tells the app.
pub(crate) enum News {
    Permission(Permission),
    Loaded(Box<Result<Saved, String>>),
    NotSaved(String),
    Data(DataNews),
    /// From the connection with this number.
    Mill(u32, MillNews),
    /// A search, and what it says.
    Search(u32, MillNews),
    Slack(SlackNews),
    Calendar(CalendarNews),
    Picture(PictureNews),
    Sound(SoundNews),
    Signal(Signal),
}

pub(crate) type Shared = Rc<RefCell<App>>;

impl App {
    /// Three routines that the tray offers beside the current one.
    pub fn others(&self) -> Vec<usize> {
        let current = &self.session.routine.id;
        let others = (0..self.routines.len()).filter(move |&k| self.routines[k].id != *current);
        others.take(3).collect()
    }

    /// The scene that shows now: your choice for every routine, or the one of the step.
    pub fn scene_now(&self) -> Scene {
        let s = &self.session;
        s.routine.scene_with(s.step().scene, self.settings.scene)
    }

    /// Asks from time to time whether the computer runs on its battery.
    fn look_at_battery(&mut self) {
        let (_, looked) = self.battery;
        if self.outside && looked.is_none_or(|at| at.elapsed() >= BATTERY) {
            self.battery = (platform::is_on_battery(), Some(Instant::now()));
            self.save_battery();
        }
    }

    pub fn save_battery(&self) {
        if let Some(w) = self.window.upgrade() {
            w.set_saves_battery(self.settings.save_battery && self.battery.0);
        }
    }

    /// Keeps the screen awake while the window is open or a session runs.
    pub fn hold_awake(&mut self) {
        let visible = self.window.upgrade().is_some_and(|w| self.shows(&w));
        let hold = platform::keeps_awake()
            && self.settings.keep_awake
            && (visible || self.session.state == State::Running);
        if hold != self.awake.is_some() {
            self.awake = hold
                .then(Awake::start)
                .and_then(|r| r.map_err(|e| eprintln!("The screen can sleep: {e}")).ok());
        }
    }

    /// Uses the settings everywhere, and saves them.
    pub fn use_settings(&mut self) {
        self.set_belt();
        self.save_battery();
        self.save_settings();
        self.use_look();
        if let Some(w) = self.window.upgrade() {
            w.set_keep_awake(self.settings.keep_awake);
            w.set_today(self.settings.show_today);
            w.set_look(self.all_scenes_number());
        }
        self.show_settings();
        self.show_all();
    }

    pub fn save_settings(&self) {
        if let Some(file) = &self.file {
            file.save(&self.settings);
        }
    }

    /// Whether the system wants less motion. The checks see the movements on every computer.
    pub fn asks_for_less_motion(&self) -> bool {
        self.outside && platform::asks_for_less_motion()
    }

    /// Takes over the look of the system, and what it offers.
    pub fn use_look(&mut self) {
        self.use_language();
        let awake = platform::keeps_awake();
        if let Some(w) = self.window.upgrade() {
            let theme = w.global::<Theme>();
            theme.set_light(self.is_light());
            platform::color_title(self.is_light());
            theme.set_less_motion(self.settings.less_motion || self.asks_for_less_motion());
            w.set_can_keep_awake(awake);
            w.set_has_menu(platform::HAS_MENU);
            w.global::<crate::SettingsPanel>()
                .set_desktop(platform::HAS_DESKTOP);
        }
        if let Some(tray) = &self.tray {
            tray.set_can_keep_awake(awake);
        }
    }

    /// Slint changes its own texts. The ones that Rust wrote need to be written again, on each screen.
    fn use_language(&mut self) {
        let language = self.language();
        let Some(w) = self.window.upgrade() else {
            return;
        };
        if self.speaks == Some(language) {
            return;
        }
        self.speaks = Some(language);
        let theme = w.global::<Theme>();
        theme.set_rtl(language.reads_from_the_right());
        theme.set_language(language.code().into());
        // The check of the catalogs makes sure that each language is there.
        if let Err(e) = slint::select_bundled_translation(language.code()) {
            eprintln!("The app stays in English: {e}");
        }
        words::load(&w);
        phrases::speak(Phrases {
            mirrored: language.reads_from_the_right(),
            skip: tr!("Skip").into(),
            stop: tr!("Stop").into(),
            goes_on: tr!("Your session continues").into(),
            open_app: tr!("Open Midmari to see the step").into(),
            running: tr!("Session in progress").into(),
            changes: tr!("Step changes").into(),
            changes_silent: tr!("Step changes without sound").into(),
            open: tr!("Open").into(),
            on_screen: tr!("Session in progress, app open").into(),
            pauses: tr!("Pauses the session").into(),
            connected: tr!("You can close this page and go back to Midmari.").into(),
            not_connected: tr!("Slack isn't connected. You can close this page.").into(),
            nothing: tr!("Nothing here.").into(),
            planned: tr!("Planned in Midmari").into(),
        });
        // The lasting notification gets the new texts at the next look at the session.
        self.away.draw_again();
        self.editor.message = SharedString::new();
        self.show_scene_names();
        self.show_sound_names();
        self.show_menu();
        self.show_welcome();
        self.show_all();
        self.show_kept();
        self.show_my_day();
        self.show_routines();
        self.show_stats();
        self.show_notice();
        self.show_settings();
        self.show_book();
    }

    /// Adds the tray icon where the system shows one. Without it, the app ends with its window.
    fn add_tray(&mut self) {
        if !self.outside || self.tray.is_some() || !platform::stays_in_tray() {
            return;
        }
        match Tray::new() {
            Ok(tray) => {
                connect_tray(&tray, &self.me);
                self.tray = Some(tray);
            }
            Err(e) => eprintln!("There is no tray icon: {e}"),
        }
    }

    pub fn language(&self) -> Language {
        // A check looks the same on every computer.
        let system = if self.outside {
            platform::language()
        } else {
            String::new()
        };
        Language::shown(self.settings.language, &system)
    }

    pub fn is_light(&self) -> bool {
        match self.settings.theme {
            Appearance::System => !platform::is_dark(),
            look => look == Appearance::Light,
        }
    }

    /// The other look than the one that shows. From then on, the app keeps it and no longer follows the system.
    pub fn switch_theme(&mut self) {
        self.settings.theme = if self.is_light() {
            Appearance::Dark
        } else {
            Appearance::Light
        };
        self.use_settings();
    }

    /// Takes over what a person changed on the timer screen or in its menu.
    pub fn choices(&mut self) {
        let Some(w) = self.window.upgrade() else {
            return;
        };
        let theme = w.global::<Theme>();
        let mut new = self.settings.clone();
        if !self.asks_for_less_motion() {
            new.less_motion = theme.get_less_motion();
        }
        new.keep_awake = w.get_keep_awake();
        new.show_today = w.get_today();
        new.scene = self.choice_of_all(w.get_look());
        let other_scene = new.scene != self.settings.scene;
        if new != self.settings {
            self.settings = new;
            self.use_settings();
            // The choice is for all presets, so a routine of a person keeps its scene.
            let routine = &self.session.routine;
            if other_scene && !routine.preset {
                let name = words::name(&routine.name);
                self.say(tr!("{0} has its own scene. Change it in Routines.", name));
            }
        }
    }

    pub fn ask_for_notifications(&self) {
        if let Some(notifier) = &self.notifier {
            let app = Handle::of(self);
            notifier.ask(move |answer| app.tell(News::Permission(answer)));
        }
    }

    /// Reads what the system allows now. A person can change it there at any time.
    pub fn check_permission(&self) {
        if let Some(notifier) = &self.notifier {
            let app = Handle::of(self);
            notifier.permission(move |answer| app.tell(News::Permission(answer)));
        }
    }

    /// The mini window grows to the usual size when a person opens the app from the tray.
    pub fn leave_mini(&self) {
        if let Some(w) = self.window.upgrade()
            && w.get_mini()
        {
            w.invoke_pick_size(0);
        }
    }

    /// Opens the window after this command. An opening window calls the app, which is in use until then.
    pub fn open_window(&mut self) {
        let me = self.me.clone();
        Timer::single_shot(Duration::ZERO, move || {
            let Some(app) = me.upgrade() else { return };
            let window = app.borrow().window.upgrade();
            if let Some(w) = window {
                if let Err(e) = w.show() {
                    eprintln!("The window does not open: {e}");
                }
                // On iOS, Slint can skip the first picture after a return, and then draws no change until someone asks.
                w.window().request_redraw();
                platform::color_title(app.borrow().is_light());
                platform::place_window();
                platform::to_front();
            }
            command(&app, |a| {
                a.hold_awake();
                a.show_all();
            });
        });
    }

    pub fn catch_up(&mut self) {
        let now = platform::steady();
        let awake = now - self.last;
        let wall = SystemTime::now();
        // A clock that went back is not sleep.
        let passed = wall
            .duration_since(self.last_wall)
            .map_or(0.0, |d| d.as_secs_f64());
        (self.last, self.last_wall) = (now, wall);
        let gap = slept(passed, awake).filter(|_| !platform::RUNS_ASLEEP);
        self.asleep += gap.unwrap_or_default();
        let mut secs = awake * self.speed;
        self.look_at_battery();
        let unwatched = self.away.is_off() && self.needs_the_app();
        if unwatched && awake > GAP {
            log::note(&format!("the app did not run for {awake:.0} s"));
        }
        if unwatched && awake > UNWATCHED {
            // The system did not let the app run, so nobody watched the belt.
            self.belt.miss(secs);
            self.leave_belt();
            // A step without a speed goes on, and the next walk waits.
            let events = self.session.advance(std::mem::take(&mut secs));
            self.after(&events);
        }
        if self.session.state != State::Running {
            self.advance(secs);
            self.after_belt();
            // The time of the end moves on while nothing runs.
            if self.session.state != State::Finished {
                self.show_all();
            }
            return;
        }
        let events = self.advance(secs);
        if let Some(asleep) = gap
            && self.session.pause()
        {
            self.show_all();
            self.ask_after_sleep(asleep);
            return;
        }
        if events.is_empty() {
            self.show_time(true);
            self.show_tray();
            let count = self.session.countdown();
            let counts = count.is_some() && count != self.counted && self.speed < 10.0;
            // Only now, because a call can stop the sound of the app at any time before.
            if counts && self.sounds_next() {
                self.play(Cue::Count);
                if let Some(w) = self.window.upgrade() {
                    w.set_pulse_count(w.get_pulse_count() + 1);
                }
            }
            self.counted = count;
        } else {
            self.after(&events);
            self.away.told();
        }
        self.after_belt();
    }

    pub fn after(&mut self, events: &[Event]) {
        let Some(last) = events.last() else {
            return self.show_all();
        };
        if *last == Event::Finished && self.before.is_some() {
            self.tell(Cue::Focus, *last);
            if let Some(before) = self.before.take() {
                self.load(before);
            }
            return self.say(tr!("Your rest is over"));
        }
        self.show_all();
        let s = &self.session;
        let step = s.step();
        let cue = match (last, step.kind) {
            (Event::Finished, _) => Cue::Finish,
            (_, Kind::Prepare) => Cue::Prepare,
            (_, Kind::Focus) => Cue::Focus,
            (_, Kind::Rest) => Cue::Rest,
        };
        self.tell(cue, *last);
        if *last == Event::Finished
            && let Some(w) = self.window.upgrade()
        {
            w.set_burst_count(w.get_burst_count() + 1);
        }
    }

    pub fn change_speed(&mut self, tenths: i32) {
        if !self.session.change_speed(tenths, &self.belt.speeds()) {
            return;
        }
        self.away.speed_changed();
        self.show_all();
        let step = self.session.step();
        let speed = step.speed.unwrap_or_default();
        self.say(tr!(
            "{0} at {1} km/h for this session",
            words::name(&step.name),
            words::decimal(speed)
        ));
    }

    pub fn load(&mut self, routine: Routine) {
        self.close_record();
        self.before = None;
        self.day.starting = None;
        self.task = None;
        self.planned = None;
        self.session = Session::new(routine);
        self.belt.reset();
        if self.mills.without {
            self.belt.run_without();
        }
        self.show_all();
        self.play_intro();
    }

    /// Start, pause, resume, or start again.
    pub fn toggle(&mut self) {
        let fresh = matches!(self.session.state, State::Ready | State::Finished);
        if !self.may_start() {
            return self.show_notice();
        }
        self.session.toggle();
        self.belt.press(&self.session);
        self.connect_when_needed();
        self.after_belt();
        if fresh && self.session.state != State::Ready {
            self.leave_welcome();
            self.kept = None;
            self.began = self.moment();
            self.close_plan();
            self.play(match self.session.step().kind {
                Kind::Prepare => Cue::Prepare,
                Kind::Focus => Cue::Focus,
                Kind::Rest => Cue::Rest,
            });
        }
        // A session that runs is the moment at which the app needs the permission. It can also be one from before.
        if self.session.state == State::Running
            && self.settings.notifications
            && self.permission == Permission::NotAsked
        {
            self.ask_for_notifications();
        }
        self.show_all();
        if fresh && self.session.state != State::Ready {
            self.play_intro();
        }
    }

    /// Goes to the next step and starts it. It needs what a resume needs.
    pub fn skip(&mut self) {
        if !self.may_start() {
            return self.show_notice();
        }
        let event = self.session.skip();
        if self.session.is_live() {
            self.connect_when_needed();
        }
        self.after(event.as_slice());
    }

    /// Restarts the step, or goes to the one before it.
    pub fn back(&mut self) {
        if !self.may_start() {
            return self.show_notice();
        }
        self.session.back();
        self.connect_when_needed();
        self.after(&[]);
    }

    /// Starts a rest of 5 minutes after a session.
    pub fn rest(&mut self) {
        let before = self.session.routine.clone();
        self.load(short_rest(&before));
        self.before = Some(before);
        self.toggle();
    }

    /// Pauses before the computer sleeps, and asks on wake whether to go on.
    pub fn signal(&mut self, signal: Signal) {
        match signal {
            Signal::Sleep => {
                self.held |= self.session.pause();
                self.asleep = 0.0;
                self.flush_belt();
                self.show_all();
            }
            Signal::Wake if std::mem::take(&mut self.held) => {
                self.ask_after_sleep(self.asleep);
            }
            Signal::Wake => {}
            Signal::Look => {
                self.add_tray();
                self.use_look();
                self.show_menu();
                self.show_tray();
                self.show_settings();
                self.hold_awake();
            }
            Signal::Away => self.leave_screen(),
            Signal::Press(press) => self.press(press),
            Signal::Quit => {
                self.close();
                let _ = slint::quit_event_loop();
            }
            Signal::Front => self.return_to_screen(),
        }
    }

    /// Finishes what must not stay open when the app ends. A second call does nothing.
    pub fn close(&mut self) {
        // The session waits for the next start, so nothing changes until then.
        self.take_back();
        self.keep_for_next_time();
        self.away.show_last(&view::live_belt(&self.session));
        // The belt comes first. This waits until a belt that the app moves is still.
        self.close_belt();
        self.away.let_go();
        // The earlier status comes back.
        self.slack = SlackState::default();
        // Waits until the last change is on the disk.
        self.storage = None;
    }

    pub fn ask_after_sleep(&mut self, secs: f64) {
        let s = &self.session;
        self.ask(
            Question::Slept,
            tr!("Your computer was asleep for {0}", view::length(secs)),
            tr!(
                "{0} is paused, with {1}.",
                words::name(&s.routine.name),
                view::place_of(s)
            ),
        );
        // Nobody sees a question in a closed window.
        if self.is_hidden() && platform::OPENS_ITSELF {
            self.open_window();
        }
    }

    /// Asks whether to go on with the session.
    pub fn ask(&mut self, question: Question, title: SharedString, text: SharedString) {
        self.question = Some(question);
        if let Some(w) = self.window.upgrade() {
            w.set_ask_title(title);
            w.set_ask_text(text);
            w.set_ask_answers(ModelRc::new(VecModel::from(vec![
                tr!("Resume"),
                tr!("Stop"),
            ])));
        }
    }

    /// Deletes what a person made and did, and lets go of the treadmills and the accounts.
    pub fn delete_all(&mut self) {
        if let Some(storage) = &self.storage {
            storage.delete_all();
        }
        self.records.clear();
        self.goals.clear();
        self.tasks.clear();
        self.task = None;
        self.clear_day();
        self.routines = presets();
        self.scenes = Scenes::default();
        self.pictures.clean(Vec::new());
        if let Some(Scene::Own(_)) = self.settings.scene {
            self.settings.scene = None;
        }
        self.sounds = Sounds::default();
        self.clean_sounds();
        if let Some(Sound::Own(_)) = self.settings.sound {
            self.settings.sound = None;
        }
        self.show_scene_names();
        self.show_sound_names();
        if !self.session.is_live() && !self.session.routine.preset {
            self.load(self.routines[0].clone());
        }
        // A session that runs goes on, and is saved from here.
        (self.open, self.saved, self.kept) = (None, None, None);
        self.stats = StatsView::default();
        self.editor = Editor::new(self.routines[0].clone());
        self.show_kept();
        self.show_menu();
        self.show_routines();
        self.show_stats();
        self.forget_calendars();
        self.forget_slack();
        let stays = self.remove_treadmills();
        self.settings.welcomed = false;
        self.welcome = welcome::Choice::default();
        self.close_settings();
        self.use_settings();
        self.show_welcome();
        if let Some(name) = stays {
            let name = words::name(&name);
            let text = tr!("You can't remove {0} while the treadmill is moving.", name);
            self.offer(text, tr!("Settings"), |a| a.open_settings_later());
        }
    }

    /// Takes in what the other threads told.
    pub fn hear(&mut self) {
        while let Ok(news) = self.inbox.try_recv() {
            match news {
                News::Permission(answer) => {
                    if self.permission != answer {
                        log::note(&format!("notifications: {answer:?}"));
                    }
                    self.permission = answer;
                    self.show_settings();
                }
                News::Loaded(saved) => self.loaded(*saved),
                News::Data(news) => self.hear_data(news),
                News::Mill(turn, news) => self.hear_mill(turn, news),
                News::Search(turn, news) => self.hear_search(turn, news),
                News::Slack(news) => self.hear_slack(news),
                News::Calendar(news) => self.hear_calendar(news),
                News::Picture(news) => self.hear_picture(news),
                News::Sound(news) => self.hear_sound(news),
                News::Signal(signal) => self.signal(signal),
                News::NotSaved(e) => {
                    eprintln!("A change is not saved: {e}");
                    self.say(tr!("Couldn't save the last change"));
                }
            }
        }
    }

    /// An answer to the question of the dialog. Escape is -1, and changes nothing.
    pub fn answer(&mut self, answer: i32) {
        if let Some(w) = self.window.upgrade() {
            w.set_ask_title("".into());
        }
        match (self.question.take(), answer) {
            (Some(_), 0) if matches!(self.session.state, State::Paused | State::Waiting) => {
                self.toggle();
            }
            (Some(_), 1) => self.stop(),
            _ => {}
        }
    }

    /// Ends the session early, or leaves the finish.
    pub fn stop(&mut self) {
        let s = &self.session;
        let kept = s.state != State::Finished && s.counts() && self.before.is_none();
        let note = kept.then(|| match s.focused() {
            focused if focused >= SHORTEST => {
                tr!("Stopped after {0} of focus", view::span(focused))
            }
            _ => tr!("Stopped after {0}", view::span(s.worked())),
        });
        let routine = self.before.take();
        self.load(routine.unwrap_or_else(|| self.session.routine.clone()));
        match (note, self.kept.clone()) {
            (Some(note), Some(id)) => self.offer(note, tr!("Add note"), |a| a.open_session(id)),
            (Some(note), None) => self.say(note),
            (None, _) => {}
        }
    }
}

fn schedule(app: &Shared) {
    let a = app.borrow();
    let Some(wait) = a.next_wake() else {
        a.timer.stop();
        return;
    };
    let shared = Rc::downgrade(app);
    a.timer.start(TimerMode::SingleShot, wait, move || {
        if let Some(app) = shared.upgrade() {
            app.borrow_mut().catch_up();
            settle(&app);
        }
    });
}

/// Runs one command: brings the time up to date first, and plans the next wake after it.
pub(crate) fn command(app: &Shared, f: impl FnOnce(&mut App)) {
    app.borrow_mut().catch_up();
    f(&mut app.borrow_mut());
    app.borrow_mut().after_belt();
    settle(app);
}

/// Everything that follows a change, from a command or from the time: the day, the focus actions, the calendar, the file
/// of the session, and the next wake. A new part of the app that follows the session goes here.
fn settle(app: &Shared) {
    {
        let mut a = app.borrow_mut();
        a.follow_day();
        a.follow_focus();
        a.write_calendar();
        a.keep();
    }
    schedule(app);
}

/// The app on another thread. A message goes to the thread of the windows first.
#[derive(Clone)]
pub(crate) struct Handle(pub slint::Weak<TimerWindow>, pub Sender<News>);

impl Handle {
    pub fn of(app: &App) -> Self {
        Self(app.window.clone(), app.news.clone())
    }

    pub fn new(app: &Shared) -> Self {
        Self::of(&app.borrow())
    }

    pub fn tell(&self, news: News) {
        let _ = self.1.send(news);
        let _ = self.0.upgrade_in_event_loop(|w| w.invoke_news());
    }

    /// Passes on what the system tells. The computer sleeps or the app ends when this comes back,
    /// so the app does its part first.
    fn pass_on(&self, signal: Signal) {
        let _ = self.1.send(News::Signal(signal));
        let now = matches!(signal, Signal::Sleep | Signal::Wake | Signal::Quit);
        // Only the thread of the windows gets the window here. Another signal can come in the middle
        // of a command, so it waits for its turn.
        if now && let Some(w) = self.0.upgrade() {
            return w.invoke_news();
        }
        let (done, heard) = channel();
        let sent = self.0.upgrade_in_event_loop(move |w| {
            w.invoke_news();
            let _ = done.send(());
        });
        if sent.is_ok() && signal == Signal::Sleep {
            let _ = heard.recv_timeout(BEFORE_SLEEP);
        }
    }
}

/// The timer window with its session.
pub struct Controller {
    pub window: TimerWindow,
    pub(crate) app: Shared,
    data: RefCell<Option<PathBuf>>,
    _watch: Watch,
}

impl Controller {
    pub fn new(outside: Outside) -> Result<Self, PlatformError> {
        let window = TimerWindow::new()?;
        let waves = Rc::new(VecModel::from(vec![SharedString::new(); 3]));
        window.set_waves(waves.clone().into());
        let routines = presets();
        let (news, inbox) = channel();
        let (file, settings) = match outside.settings {
            Some(folder) => {
                let (file, settings) = SettingsFile::open(folder.join("settings.toml"), {
                    let app = Handle(window.as_weak(), news.clone());
                    move |e| app.tell(News::NotSaved(e))
                });
                (Some(file), settings)
            }
            // Without a file, nobody starts for the first time.
            None => {
                let welcomed = true;
                (
                    None,
                    Settings {
                        welcomed,
                        ..Settings::default()
                    },
                )
            }
        };
        if let Some(folder) = outside.data.as_ref().filter(|_| outside.system) {
            log::keep(&folder.join("treadmill.log"));
        }
        let notifier = outside.system.then(|| {
            let window = window.as_weak();
            Notifier::start(move || {
                let _ = window.upgrade_in_event_loop(|w| w.invoke_open());
            })
        });
        let keys = outside.system.then(|| {
            let window = window.as_weak();
            Keys::start(move || {
                let _ = window.upgrade_in_event_loop(|w| w.invoke_keys_pressed());
            })
        });
        let app: Shared = Rc::new(RefCell::new(App {
            window: window.as_weak(),
            settings,
            speaks: None,
            permission: Permission::Missing,
            file,
            audio: outside.sound.then(Audio::default),
            notifier,
            tray: None,
            me: Weak::new(),
            awake: None,
            keys,
            general: General::default(),
            welcome: welcome::Choice::default(),
            session: Session::new(routines[0].clone()),
            scenes: Scenes::new(outside.scenes),
            pictures: Pictures::new(outside.pictures),
            book: Book::default(),
            sounds: Sounds::new(outside.own_sounds),
            sound_folder: outside.sounds,
            scene_waits: false,
            data: Data::None,
            storage: None,
            goals: Vec::new(),
            tasks: outside.tasks,
            task: None,
            planned: None,
            repeats: Vec::new(),
            records: outside.records,
            open: None,
            saved: None,
            kept: None,
            editor: Editor::new(routines[0].clone()),
            stats: StatsView::default(),
            undo: None,
            inbox,
            news,
            routines,
            before: None,
            last: platform::steady(),
            last_wall: SystemTime::now(),
            held: false,
            asleep: 0.0,
            away: Away::default(),
            question: None,
            fixed_now: outside.now,
            meetings: Vec::new(),
            calendars: CalendarState::default(),
            accounts: outside.accounts,
            day: DayState::default(),
            began: Moment::now(),
            speed: 1.0,
            counted: None,
            digits: Default::default(),
            rolling: None,
            ring_at: 0.0,
            belt: Belt::default(),
            mills: Mills::default(),
            slack: SlackState::default(),
            battery: (false, None),
            outside: outside.system,
            lines: LINES,
            scene: SCENE,
            waves,
            timer: Timer::default(),
            note: Timer::default(),
        }));
        app.borrow_mut().me = Rc::downgrade(&app);
        app.borrow_mut().add_tray();
        connect(&window, &app);
        crate::settings::connect(&window, &app);
        editor::connect(&window, &app);
        stats::connect(&window, &app);
        day::connect(&window, &app);
        crate::tasks::connect(&window, &app);
        welcome::connect(&window, &app);
        if !outside.meetings.is_empty() {
            app.borrow_mut().use_sample_day(outside.meetings);
            app.borrow_mut().day.plans = outside.plans;
        }
        app.borrow().check_permission();
        app.borrow_mut().use_settings();
        app.borrow_mut().use_shortcut();
        app.borrow().play_intro();
        if let Some(folder) = outside.data.as_ref().filter(|_| outside.system) {
            let mut a = app.borrow_mut();
            a.mills.marker = Some(Marker::new(folder.join("moving-belt")));
            a.recover_belt();
        }
        let handle = Handle::new(&app);
        let watch = Watch::start(move |signal| handle.pass_on(signal));
        Ok(Self {
            window,
            app,
            data: RefCell::new(outside.data),
            _watch: watch,
        })
    }

    /// Loads the routine with this name, for the checks.
    pub fn load(&self, name: &str) {
        command(&self.app, |a| {
            let found = a.routines.iter().find(|r| r.name == name);
            a.load(found.expect("the routine exists").clone());
        });
    }

    /// Changes the session in place, and shows the result, for the checks.
    pub fn set(&self, change: impl FnOnce(&mut Session)) {
        command(&self.app, |a| {
            a.began = a.moment();
            change(&mut a.session);
            a.show_all();
        });
    }

    /// Changes the settings in place, for the checks.
    pub fn set_settings(&self, change: impl FnOnce(&mut Settings)) {
        command(&self.app, |a| {
            change(&mut a.settings);
            a.use_settings();
        });
    }

    /// Shows the welcome screen again, for the checks.
    pub fn greet(&self, category: i32) {
        self.app.borrow_mut().settings.welcomed = false;
        self.window
            .global::<crate::Welcome>()
            .invoke_pick_category(category);
    }

    #[cfg(test)]
    pub(crate) fn shared(&self) -> &Shared {
        &self.app
    }

    /// For the checks: a treadmill without hardware, and a word from it.
    pub fn use_sample(&self, speed: f64, refuses_start: bool) {
        command(&self.app, |a| a.use_sample(speed, refuses_start));
    }

    pub fn use_battery(&self) {
        command(&self.app, |a| {
            a.battery.0 = true;
            a.save_battery();
        });
    }

    /// A word from a calendar, for the checks.
    pub fn hear_calendar(&self, news: CalendarNews) {
        command(&self.app, |a| a.hear_calendar(news));
    }

    /// A treadmill that answers the search, for the checks.
    pub fn find_treadmill(&self, id: &str, name: &str) {
        let (id, name) = (id.into(), name.into());
        self.hear_search(MillNews::Found(Device { id, name }));
    }

    /// What the search for treadmills says, for the checks.
    pub fn hear_search(&self, news: MillNews) {
        command(&self.app, |a| a.hear_search_for_check(news));
    }

    /// The ID of the treadmill of this session, for the checks.
    pub fn treadmill_now(&self) -> Option<String> {
        let a = self.app.borrow();
        let saved = a.treadmill().filter(|_| !a.mills.without);
        saved.map(|t| t.id.clone())
    }

    /// A press on Start while the app connects to the treadmill, for the checks.
    pub fn dial_belt(&self) {
        command(&self.app, |a| {
            if let Some(id) = a.treadmill().map(|t| t.id.clone()) {
                a.mills.link.dial(id, false);
            }
            a.belt.dial();
            if a.session.state != State::Running {
                a.toggle();
            }
        });
    }

    pub fn hear_belt(&self, report: midmari_core::belt::Report) {
        command(&self.app, |a| a.belt.hear(report, &mut a.session));
    }

    /// Acts as if the computer slept for this many seconds, for the checks.
    pub fn sleep_for(&self, secs: f64) {
        self.app.borrow_mut().last_wall -= Duration::from_secs_f64(secs);
        command(&self.app, |_| {});
    }

    /// Runs a changed copy of the routine, for the checks.
    pub fn change_routine(&self, change: impl FnOnce(&mut Routine)) {
        command(&self.app, |a| {
            let mut routine = a.session.routine.clone();
            change(&mut routine);
            a.load(routine);
        });
    }

    /// Pictures a second for the fine lines around the ring, and for a scene.
    pub fn set_rates(&self, lines: Option<f64>, scene: Option<f64>) {
        let mut a = self.app.borrow_mut();
        a.lines = lines.unwrap_or(a.lines);
        a.scene = scene.unwrap_or(a.scene);
    }

    /// Goes to a screen: 0 for the timer, 1 for My day, 2 for Routines, 3 for Stats.
    pub fn visit(&self, screen: i32) {
        command(&self.app, |a| a.visit(screen));
    }

    /// Reads the session.
    pub fn read<T>(&self, f: impl FnOnce(&Session) -> T) -> T {
        f(&self.app.borrow().session)
    }

    /// Opens the database, and loads what a person has.
    pub(crate) fn open_data(&self) {
        if let Some(folder) = self.data.borrow_mut().take() {
            let (loaded, failed) = (Handle::new(&self.app), Handle::new(&self.app));
            let mut a = self.app.borrow_mut();
            a.data = Data::Loading;
            a.storage = Some(Storage::open(
                folder.join("midmari.db"),
                move |saved| loaded.tell(News::Loaded(Box::new(saved))),
                move |e| failed.tell(News::NotSaved(e)),
            ));
        }
    }

    /// Shows the window, and runs until a person quits. With a tray icon, the app goes on without its window.
    pub fn run(&self) -> Result<(), PlatformError> {
        self.window.show()?;
        // Slint makes the window when the events start, and handles this after it.
        let light = self.app.borrow().is_light();
        let _ = slint::invoke_from_event_loop(move || {
            platform::color_title(light);
            platform::place_window();
        });
        command(&self.app, |a| a.hold_awake());
        // The database opens after the window, so a big history does not make the start slower.
        self.open_data();
        // The app says itself when it ends, so a window that is hidden does not end it.
        let result = slint::run_event_loop_until_quit();
        self.app.borrow_mut().close();
        result
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::Routines;
    use midmari_adapters::platform::Press;
    use midmari_adapters::settings::CalendarLink;

    /// The app is in use while it hears this, so nothing on the way may borrow it again.
    /// The computer sleeps as soon as the call comes back.
    #[test]
    fn the_session_pauses_before_the_computer_sleeps() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let system = Handle::new(&c.app);
        command(&c.app, App::toggle);
        assert_eq!(c.read(|s| s.state), State::Running);
        system.pass_on(Signal::Sleep);
        assert_eq!(c.read(|s| s.state), State::Paused);
        assert!(c.app.borrow().question.is_none());
        system.pass_on(Signal::Wake);
        assert!(c.app.borrow().question == Some(Question::Slept));
        assert_eq!(c.read(|s| s.state), State::Paused);
    }

    /// The timer can run between the wake and the message about it.
    #[test]
    fn the_question_after_sleep_keeps_the_time_asleep() {
        i_slint_backend_testing::init_no_event_loop();
        for runs in 0..3 {
            let c = Controller::new(Outside::default()).expect("a window");
            let system = Handle::new(&c.app);
            command(&c.app, App::toggle);
            system.pass_on(Signal::Sleep);
            c.app.borrow_mut().last_wall -= Duration::from_secs(300);
            for _ in 0..runs {
                c.app.borrow_mut().catch_up();
            }
            system.pass_on(Signal::Wake);
            let title = c.window.get_ask_title();
            assert_eq!(title, "Your computer was asleep for 5 minutes");
        }
    }

    #[test]
    fn an_export_without_a_database_says_that_it_failed() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        command(&c.app, |a| {
            a.data = Data::Failed;
            a.export();
        });
        let panel = c.window.global::<crate::SettingsPanel>();
        assert_eq!(panel.get_data_note(), "Couldn't save the file");
    }

    #[test]
    fn a_session_is_saved_as_it_is_when_the_app_leaves_the_screen() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        command(&c.app, |a| {
            a.data = Data::Ready;
            a.toggle();
        });
        let saved = || c.app.borrow().open.as_ref().expect("a record").left;
        let before = saved();
        command(&c.app, |a| {
            a.advance(5.0);
        });
        assert_eq!(saved(), before, "not each second goes to the disk");
        command(&c.app, |a| a.signal(Signal::Away));
        assert!((before - saved() - 5.0).abs() < 0.5);
        assert!(c.app.borrow().is_hidden());
        command(&c.app, |a| a.signal(Signal::Front));
        assert!(!c.app.borrow().away.is_off());
    }

    #[test]
    fn the_app_finishes_its_work_before_the_system_ends_it() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let folder = std::env::temp_dir().join(format!("midmari-quit-{}", std::process::id()));
        let file = folder.join("midmari.db");
        command(&c.app, |a| {
            a.data = Data::Ready;
            a.storage = Some(Storage::open(file.clone(), |_| {}, |_| {}));
            a.use_sample(0.0, false);
            a.toggle();
        });
        Handle::new(&c.app).pass_on(Signal::Quit);
        let a = c.app.borrow();
        assert!(
            !a.mills.link.is_real() && !a.mills.link.is_sample(),
            "nothing holds the belt any more"
        );
        assert!(a.storage.is_none());
        let (loaded, saved) = channel();
        let again = Storage::open(file, move |s| drop(loaded.send(s)), |_| {});
        let saved = saved.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        assert!(!saved.records[0].over, "the next start offers the session");
        drop(again);
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// The app ends during a walk without a treadmill, and starts again with the same file and history.
    #[test]
    fn a_walk_without_a_treadmill_stays_one_after_a_restart() {
        let first = started_while_connecting();
        command(&first.app, |a| {
            a.data = Data::Ready;
            a.settings.treadmills.add("2", "Office");
        });
        first.window.invoke_answer_notice(0);
        let (settings, record) = {
            let a = first.app.borrow();
            (a.settings.clone(), a.open.clone().expect("a record"))
        };
        assert!(settings.walk.as_ref().is_some_and(|w| w.alone));

        let c = Controller::new(Outside::default()).expect("a window");
        let records = vec![record];
        command(&c.app, |a| {
            a.settings = settings;
            a.set_belt();
            a.loaded(Ok(Saved {
                records,
                ..Saved::default()
            }));
            a.answer(0);
            a.advance(30.0);
        });
        let a = c.app.borrow();
        assert_eq!(a.session.state, State::Running);
        assert!(!a.belt.follows(&a.session), "no belt starts");
        assert!(!a.mills.link.is_connecting() && a.belt.trouble().is_none());
    }

    #[test]
    fn resume_starts_a_step_that_waited_when_the_app_ended() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        command(&c.app, |a| {
            a.toggle();
            a.session.state = State::Waiting;
            a.ask(Question::Recovered, "Training".into(), "".into());
            a.answer(0);
        });
        assert_eq!(c.read(|s| s.state), State::Running);
    }

    #[test]
    fn back_does_nothing_while_the_app_cannot_stop_the_belt() {
        use midmari_core::belt::{Reason, Report};
        let c = walking();
        command(&c.app, |a| {
            a.belt.hear(Report::Gone(Reason::Lost), &mut a.session);
        });
        assert!(c.app.borrow().belt.is_blocked());
        let before = c.read(|s| (s.state, s.index, s.left));
        c.window.invoke_back();
        assert_eq!(c.read(|s| (s.state, s.index, s.left)), before);
    }

    #[test]
    fn a_belt_that_a_crash_left_moving_stops_at_the_next_start() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let folder = std::env::temp_dir().join(format!("midmari-crash-{}", std::process::id()));
        let marker = Marker::new(folder.join("moving-belt"));
        marker.set("one");
        command(&c.app, |a| {
            a.mills.marker = Some(marker.clone());
            a.recover_belt();
            assert!(!a.belt.is_still(), "nobody knows what the belt does");
            assert!(
                a.mills.link.is_connecting(),
                "the app looks for the treadmill"
            );
            a.after_belt();
            assert_eq!(marker.read().as_deref(), Some("one"));
            // The treadmill is there again, and its belt moves.
            a.use_sample(3.0, false);
            a.advance(20.0);
            a.after_belt();
            assert!(a.belt.is_still());
            assert_eq!(marker.read(), None);
        });
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_person_can_say_that_the_belt_is_still_after_a_crash() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let folder = std::env::temp_dir().join(format!("midmari-trust-{}", std::process::id()));
        let marker = Marker::new(folder.join("moving-belt"));
        marker.set("one");
        command(&c.app, |a| {
            a.mills.marker = Some(marker.clone());
            a.recover_belt();
            a.answer_notice(0);
            a.after_belt();
            assert!(a.belt.is_still() && a.belt.trouble().is_none());
            assert_eq!(marker.read(), None);
        });
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// "Interval walk" on a belt that moves.
    pub(crate) fn walking() -> Controller {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        c.load("Interval walk");
        command(&c.app, |a| {
            a.use_sample(0.0, false);
            a.toggle();
            a.advance(20.0);
            assert!(!a.belt.is_still(), "the belt moves");
        });
        c
    }

    #[test]
    fn only_a_session_that_runs_holds_the_treadmill() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        c.load("Interval walk");
        let holds = |c: &Controller| c.app.borrow().belt.is_linked();
        command(&c.app, |a| a.use_sample(0.0, false));
        assert!(!holds(&c), "a routine that waits for Start holds nothing");
        command(&c.app, |a| {
            a.toggle();
            a.advance(20.0);
            assert!(!a.belt.is_still());
        });
        assert!(holds(&c));
        command(&c.app, |a| {
            a.toggle();
            a.advance(20.0);
            assert!(a.belt.is_still());
        });
        assert!(holds(&c), "a short pause goes on at once");
        let wait = c.app.borrow().next_parting().expect("a moment");
        assert!(!wait.is_zero() && wait <= Duration::from_secs(30));
        assert!(c.app.borrow().next_wake().is_some_and(|w| w <= wait));
        command(&c.app, |a| drop(a.advance(30.0)));
        assert!(!holds(&c), "a longer one lets it go");
        assert_eq!(c.read(|s| s.state), State::Paused, "the session stays");
        command(&c.app, |a| {
            a.toggle();
            a.advance(20.0);
            assert!(!a.belt.is_still(), "Resume connects and walks");
            a.stop();
        });
        assert!(holds(&c), "only a connection can stop the belt");
        command(&c.app, |a| drop(a.advance(20.0)));
        assert!(!holds(&c) && c.app.borrow().belt.is_still());
        // The next start connects again.
        command(&c.app, |a| {
            a.toggle();
            a.advance(20.0);
            assert!(!a.belt.is_still());
        });
        assert!(holds(&c));
    }

    #[test]
    fn a_pause_on_the_lock_screen_lets_the_treadmill_go() {
        let c = walking();
        let holds = || c.app.borrow().belt.is_linked();
        command(&c.app, |a| {
            a.signal(Signal::Away);
            a.signal(Signal::Press(Press::Pause));
        });
        assert!(holds(), "only a connection can stop the belt");
        command(&c.app, |a| drop(a.advance(20.0)));
        assert!(!holds());
        assert_eq!(c.read(|s| s.state), State::Paused, "the session stays");
        command(&c.app, |a| {
            a.signal(Signal::Press(Press::Go));
            a.advance(20.0);
            assert!(!a.belt.is_still(), "Resume connects and walks");
        });
        assert!(holds());
    }

    #[test]
    fn a_phone_that_leaves_a_pause_lets_the_treadmill_go() {
        let c = walking();
        let holds = || c.app.borrow().belt.is_linked();
        command(&c.app, |a| {
            a.toggle();
            a.advance(20.0);
        });
        assert!(holds());
        command(&c.app, |a| a.signal(Signal::Away));
        assert!(!holds());
    }

    #[test]
    fn a_press_on_pause_connects_nothing() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        c.load("Interval walk");
        command(&c.app, |a| {
            a.use_sample(0.0, false);
        });
        command(&c.app, |a| {
            a.session.toggle();
            a.toggle();
        });
        assert_eq!(c.read(|s| s.state), State::Paused);
        assert!(!c.app.borrow().belt.is_linked());
        command(&c.app, App::toggle);
        assert!(c.app.borrow().belt.is_linked(), "Resume connects");
    }

    #[test]
    fn a_test_of_a_treadmill_learns_its_speeds_and_lets_it_go() {
        use midmari_core::belt::Report;
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        command(&c.app, |a| {
            a.settings.treadmills.add("1", "FS");
            a.set_belt();
            a.mills.link.dial("1".into(), true);
        });
        assert!(
            c.app.borrow().mills.link.is_connecting(),
            "a test may connect"
        );
        command(&c.app, |a| {
            let turn = a.mills.link.turn();
            a.hear_mill(turn, MillNews::Report(Report::Connected(1.0..=8.0)));
        });
        let a = c.app.borrow();
        assert!(!a.belt.is_linked() && a.mills.link.id().is_none());
        let saved = a.settings.treadmills.get("1").expect("a treadmill");
        assert_eq!(saved.range, Some((1.0, 8.0)));
    }

    #[test]
    fn a_session_that_stops_while_the_app_connects_gives_up_the_treadmill() {
        let c = started_while_connecting();
        command(&c.app, App::stop);
        let a = c.app.borrow();
        assert!(!a.mills.link.is_connecting() && a.mills.link.id().is_none());
    }

    #[test]
    fn a_walk_pauses_when_the_phone_did_not_let_the_app_run() {
        let c = walking();
        command(&c.app, |a| a.signal(Signal::Away));
        c.app.borrow_mut().last -= 30.0;
        command(&c.app, |a| {
            assert_eq!(a.session.state, State::Paused);
            a.advance(20.0);
            assert!(a.belt.is_still());
            a.signal(Signal::Press(Press::Go));
            a.advance(20.0);
            assert!(
                !a.belt.is_still(),
                "a person can go on from the lock screen"
            );
        });
        c.app.borrow_mut().last -= 30.0;
        command(&c.app, |a| {
            a.advance(20.0);
            assert!(a.belt.is_still());
            a.signal(Signal::Front);
            a.advance(60.0);
            assert_eq!(a.session.state, State::Paused, "only a person goes on");
            assert!(a.belt.is_still() && !a.belt.is_away());
        });
    }

    #[test]
    fn a_skip_starts_the_next_step_of_a_paused_session() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        command(&c.app, App::toggle);
        command(&c.app, App::toggle);
        assert_eq!(c.read(|s| s.state), State::Paused);
        c.window.invoke_skip();
        assert_eq!(c.read(|s| (s.index, s.state)), (1, State::Running));
        assert_eq!(c.window.get_action(), "Pause");
    }

    #[test]
    fn a_pause_keeps_the_place_of_the_bar_inside_the_step() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let live = |c: &Controller| {
            view::live(&c.app.borrow().session, &Belt::default()).expect("a session")
        };
        command(&c.app, App::toggle);
        command(&c.app, |a| drop(a.advance(30.0)));
        let now = live(&c);
        assert_eq!((now.done, now.until), (0.0, 120.0), "the system moves it");
        command(&c.app, App::toggle);
        let now = live(&c);
        assert!((29.9..31.0).contains(&now.done), "{}", now.done);
    }

    #[test]
    fn a_step_that_waits_has_no_countdown() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        c.set(|s| s.steps[1].waits = true);
        command(&c.app, App::toggle);
        let all = c.app.borrow().alerts();
        assert_eq!(all.len(), 1);
        let waits = all[0].live.as_ref().expect("a way to start it");
        assert_eq!((waits.left, waits.button.as_str()), (None, "Start"));
    }

    #[test]
    fn the_line_of_a_card_has_the_steps_of_the_ring() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        for name in ["Lunges", "Training", "Stretching", "Pomodoro"] {
            c.load(name);
            command(&c.app, App::toggle);
            let app = c.app.borrow();
            let now = view::live(&app.session, &Belt::default()).expect("a step runs");
            assert_eq!(now.bar.len(), view::ring(&app.session).arcs.len(), "{name}");
        }
    }

    #[test]
    fn a_new_routine_ends_the_session_that_runs() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        // The history is open, and empty.
        c.app.borrow_mut().data = Data::Ready;
        command(&c.app, App::toggle);
        c.set(|s| {
            let secs = s.steps[0].secs;
            (s.steps[0].ran, s.index) = (secs, 1);
        });
        let routines = c.window.global::<Routines>();
        routines.invoke_run("preset-pomodoro".into());
        assert_eq!(c.window.get_routine(), "Pomodoro");
        assert_eq!(c.read(|s| (s.index, s.state)), (0, State::Running));
        assert_eq!(c.app.borrow().records.len(), 1, "the first one is kept");
        assert_eq!(c.window.get_note(), "Training stopped after 2 min of focus");

        // The menu only puts a routine on the timer.
        c.window.invoke_pick_routine(0);
        assert_eq!(c.read(|s| s.state), State::Ready);
    }

    #[test]
    fn escape_goes_back_one_level_at_a_time() {
        use crate::{MyDay, Stats};
        use slint::platform::{Key, WindowEvent};
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let escape = || {
            let text: SharedString = Key::Escape.into();
            let window = c.window.window();
            window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
            window.dispatch_event(WindowEvent::KeyReleased { text });
        };
        c.window.show().unwrap();
        c.window
            .window()
            .dispatch_event(WindowEvent::WindowActiveChanged(true));
        c.window.invoke_visit(2);
        let routines = c.window.global::<Routines>();
        routines.invoke_open("preset-training".into());
        assert!(routines.get_editing());
        escape();
        assert!(!routines.get_editing());
        assert_eq!(c.window.get_screen(), 2);
        c.window.invoke_visit(1);
        c.window.global::<MyDay>().invoke_create(1);
        escape();
        assert_eq!(c.window.global::<MyDay>().get_detail(), 0);
        c.window.invoke_visit(3);
        c.window.global::<Stats>().invoke_new_goal();
        escape();
        assert_eq!(c.window.global::<Stats>().get_detail(), 0);
        escape();
        assert_eq!(c.window.get_screen(), 0);
    }

    #[test]
    fn a_screen_opens_at_its_start_after_another_one() {
        use crate::{MyDay, Stats};
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        c.app.borrow_mut().data = Data::Ready;
        let (day, routines, stats) = (
            c.window.global::<MyDay>(),
            c.window.global::<Routines>(),
            c.window.global::<Stats>(),
        );
        c.window.invoke_visit(2);
        routines.invoke_open("preset-training".into());
        c.window.invoke_visit(1);
        day.invoke_create(1);
        assert_eq!(day.get_detail(), 2);
        c.window.invoke_visit(3);
        stats.invoke_new_goal();
        assert_eq!(stats.get_detail(), 1);

        c.window.invoke_visit(2);
        assert!(!routines.get_editing());
        c.window.invoke_visit(1);
        assert_eq!(day.get_detail(), 0);
        c.window.invoke_visit(3);
        assert_eq!(stats.get_detail(), 0);
        assert!(c.app.borrow().goals.is_empty(), "a new goal waits for Add");

        stats.invoke_new_goal();
        stats.invoke_put_goal();
        let goal = c.app.borrow().goals[0].clone();
        stats.invoke_open_goal(goal.id.as_str().into());
        stats.invoke_step_goal(1);
        c.window.invoke_visit(0);
        assert_ne!(
            c.app.borrow().goals[0],
            goal,
            "a changed goal stays changed"
        );
    }

    /// A press on Start of a walk, while the app still connects to the treadmill.
    fn started_while_connecting() -> Controller {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        c.load("Interval walk");
        command(&c.app, |a| {
            a.settings.treadmills.add("1", "FS");
            a.set_belt();
            a.belt.dial();
            a.mills.link.dial("1".into(), false);
            a.toggle();
        });
        assert_eq!(c.read(|s| s.state), State::Running);
        let title = c.window.get_notice().title;
        assert_eq!(title, "Connecting to FS");
        c
    }

    #[test]
    fn one_press_starts_the_belt_when_the_treadmill_answers() {
        use midmari_core::belt::Report;
        let c = started_while_connecting();
        let hear = |report| {
            command(&c.app, |a| {
                let turn = a.mills.link.turn();
                a.hear_mill(turn, MillNews::Report(report));
            });
        };
        hear(Report::Connected(1.0..=8.0));
        assert_eq!(c.window.get_notice().title, "Treadmill starting");
        let (speed, meters) = (1.0, None);
        hear(Report::Moves { speed, meters });
        assert_eq!(c.window.get_notice().title, "");
        let a = c.app.borrow();
        assert_eq!(a.session.state, State::Running);
        assert!(!a.belt.is_still() && !a.belt.holds(&a.session));
    }

    #[test]
    fn the_app_connects_when_bluetooth_is_on_and_never_starts_the_belt_by_itself() {
        use midmari_core::belt::{Reason, Report};
        let c = started_while_connecting();
        let hear = |news| {
            command(&c.app, |a| {
                let turn = a.mills.link.turn();
                a.hear_mill(turn, news);
            });
        };
        c.window.invoke_open_settings();
        hear(MillNews::Blocked(Reason::Off));
        assert_eq!(c.window.get_notice().title, "Bluetooth is off");
        use slint::Model;
        let card = c
            .window
            .global::<crate::MillBook>()
            .get_cards()
            .iter()
            .next();
        assert_eq!(card.expect("a treadmill").note, "Default. Bluetooth is off");
        assert_ne!(c.read(|s| s.state), State::Running);
        hear(MillNews::Unblocked);
        assert_eq!(c.window.get_notice().title, "Connecting to FS");
        hear(MillNews::Report(Report::Connected(1.0..=8.0)));
        assert_eq!(c.window.get_notice().title, "");
        // The person can be anywhere by now, so the belt waits for a new press.
        let a = c.app.borrow();
        assert!(a.belt.is_still() && a.session.state != State::Running);
    }

    #[test]
    fn a_moving_belt_that_the_app_lost_says_that_bluetooth_is_off() {
        use midmari_core::belt::{Reason, Report};
        let c = started_while_connecting();
        let hear = |news| {
            command(&c.app, |a| {
                let turn = a.mills.link.turn();
                a.hear_mill(turn, news);
            });
        };
        let (speed, meters) = (1.0, None);
        hear(MillNews::Report(Report::Connected(1.0..=8.0)));
        hear(MillNews::Report(Report::Moves { speed, meters }));
        hear(MillNews::Report(Report::Gone(Reason::Lost)));
        let title = || c.window.get_notice().title;
        assert_eq!(
            title(),
            "Treadmill disconnected. Press Stop on the treadmill"
        );
        hear(MillNews::Blocked(Reason::Off));
        assert_eq!(title(), "Bluetooth is off. Press Stop on the treadmill");
        hear(MillNews::Unblocked);
        assert_eq!(
            title(),
            "Treadmill disconnected. Press Stop on the treadmill"
        );
        assert!(!c.app.borrow().may_start());
    }

    #[test]
    fn each_treadmill_keeps_its_speeds_and_the_app_forgets_one_at_a_time() {
        use midmari_core::belt::Report;
        let c = started_while_connecting();
        command(&c.app, |a| {
            a.settings.treadmills.add("2", "Office");
            let turn = a.mills.link.turn();
            a.hear_mill(turn, MillNews::Report(Report::Connected(1.0..=5.0)));
        });
        let saved = |id: &str| {
            let a = c.app.borrow();
            a.settings.treadmills.get(id).map(|t| (t.range, t.highest))
        };
        assert_eq!(saved("1"), Some((Some((1.0, 5.0)), 5.0)));
        assert_eq!(saved("2"), Some((None, 6.0)));
        assert_eq!(*c.app.borrow().belt.speeds().end(), 5.0);
        // The belt counts down for the first one.
        command(&c.app, |a| a.remove_treadmill("1"));
        assert!(saved("1").is_some(), "a belt that starts is not forgotten");
        command(&c.app, |a| a.remove_treadmill("2"));
        assert!(saved("2").is_none());
        assert_eq!(c.read(|s| s.state), State::Running);
    }

    #[test]
    fn a_belt_that_moves_keeps_its_treadmill_and_a_walk_without_one_stops_it() {
        use midmari_core::belt::Report;
        let c = started_while_connecting();
        let hear = |report| {
            command(&c.app, |a| {
                let turn = a.mills.link.turn();
                a.hear_mill(turn, MillNews::Report(report));
            });
        };
        command(&c.app, |a| {
            a.settings.welcomed = true;
            a.settings.treadmills.add("2", "Office");
        });
        hear(Report::Connected(1.0..=8.0));
        let (speed, meters) = (1.0, None);
        hear(Report::Moves { speed, meters });

        let book = c.window.global::<crate::MillBook>();
        let routines = c.window.global::<crate::Routines>();
        routines.invoke_run("preset-interval-walk".into());
        assert!(book.get_picks() && book.get_can_use());
        assert_eq!(c.read(|s| s.state), State::Running, "the walk goes on");
        book.invoke_mark(1);
        assert!(!book.get_can_use());
        book.invoke_use();
        assert!(book.get_picks(), "no other treadmill while the belt moves");

        book.invoke_without();
        assert!(!book.get_picks());
        let a = c.app.borrow();
        assert!(!a.belt.follows(&a.session));
        assert_eq!(a.session.state, State::Running);
        assert_eq!(a.treadmill().map(|t| t.id.as_str()), Some("1"));
        assert!(a.belt.why(&a.session).contains("the belt stops"));
    }

    /// A person removes the treadmill of a session that runs without it, while another one is in the list.
    fn removes_it_during_a_walk_without(walk_without: impl FnOnce(&Controller)) {
        let c = started_while_connecting();
        command(&c.app, |a| {
            a.settings.treadmills.add("2", "Office");
        });
        walk_without(&c);
        command(&c.app, |a| a.remove_treadmill("1"));
        let turn = c.app.borrow().mills.link.turn();
        command(&c.app, |a| {
            a.advance(30.0);
        });
        let a = c.app.borrow();
        assert_eq!(a.session.state, State::Running);
        assert!(!a.belt.follows(&a.session));
        assert!(!a.mills.link.is_connecting() && a.mills.link.turn() == turn);
    }

    #[test]
    fn a_walk_that_a_person_chose_without_a_treadmill_never_gets_another_one() {
        removes_it_during_a_walk_without(|c| {
            let routines = c.window.global::<crate::Routines>();
            routines.invoke_run("preset-interval-walk".into());
            c.window.global::<crate::MillBook>().invoke_without();
        });
    }

    #[test]
    fn a_walk_that_goes_on_without_the_treadmill_never_gets_another_one() {
        removes_it_during_a_walk_without(|c| c.window.invoke_answer_notice(0));
    }

    #[test]
    fn a_walk_without_the_treadmill_goes_on_while_the_app_still_looks_for_it() {
        let c = started_while_connecting();
        c.window.invoke_answer_notice(0);
        assert_eq!(c.read(|s| s.state), State::Running);
        assert_eq!(c.window.get_notice().title, "");
    }

    fn training(c: &Controller) -> (Routine, usize) {
        let app = c.app.borrow();
        let same = app.routines.iter().filter(|r| r.id == "preset-training");
        (
            app.saved_routine("preset-training").unwrap().clone(),
            same.count(),
        )
    }

    #[test]
    fn a_routine_of_the_app_takes_changes_and_comes_back() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let g = c.window.global::<Routines>();
        g.invoke_open("preset-training".into());
        assert!(g.get_comes_with_app() && !g.get_differs() && !g.get_changed_by_you());
        g.invoke_set_name("Training".into());
        assert!(!g.get_differs(), "the same name is no change");
        g.invoke_step_rounds(1);
        assert!(g.get_differs() && g.get_changed_by_you());
        g.invoke_save();
        let (changed, count) = training(&c);
        assert_eq!((changed.rounds, changed.preset, count), (5, false, 1));
        assert_eq!(c.read(|s| s.routine.rounds), 5, "the timer shows it too");
        g.invoke_restore();
        assert_eq!(training(&c), (presets().remove(0), 1));
        assert_eq!(c.read(|s| s.routine.rounds), 4);
        c.window.invoke_undo();
        assert_eq!(training(&c), (changed, 1));
    }

    #[test]
    fn leaving_the_editor_saves_a_routine_of_the_app_and_undo_restores_it() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let g = c.window.global::<Routines>();
        g.invoke_open("preset-training".into());
        g.invoke_step_rounds(1);
        g.invoke_open("preset-pomodoro".into());
        assert_eq!(training(&c).0.rounds, 5);
        c.window.invoke_undo();
        assert_eq!(training(&c), (presets().remove(0), 1));
    }

    #[test]
    fn a_changed_routine_of_the_app_keeps_its_place_after_a_restart() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let mut changed = presets().remove(0);
        (changed.rounds, changed.preset) = (6, false);
        let routines = vec![changed.clone()];
        let saved = Saved {
            routines,
            ..Saved::default()
        };
        command(&c.app, |a| a.loaded(Ok(saved)));
        assert_eq!(training(&c), (changed.clone(), 1));
        assert_eq!(c.app.borrow().routines[0].id, "preset-training");
        assert_eq!(c.read(|s| s.routine.rounds), 6);
        command(&c.app, App::leave_draft);
        assert_eq!(training(&c).0, changed, "an old draft does not cover it");
        command(&c.app, App::delete_all);
        assert_eq!(training(&c), (presets().remove(0), 1));
    }

    /// Someone with two treadmills, both kinds of calendars, and Slack.
    fn add_accounts(a: &mut App) {
        let calendar = |id: &str| CalendarLink {
            id: id.into(),
            name: "Team".into(),
        };
        let s = &mut a.settings;
        s.treadmills.add("1", "Home");
        s.treadmills.add("2", "Office");
        s.slack = Some("Team".into());
        s.slack_status = "Heads down".into();
        s.calendar = Some(true);
        s.hidden_calendars = vec!["birthdays".into()];
        s.own_calendar = Some(calendar("own"));
        s.calendar_mark = "this copy".into();
        s.calendar_links = vec![calendar("a"), calendar("b")];
        s.work_starts = 480;
        a.use_settings();
    }

    #[test]
    fn deleting_everything_lets_go_of_the_treadmills_and_the_accounts() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside {
            accounts: true,
            ..Outside::default()
        })
        .expect("a window");
        let kept = || c.window.global::<crate::SettingsPanel>().get_kept();
        assert_eq!(kept(), "", "nothing to delete");
        command(&c.app, add_accounts);
        c.window.invoke_open_settings();
        assert_eq!(kept(), "2 treadmills, 3 calendars, Slack");
        command(&c.app, App::delete_all);
        c.window.invoke_open_settings();
        assert_eq!(kept(), "");
        let a = c.app.borrow();
        let left = Settings {
            work_starts: 480,
            welcomed: false,
            calendar_mark: "this copy".into(),
            ..Settings::default()
        };
        assert_eq!(a.settings, left, "the other settings stay");
    }

    #[test]
    fn without_accounts_no_calendar_and_no_slack_is_used() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        assert!(c.app.borrow().calendar_trouble().is_none(), "nothing asks");
        assert!(c.app.borrow().calendar_state().is_none());
        command(&c.app, add_accounts);
        assert!(c.app.borrow().calendar_trouble().is_none());
        assert!(c.app.borrow().calendar_state().is_none());
        assert!(c.app.borrow().next_look().is_none());
        c.window.invoke_open_settings();
        let settings = c.window.global::<crate::SettingsPanel>();
        assert!(!settings.get_accounts());
        assert_eq!(settings.get_kept(), "2 treadmills");
        assert!(!c.window.global::<crate::Routines>().get_can_slack());
    }

    #[test]
    fn deleting_everything_keeps_the_treadmill_of_a_belt_that_moves() {
        let c = walking();
        command(&c.app, add_accounts);
        command(&c.app, App::delete_all);
        let a = c.app.borrow();
        let mills = a.settings.treadmills.list().iter();
        let names: Vec<_> = mills.map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Home"]);
        assert!(a.belt.is_linked(), "the app can still stop the belt");
        assert_eq!(a.session.state, State::Running);
        let said = c.window.get_toast();
        assert_eq!(said, "You can't remove Home while the treadmill is moving.");
    }

    #[test]
    fn the_app_comes_to_the_front_and_asks_what_the_system_allows() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        c.app.borrow_mut().notifier = Some(Notifier::start(|| {}));
        command(&c.app, |a| a.signal(Signal::Front));
        command(&c.app, |a| a.ask_for_notifications());
    }

    #[test]
    fn the_theme_follows_the_system_until_a_person_switches_it() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let kept = || c.app.borrow().settings.theme;
        let light = || c.window.global::<Theme>().get_light();
        let of_system = !platform::is_dark();
        assert_eq!((kept(), light()), (Appearance::System, of_system));

        // Another choice on the timer screen leaves the theme alone.
        c.window.global::<Theme>().set_light(!of_system);
        c.window.invoke_choice_changed();
        assert_eq!(kept(), Appearance::System);
        c.set_settings(|_| {});
        assert_eq!(light(), of_system);

        c.window.invoke_switch_theme();
        let other = if of_system {
            Appearance::Dark
        } else {
            Appearance::Light
        };
        assert_eq!((kept(), light()), (other, !of_system));
        c.window.invoke_switch_theme();
        assert_ne!(kept(), Appearance::System);
        assert_eq!(light(), of_system);
    }
}
