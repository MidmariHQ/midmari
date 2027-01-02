//! The app with options that place a window, use it, and take its picture. The measuring script and
//! the checks by eye use it. It is not part of the app that ships.

use midmari::{
    Controller, MENU_STYLE, MillBook, MyDay, Outside, Routines, SceneBook, SettingsPanel, Stats,
    Theme,
};
use midmari_adapters::calendar::{Entry, Listed, News, Problem};
use midmari_adapters::settings::{Appearance, CalendarLink};
use midmari_adapters::storage::{Storage, new_id};
use midmari_adapters::treadmill::News as MillNews;
use midmari_core::belt::{Reason, Report};
use midmari_core::history::{ForTask, Goal, Measure, Period, Record};
use midmari_core::language::Language;
use midmari_core::planner::{Meeting, Planned};
use midmari_core::routine::{Category, OwnId, Scene, presets};
use midmari_core::scene;
use midmari_core::session::{Session, State};
use midmari_core::sound::OwnSound;
use midmari_core::task::Task;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model, SharedString, Timer};
use std::rc::Rc;
use std::time::Duration;

fn arg(name: &str) -> Option<String> {
    std::env::args().skip_while(|a| a != name).nth(1)
}

fn numbers(name: &str) -> Option<Vec<f64>> {
    arg(name).map(|v| v.split(',').filter_map(|n| n.parse().ok()).collect())
}

fn place<W: ComponentHandle>(window: &W) {
    if let Some(v) = numbers("--size") {
        window
            .window()
            .set_size(LogicalSize::new(v[0] as f32, v[1] as f32));
    }
    if let Some(v) = numbers("--place") {
        window
            .window()
            .set_position(LogicalPosition::new(v[0] as f32, v[1] as f32));
    }
}

/// Uses the window as a person does, then reports.
/// `--tap x,y` clicks, and `--tap x,y,x,y` drags. `--hold ms` keeps the button down for that time.
/// `--then-tap` does it again, a second later.
/// `--press tab,command+a,space` sends one key every 80 ms.
/// `--wait n` makes step n of every round wait. `--prepare seconds` adds a step before the first round.
/// `--slept seconds` acts as if the computer slept.
/// `--then-scene` changes the scene after 600 ms.
/// `--picture` with `--after` saves the window, prints `state`, and ends the program.
fn drive<W: ComponentHandle + 'static>(window: &W, state: impl Fn(&W) -> String + 'static) {
    for (option, after) in [("--tap", 600), ("--then-tap", 1600)] {
        let Some(v) = numbers(option) else { continue };
        let weak = window.as_weak();
        Timer::single_shot(Duration::from_millis(after), move || {
            let Some(w) = weak.upgrade() else { return };
            let position = LogicalPosition::new(v[0] as f32, v[1] as f32);
            let button = PointerEventButton::Left;
            w.window()
                .dispatch_event(WindowEvent::PointerPressed { position, button });
            let position = if let [_, _, x, y] = v[..] {
                let position = LogicalPosition::new(x as f32, y as f32);
                w.window()
                    .dispatch_event(WindowEvent::PointerMoved { position });
                position
            } else {
                position
            };
            let hold = Duration::from_millis(number("--hold").unwrap_or(0.0) as u64);
            Timer::single_shot(hold, move || {
                w.window()
                    .dispatch_event(WindowEvent::PointerReleased { position, button });
            });
        });
    }
    if let Some(keys) = arg("--press") {
        for (k, key) in keys.split(',').enumerate() {
            let weak = window.as_weak();
            let (held, key): (Option<SharedString>, _) = match key.split_once('+') {
                Some(("command", key)) => (Some(Key::Control.into()), key),
                Some(("shift", key)) => (Some(Key::Shift.into()), key),
                _ => (None, key),
            };
            let text: SharedString = match key {
                "tab" => Key::Tab.into(),
                "left" => Key::LeftArrow.into(),
                "right" => Key::RightArrow.into(),
                "up" => Key::UpArrow.into(),
                "down" => Key::DownArrow.into(),
                "backspace" => Key::Backspace.into(),
                "home" => Key::Home.into(),
                "end" => Key::End.into(),
                "enter" => Key::Return.into(),
                "escape" => Key::Escape.into(),
                "backtab" => Key::Backtab.into(),
                "space" => " ".into(),
                "comma" => ",".into(),
                other => other.into(),
            };
            Timer::single_shot(Duration::from_millis(600 + 80 * k as u64), move || {
                let Some(w) = weak.upgrade() else { return };
                let keys = [held.clone(), Some(text)];
                for text in keys.iter().flatten().cloned() {
                    w.window().dispatch_event(WindowEvent::KeyPressed { text });
                }
                for text in keys.into_iter().rev().flatten() {
                    w.window().dispatch_event(WindowEvent::KeyReleased { text });
                }
            });
        }
    }
    if let (Some(path), Some(after)) = (arg("--picture"), numbers("--after")) {
        let weak = window.as_weak();
        Timer::single_shot(Duration::from_millis(after[0] as u64), move || {
            let Some(w) = weak.upgrade() else { return };
            if let Ok(shot) = w.window().take_snapshot() {
                let mut out = format!("P6 {} {} 255\n", shot.width(), shot.height()).into_bytes();
                out.extend(shot.as_slice().iter().flat_map(|p| [p.r, p.g, p.b]));
                if let Err(e) = std::fs::write(&path, out) {
                    eprintln!("{path}: {e}");
                }
            }
            println!("{}", state(&w));
            let _ = slint::quit_event_loop();
        });
    }
}

