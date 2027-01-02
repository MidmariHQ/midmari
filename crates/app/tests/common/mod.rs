//! A walk through every screen of the app, with a sample of each thing a person can have.

use midmari::{
    Controller, LinkRow, MillBook, MyDay, Outside, Routines, SceneBook, SettingsPanel, Stats,
};
use midmari_core::history::{ForTask, Record};
use midmari_core::planner::{Meeting, Planned};
use midmari_core::routine::{Category, OwnId, presets};
use midmari_core::scene::Look;
use midmari_core::session::{Session, State};
use midmari_core::sound::OwnSound;
use midmari_core::task::Task;
use slint::{ComponentHandle, LogicalSize, Model, ModelRc, VecModel};
use std::time::Duration;

/// A session on the treadmill, on the day before the one in the pictures.
fn walked() -> Record {
    let walk = presets().into_iter().find(|r| r.name == "Interval walk");
    let mut session = Session::new(walk.expect("a preset"));
    for step in &mut session.steps {
        step.ran = step.secs;
    }
    let mut record = Record {
        id: "walk".into(),
        routine: session.routine.id.clone(),
        name: session.routine.name.clone(),
        category: Category::Training,
        task: Some(ForTask {
            id: "Report".into(),
            name: "Report".into(),
        }),
        started: 0,
        day: 20_815,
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

pub fn sample() -> Outside {
    let presets = presets();
    let meeting = |from: f64, name: &str| Meeting {
        id: name.into(),
        by_hand: false,
        from,
        to: from + 30.0,
        name: name.into(),
    };
    let task = |name: &str, done| Task {
        id: name.into(),
        name: name.into(),
        category: Category::Work,
        routine: Some(presets[0].id.clone()),
        minutes: 30,
        due: None,
        done,
    };
    let mut garden = Look::new(OwnId(7));
    garden.take_picture("garden.jpg".into(), "Our garden");
    Outside {
        accounts: true,
        now: Some(605.0),
        scenes: vec![garden],
        own_sounds: vec![OwnSound::new(OwnId(8), "Gong", "gong.mp3".into())],
        meetings: vec![
            meeting(660.0, "Design review"),
            meeting(840.0, "Client call"),
        ],
        plans: vec![Planned {
            id: "plan".into(),
            routine: presets[0].id.clone(),
            day: 20_816,
            at: 885.0,
            rounds: 4,
            keeps: false,
            task: None,
            repeat: None,
        }],
        tasks: vec![
            task("Report", false),
            task("Book", false),
            task("Notes", true),
        ],
        records: vec![walked()],
        ..Outside::default()
    }
}

/// Opens each screen in each size, and calls `see` with its name.
#[allow(
    dead_code,
    reason = "each test file builds this module, and not each one walks"
)]
pub fn walk(app: &Controller, sizes: &[(f32, f32)], mut see: impl FnMut(&str)) {
    let window = &app.window;
    let day = window.global::<MyDay>();
    let routines = window.global::<Routines>();
    let stats = window.global::<Stats>();
    for &(width, height) in sizes {
        window.window().set_size(LogicalSize::new(width, height));
        let mut look = |place: &str| {
            // A screen is judged when its movements are over.
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
            see(&format!("{place}, {width} by {height}"));
        };
        app.greet(0);
        look("Welcome");
        window.global::<midmari::Welcome>().invoke_skip();
        for (state, name) in [
            (State::Ready, "Timer"),
            (State::Running, "Running"),
            (State::Paused, "Paused"),
            (State::Waiting, "Waiting"),
            (State::Finished, "Finished"),
        ] {
            app.set(|s| s.state = state);
            look(name);
        }
        app.set(|s| s.state = State::Ready);
        window.set_today(true);
        look("Today beside the ring");
        window.set_today(false);
        window.set_peeks(true);
        look("Today over the screen");
        window.set_peeks(false);
        app.visit(1);
        look("My day");
        day.invoke_create(0);
        look("A new plan");
        day.invoke_create(1);
        look("A new meeting");
        day.invoke_open_task("Report".into());
        look("A task");
        app.visit(2);
        look("Routines");
        routines.invoke_create();
        look("The editor");
        // Each new routine stays in the list.
        routines.invoke_delete();
        let walk = presets().into_iter().find(|r| r.name == "Interval walk");
        routines.invoke_open(walk.expect("a preset").id.into());
        look("A walk in the editor");
        app.visit(3);
        look("Stats");
        stats.invoke_new_goal();
        look("A new goal");
        for category in 0..4 {
            for (measure, period) in [(0, 0), (1, 0), (1, 1)] {
                stats.invoke_new_goal();
                stats.invoke_set_goal_measure(measure);
                stats.invoke_set_goal_period(period);
                stats.invoke_set_goal_category(category);
                stats.invoke_put_goal();
            }
        }
        look("Stats with goals");
        for _ in 0..stats.get_goals().row_count() {
            let goal = stats.get_goals().row_data(0).expect("a goal");
            stats.invoke_open_goal(goal.id);
            stats.invoke_delete_goal();
        }
        stats.invoke_open_session("walk".into());
        look("A session");
        stats.invoke_close();
        app.visit(0);
    }
    window.invoke_open_settings();
    let settings = window.global::<SettingsPanel>();
    // As wide as the panel, and tall enough to show every row.
    window.window().set_size(LogicalSize::new(390.0, 4000.0));
    let mut look = |place: &str| {
        // A page comes in with a movement, and is not there before it starts.
        i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));
        see(place);
    };
    look("Settings");
    settings.set_keys("⌃⌥M".into());
    settings.set_login_waits(true);
    settings.set_slack_name("Gong".into());
    settings.set_kept("9".into());
    let link = |name: &str, bad| LinkRow {
        name: name.into(),
        note: "".into(),
        bad,
    };
    let links = VecModel::from(vec![link("Team", true), link("Family", true)]);
    settings.set_links(ModelRc::new(links));
    settings.set_calendar_on(true);
    look("Settings with everything connected");
    settings.set_calendar_refused(true);
    settings.set_slack_again(true);
    look("Settings with every problem");
    settings.set_slack_name("".into());
    settings.set_slack_waits(true);
    settings.set_keying(true);
    look("Settings that wait for a person");
    settings.set_about(true);
    look("About");
    settings.set_about(false);
    let mills = window.global::<MillBook>();
    mills.invoke_turn(1);
    look("No treadmills");
    mills.invoke_seek();
    app.find_treadmill("a", "FS-9D00");
    app.find_treadmill("b", "Runner 5");
    mills.invoke_add(0);
    look("The treadmills");
    mills.invoke_open(0);
    look("A treadmill");
    mills.set_help("FS".into());
    mills.set_is_default(false);
    look("A treadmill without Bluetooth");
    mills.invoke_turn(0);
    let book = window.global::<SceneBook>();
    book.invoke_turn(1);
    look("The scenes");
    book.invoke_open(0);
    look("A scene of the app");
    book.invoke_open(10);
    window.global::<SceneBook>().set_has_light(true);
    look("A scene of a person");
}