fn number(name: &str) -> Option<f64> {
    numbers(name)?.first().copied()
}

/// The scene of an option. `routine` leaves each step its own.
fn scene(option: &str) -> Option<Scene> {
    Some(match arg(option).as_deref() {
        Some("routine") => return None,
        Some("rain") => Scene::RainyRoom,
        Some("snow") => Scene::SnowyBlossoms,
        Some("autumn") => Scene::AutumnForest,
        Some("lanterns") => Scene::LanternNight,
        Some("desert") => Scene::DesertStars,
        Some("train") => Scene::NightTrain,
        Some("sea") => Scene::UnderTheSea,
        Some("beach") => Scene::QuietBeach,
        Some("north") => Scene::NorthernLights,
        Some("hills") => Scene::EveningHills,
        Some("ramadan") => Scene::RamadanNight,
        Some("own") => Scene::Own(OwnId(7)),
        _ => Scene::Plain,
    })
}

fn tasks() -> Vec<Task> {
    let presets = presets();
    let task = |id: &str, name: &str, category, routine: &str, minutes| Task {
        id: id.into(),
        name: name.into(),
        category,
        routine: presets
            .iter()
            .find(|r| r.name == routine)
            .map(|r| r.id.clone()),
        minutes,
        due: match id {
            "report" => Some(20_817),
            "book" => Some(20_814),
            _ => None,
        },
        done: id == "back",
    };
    vec![
        task(
            "report",
            "Quarterly report",
            Category::Work,
            "Pomodoro",
            120,
        ),
        task(
            "book",
            "Rust book, chapter 8",
            Category::Study,
            "Study and recall",
            60,
        ),
        task(
            "notes",
            "Answer the design notes",
            Category::Work,
            "Pomodoro",
            45,
        ),
        task("dentist", "Book the dentist", Category::Work, "", 0),
        task(
            "back",
            "Stretch my back",
            Category::Training,
            "Stretching",
            10,
        ),
    ]
}

/// A session of last week for a task.
fn worked(task: &str, minutes: f64) -> Record {
    let mut session = Session::new(presets().remove(0));
    session.steps.truncate(1);
    session.steps[0].ran = minutes * 60.0;
    let mut record = Record {
        id: new_id(),
        routine: String::new(),
        name: "Writing".into(),
        category: Category::Work,
        task: Some(ForTask {
            id: task.into(),
            name: task.into(),
        }),
        started: 0,
        day: 20_809,
        minute: 600,
        steps: Vec::new(),
        index: 0,
        left: 0.0,
        over: true,
        note: String::new(),
        by_hand: false,
    };
    record.follow(&session);
    record.over = true;
    record
}

/// `--own-picture garden.jpg` is a scene with that file of the folder `--pictures`.
fn own_scene(file: String) -> scene::Look {
    let mut look = scene::Look::new(OwnId(7));
    look.take_picture(file, "Our garden");
    look.movement = movement();
    look
}

/// `--moves 4` is the movement with that number in the list. `--change 5` gives it to that scene of the app.
fn movement() -> Option<scene::Movement> {
    number("--moves").map(|n| scene::MOVEMENTS[n as usize])
}

fn changed_scene(number: f64) -> scene::Look {
    let mut look = scene::Look::original(scene::BUILT_IN[number as usize]);
    look.movement = movement();
    look
}

/// `--own-sound gong.mp3` is a sound with that file of the folder `--sounds`.
fn own_sound(file: String) -> OwnSound {
    OwnSound::new(OwnId(8), "Temple gong", file)
}

/// A day that is the same in every picture.
fn sample() -> Outside {
    let presets = presets();
    let plan = |name: &str, at: f64, rounds| Planned {
        id: name.into(),
        routine: presets
            .iter()
            .find(|r| r.name == name)
            .expect("a preset")
            .id
            .clone(),
        day: 20_816,
        at,
        rounds,
        keeps: false,
        task: None,
        repeat: None,
    };
    let meeting = |from: f64, to: f64, name: &str| Meeting {
        id: format!("/{name}"),
        by_hand: false,
        from,
        to,
        name: name.into(),
    };
    // `--meeting-in seconds` uses the real clock, and has one meeting.
    if let Some(secs) = number("--meeting-in") {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let now = now.map_or(0.0, |d| d.as_secs_f64());
        let utc = (now / 86_400.0) as i32;
        let today = (utc - 1..=utc + 1).rfind(|day| midmari::midnight(*day) as f64 <= now);
        let from = (now + secs - midmari::midnight(today.unwrap_or(utc)) as f64) / 60.0;
        return Outside {
            meetings: vec![meeting(from, from + 30.0, "Client call")],
            ..Outside::default()
        };
    }
    Outside {
        // `--accounts 1` for calendars and Slack.
        accounts: arg("--accounts").is_some(),
        now: Some(number("--now").unwrap_or(605.0)),
        meetings: vec![
            meeting(570.0, 600.0, "Team standup"),
            meeting(660.0, 705.0, "Design review"),
            meeting(840.0, 870.0, "Client call"),
            meeting(960.0, 990.0, "Planning"),
        ],
        plans: match arg("--plans").as_deref() {
            Some("none") => Vec::new(),
            Some("fit") => vec![plan("Pomodoro", 885.0, 2), plan("Training", 1080.0, 4)],
            _ => vec![plan("Pomodoro", 885.0, 4), plan("Training", 1080.0, 4)],
        },
        tasks: if arg("--tasks").as_deref() == Some("none") {
            Vec::new()
        } else {
            tasks()
        },
        records: vec![worked("report", 50.0), worked("book", 25.0)],
        settings: arg("--settings").map(Into::into),
        data: arg("--data").map(Into::into),
        pictures: arg("--pictures").map(Into::into),
        scenes: arg("--own-picture")
            .map(own_scene)
            .into_iter()
            .chain(number("--change").map(changed_scene))
            .collect(),
        own_sounds: arg("--own-sound").map(own_sound).into_iter().collect(),
        sounds: arg("--sounds").map(Into::into),
        sound: arg("--sound").is_some(),
        system: arg("--system").is_some(),
    }
}

/// Two months of sessions, three goals, and a routine, for the pictures. `--sample` with `--data`.
fn fill(path: std::path::PathBuf) {
    let storage = Storage::open(path, |_| {}, |e| eprintln!("{e}"));
    let presets = presets();
    for day in 0..60 {
        for n in 0..(day * 7 + 3) % 5 {
            let routine = &presets[((day * 3 + n * 5) % presets.len() as i32) as usize];
            let mut session = Session::new(routine.clone());
            session.index = session.steps.len() - 1;
            session.left = 0.0;
            if (day + n) % 9 == 4 {
                session.index = 1;
                session.left = 30.0;
            }
            let index = session.index;
            for step in &mut session.steps[..index] {
                step.ran = step.secs;
                step.meters = step.speed.map_or(0.0, |v| v / 3.6 * step.secs);
            }
            let mut record = Record {
                id: new_id(),
                routine: routine.id.clone(),
                name: routine.name.clone(),
                category: routine.category,
                task: (n == 0).then(|| ForTask {
                    id: "book".into(),
                    name: "Rust book, chapter 8".into(),
                }),
                started: 0,
                day: 20_816 - day,
                minute: (420 + n * 130) as u32,
                steps: Vec::new(),
                index: 0,
                left: 0.0,
                over: true,
                note: String::new(),
                by_hand: false,
            };
            record.follow(&session);
            if day == 1 && n == 0 {
                record.note = "Finished the first chapter".into();
            }
            storage.save_record(&record);
        }
    }
    let goal = |amount, measure, period, category, weekdays| Goal {
        id: new_id(),
        measure,
        amount,
        period,
        category,
        weekdays,
    };
    for task in tasks() {
        storage.save_task(&task);
    }
    storage.save_goal(&goal(120, Measure::Focus, Period::Day, None, true));
    storage.save_goal(&goal(
        3,
        Measure::Sessions,
        Period::Week,
        Some(Category::Training),
        false,
    ));
}

/// Opens a screen: `--visit 2 --open new`, `--visit 3 --open` with `goal` or `session`, `--scroll` from the top.
fn visit(app: &Controller) {
    let Some(screen) = number("--visit") else {
        return;
    };
    let window = &app.window;
    app.visit(screen as i32);
    let day = window.global::<MyDay>();
    match arg("--entry").as_deref() {
        Some("routine") => day.invoke_create(0),
        Some("meeting") => day.invoke_create(1),
        Some("plan") => day.invoke_propose(),
        Some("past") => window.global::<Stats>().invoke_new_past(),
        Some(id) if id.starts_with("t:") => day.invoke_open_task(id[2..].into()),
        Some(id) => day.invoke_open(id.into()),
        None => {}
    }
    if let Some(choice) = number("--repeat") {
        day.invoke_pick_repeat(choice as i32);
    }
    // `--for-task book` starts a task, and `--finish` ends the session a second later.
    if let Some(id) = arg("--for-task") {
        day.invoke_run_task(id.into());
    }
    let routines = window.global::<Routines>();
    let stats = window.global::<Stats>();
    if let Some(range) = number("--range") {
        stats.invoke_set_range(range as i32);
    }
    match arg("--open").as_deref() {
        Some("goal") => stats.invoke_new_goal(),
        Some("session") => {
            let day = stats.get_days().row_data(0).expect("a day");
            stats.invoke_open_session(day.rows.row_data(0).expect("a session").id);
        }
        Some("new") => routines.invoke_create(),
        Some(id) => routines.invoke_open(id.into()),
        None => {}
    }
    if let Some(y) = number("--scroll") {
        window.set_scroll(y as f32);
    }
}

/// `--calendar refused`, `--link offline`, and `--moved` for the Design review at 14:50.
fn calendar(app: &Controller) {
    if arg("--calendar").as_deref() == Some("refused") {
        app.hear_calendar(News::System(Err(Problem::Refused)));
    }
    if let Some(state) = arg("--link") {
        app.hear_calendar(News::Link("1".into(), Ok(Vec::new())));
        if state == "offline" {
            app.hear_calendar(News::Link("1".into(), Err(Problem::Offline)));
        }
    }
    // `--listed 1` for the names of three calendars in the settings.
    if arg("--listed").is_some() {
        let listed = |name: &str, writable| Listed {
            id: name.into(),
            name: name.into(),
            writable,
        };
        let all = vec![
            listed("Home", true),
            listed("Holidays", false),
            listed("Work", true),
        ];
        app.hear_calendar(News::System(Ok((all, Vec::new()))));
    }
    if arg("--moved").is_some() {
        let midnight = midmari::midnight(20_816);
        let entry = |from: i64, to: i64, name: &str| Entry {
            id: name.into(),
            name: name.into(),
            from: midnight + from * 60,
            to: midnight + to * 60,
        };
        let entries = vec![
            entry(570, 600, "Team standup"),
            entry(890, 935, "Design review"),
            entry(840, 870, "Client call"),
        ];
        app.hear_calendar(News::System(Ok((Vec::new(), entries))));
    }
}

fn main() -> Result<(), slint::PlatformError> {
    if let (Some(_), Some(path)) = (arg("--sample"), arg("--data")) {
        let folder = std::path::PathBuf::from(path);
        std::fs::create_dir_all(&folder).expect("the folder of the data");
        fill(folder.join("midmari.db"));
    }
    let app = Rc::new(Controller::new(sample())?);
    let window = &app.window;
    window.set_testing(true);
    // The edges that a phone draws over: top, bottom, left, right.
    if let Some(v) = numbers("--edges") {
        window.set_safe_top(v[0] as f32);
        window.set_safe_bottom(v[1] as f32);
        window.set_safe_left(v[2] as f32);
        window.set_safe_right(v[3] as f32);
    }
    app.set_settings(|s| {
        if arg("--settings").is_none() {
            s.theme = if arg("--theme").as_deref() == Some("light") {
                Appearance::Light
            } else {
                Appearance::Dark
            };
            s.less_motion = arg("--motion").as_deref() == Some("less");
            s.scene = scene("--scene-name");
            s.language = arg("--language").and_then(|code| {
                let mut all = Language::ALL.into_iter();
                all.find(|l| l.code() == code)
            });
            s.show_today = arg("--today").is_some();
        }
        s.shortcut = arg("--keys");
        s.slack = arg("--slack");
        s.calendar = match arg("--calendar").as_deref() {
            Some("ask") => None,
            Some("off") => Some(false),
            _ => Some(true),
        };
        if arg("--link").is_some() {
            s.calendar_links = vec![CalendarLink {
                id: "1".into(),
                name: "Team".into(),
            }];
        }
        if arg("--paired").is_some() {
            s.treadmills.add("1", "FS-9D00");
            s.treadmills.learn("1", 1.0, 8.0);
            s.treadmills.add("2", "Office");
        }
    });
    place(window);
    if arg("--then-scene").is_some() {
        let app = app.clone();
        Timer::single_shot(Duration::from_millis(600), move || {
            app.set_settings(|s| s.scene = scene("--then-scene"));
        });
    }
    app.set_rates(number("--lines"), number("--scene"));
    app.load(&arg("--routine").unwrap_or("Training".into()));
    // `--welcome 1` for the welcome screen, with the presets of work.
    if let Some(category) = number("--welcome") {
        app.greet(category as i32);
    }
    app.change_routine(|r| {
        if let Some(n) = number("--wait") {
            r.steps[n as usize].waits = true;
        }
        r.prepare = number("--prepare").unwrap_or(0.0);
    });
    // A treadmill without hardware: `--mill 0` is still, and `--mill 3` moves already.
    if arg("--locked").is_some() {
        let window = app.window.as_weak();
        // The lock holds only a session that is on the screen already.
        Timer::single_shot(Duration::from_millis(400), move || {
            if let Some(w) = window.upgrade() {
                w.set_locked(true);
            }
        });
    }
    if arg("--battery").is_some() {
        app.use_battery();
    }
    if let Some(speed) = number("--mill") {
        app.use_sample(speed, std::env::args().any(|a| a == "--refuse"));
    }
    if let Some(at) = numbers("--at") {
        app.set(|s| {
            s.index = at[0] as usize;
            s.left = at[1];
            for step in &mut s.steps[..at[0] as usize] {
                step.ran = step.secs;
            }
            if let Some(m) = numbers("--walked") {
                (s.steps[0].meters, s.steps[1].meters) = (m[0], m[1]);
            }
            s.state = match arg("--state").as_deref() {
                Some("paused") => State::Paused,
                Some("waiting") => State::Waiting,
                Some("finished") => State::Finished,
                _ => State::Running,
            };
        });
    }
    // The app connects to the treadmill, for a press on start.
    if arg("--dial").is_some() {
        app.dial_belt();
    }
    // What goes wrong with the treadmill, after a second.
    let report = match arg("--report").as_deref() {
        Some("lost") => Some(Report::Gone(Reason::Lost)),
        Some("missing") => Some(Report::Gone(Reason::NotFound)),
        Some("fast") => Some(Report::Moves {
            speed: 7.5,
            meters: None,
        }),
        _ => None,
    };
    if let Some(report) = report {
        let app = app.clone();
        Timer::single_shot(Duration::from_millis(1000), move || app.hear_belt(report));
    }
    // A calendar that fails, or a meeting that moved.
    calendar(&app);
    // The database answers on its own thread, and its message needs the event loop.
    let visit = {
        let app = app.clone();
        move || visit(&app)
    };
    Timer::single_shot(Duration::from_millis(300), visit);
    // `--choose 1` for the question before a walk.
    if arg("--choose").is_some() {
        window
            .global::<Routines>()
            .invoke_run("preset-interval-walk".into());
        if arg("--paired").is_some() {
            app.find_treadmill("1", "FS-9D00");
            app.find_treadmill("3", "Runner 5");
        }
    }
    // `--radio off`, `ask`, or `refused` for a search that Bluetooth stops.
    let radio = match arg("--radio").as_deref() {
        Some("off") => Some(Reason::Off),
        Some("ask") => Some(Reason::NotAsked),
        Some("refused") => Some(Reason::NotAllowed),
        _ => None,
    };
    if let Some(reason) = radio {
        let app = app.clone();
        Timer::single_shot(Duration::from_millis(900), move || {
            app.hear_search(MillNews::Blocked(reason));
        });
    }
    // `--peek 1` opens today over a tall portrait window.
    window.set_peeks(arg("--peek").is_some());
    // The settings as the app opens them. A value that a check changes stays, because no command comes after it.
    if arg("--screen").as_deref() == Some("settings") {
        window.show()?;
        window.invoke_open_settings();
        let settings = window.global::<SettingsPanel>();
        settings.set_testing(true);
        settings.set_style(format!("Menus: {MENU_STYLE}").into());
        // `--book -1` for the page of all scenes, and `--book 9` for one of them.
        if let Some(n) = number("--book") {
            let book = window.global::<SceneBook>();
            book.invoke_turn(1);
            if n >= 0.0 {
                book.invoke_open(n as i32);
            }
        }
        settings.set_about(arg("--about").is_some());
        // `--wheel 1500` scrolls the page down.
        if let Some(y) = number("--wheel") {
            let window = window.as_weak();
            Timer::single_shot(Duration::from_millis(500), move || {
                if let Some(w) = window.upgrade() {
                    let event = slint::platform::WindowEvent::PointerScrolled {
                        position: LogicalPosition::new(
                            w.window().size().width as f32 / w.window().scale_factor() - 60.0,
                            300.0,
                        ),
                        delta_x: 0.0,
                        delta_y: -y as f32,
                    };
                    w.window().dispatch_event(event);
                }
            });
        }
        // `--mills 1` for the page of all treadmills, and `--mills 2` for the first of them.
        if let Some(page) = number("--mills") {
            let mills = window.global::<MillBook>();
            mills.invoke_turn(1);
            app.find_treadmill("1", "FS-9D00");
            app.find_treadmill("3", "Runner 5");
            if page == 2.0 {
                mills.invoke_open(0);
            }
        }
        if let Some(problem) = arg("--slack-problem") {
            settings.set_slack_problem(problem.into());
            settings.set_slack_again(true);
        }
        drive(window, |w| {
            let s = w.global::<SettingsPanel>();
            format!(
                "timer {:?} awake {} light {} running {}, settings open {} page {} scene {} awake {} around {} highest {:.1} status {:?}",
                w.get_look(),
                w.get_keep_awake(),
                w.global::<Theme>().get_light(),
                w.get_running(),
                s.get_open(),
                w.global::<SceneBook>().get_page(),
                s.get_scene(),
                s.get_awake(),
                s.get_free_around(),
                w.global::<MillBook>().get_highest(),
                s.get_slack_status()
            )
        });
        return app.run();
    }
    if arg("--finish").is_some() {
        let app = app.clone();
        Timer::single_shot(Duration::from_millis(1300), move || {
            app.set(|s| {
                let last = s.steps.len() - 1;
                for step in &mut s.steps[..last] {
                    step.ran = step.secs;
                }
                (s.index, s.left) = (last, 0.2);
            });
        });
    }
    if let Some(secs) = number("--slept") {
        let app = app.clone();
        Timer::single_shot(Duration::from_millis(400), move || app.sleep_for(secs));
    }
    let shown = app.clone();
    drive(window, move |_| {
        shown.read(|s| {
            let speed = match s.step().speed {
                None => String::new(),
                Some(speed) => format!(", {speed:.1} km/h"),
            };
            let (state, index, left) = (s.state, s.index, s.left);
            let open = shown.window.global::<SettingsPanel>().get_open();
            let settings = if open { ", settings open" } else { "" };
            let hidden = if shown.window.window().is_visible() {
                ""
            } else {
                ", hidden"
            };
            let notice = shown.window.get_notice().title;
            let notice = if notice.is_empty() {
                String::new()
            } else {
                format!(", notice {notice}")
            };
            format!("{state:?}, step {index}, {left:.0} s left{speed}{settings}{hidden}{notice}")
        })
    });
    if arg("--hidden").is_some() {
        let weak = window.as_weak();
        Timer::single_shot(Duration::from_secs(1), move || {
            if let Some(w) = weak.upgrade() {
                let _ = w.hide();
            }
        });
        window.show()?;
        return slint::run_event_loop_until_quit();
    }
    app.run()
}
