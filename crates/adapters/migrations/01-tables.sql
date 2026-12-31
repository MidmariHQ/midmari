-- Each table has the time of the last change, in seconds since 1970 in UTC.

CREATE TABLE routines (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    category TEXT NOT NULL,
    rounds INTEGER NOT NULL,
    prepare_seconds REAL NOT NULL,
    skip_last_rest INTEGER NOT NULL,
    treadmill INTEGER NOT NULL,
    slack INTEGER NOT NULL,
    sound TEXT NOT NULL,
    scene TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    changed_at INTEGER NOT NULL
) STRICT;

CREATE TABLE steps (
    routine_id TEXT NOT NULL REFERENCES routines (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    -- 1 for a step that comes once, after the last round.
    ends_routine INTEGER NOT NULL,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    seconds REAL NOT NULL,
    speed REAL,
    scene TEXT,
    waits INTEGER NOT NULL,
    PRIMARY KEY (routine_id, position)
) STRICT;

-- A session copies the names of its routine and its task, and has no key to them, so it outlives both.
CREATE TABLE sessions (
    id TEXT PRIMARY KEY,
    routine_id TEXT NOT NULL,
    routine_name TEXT NOT NULL,
    category TEXT NOT NULL,
    task_id TEXT,
    task_name TEXT,
    started_at INTEGER NOT NULL,
    -- The day since 1970-01-01 and the minute of the day, on the clock where you were.
    day INTEGER NOT NULL,
    minute INTEGER NOT NULL,
    step INTEGER NOT NULL,
    seconds_left REAL NOT NULL,
    is_over INTEGER NOT NULL,
    note TEXT NOT NULL,
    -- 1 when a person added the session, and no timer ran.
    by_hand INTEGER NOT NULL,
    changed_at INTEGER NOT NULL
) STRICT;

CREATE INDEX sessions_by_day ON sessions (day);
-- One session at most is open. After a crash, it is the one to recover.
CREATE UNIQUE INDEX one_open_session ON sessions (is_over) WHERE is_over = 0;

CREATE TABLE session_steps (
    session_id TEXT NOT NULL REFERENCES sessions (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    round INTEGER NOT NULL,
    -- The place of the step in its round. The first and the last step can be outside of the rounds.
    place INTEGER,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    seconds REAL NOT NULL,
    seconds_done REAL NOT NULL,
    speed REAL,
    meters REAL NOT NULL,
    scene TEXT NOT NULL,
    waits INTEGER NOT NULL,
    PRIMARY KEY (session_id, position)
) STRICT;

CREATE TABLE goals (
    id TEXT PRIMARY KEY,
    measure TEXT NOT NULL,
    amount INTEGER NOT NULL,
    period TEXT NOT NULL,
    category TEXT,
    weekdays INTEGER NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    changed_at INTEGER NOT NULL
) STRICT;

-- A routine that you placed on a day, at a minute of the clock where you are.
CREATE TABLE planned_routines (
    id TEXT PRIMARY KEY,
    routine_id TEXT NOT NULL,
    day INTEGER NOT NULL,
    minute INTEGER NOT NULL,
    rounds INTEGER NOT NULL,
    -- 1 when it stays although it runs into something.
    keeps_place INTEGER NOT NULL,
    task_id TEXT,
    repeat_id TEXT,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    changed_at INTEGER NOT NULL
) STRICT;

CREATE INDEX planned_routines_by_day ON planned_routines (day);

-- The meetings that you add by hand. Those of a calendar stay in the calendar.
CREATE TABLE meetings (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    day INTEGER NOT NULL,
    minute INTEGER NOT NULL,
    minutes INTEGER NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    changed_at INTEGER NOT NULL
) STRICT;

CREATE INDEX meetings_by_day ON meetings (day);

CREATE TABLE tasks (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    category TEXT NOT NULL,
    routine_id TEXT,
    -- The planned time. 0 stands for no plan.
    minutes INTEGER NOT NULL,
    -- In days since 1970-01-01.
    due_day INTEGER,
    is_done INTEGER NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    changed_at INTEGER NOT NULL
) STRICT;

-- The rule for a planned routine that comes again. Each day gets a planned routine of its own.
CREATE TABLE repeats (
    id TEXT PRIMARY KEY,
    routine_id TEXT NOT NULL,
    task_id TEXT,
    minute INTEGER NOT NULL,
    rounds INTEGER NOT NULL,
    -- The word for the days, such as "weekdays" or "monday".
    days TEXT NOT NULL,
    -- The last day that got its planned routine.
    made_day INTEGER NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    changed_at INTEGER NOT NULL
) STRICT;

-- A scene that a person made, or a change to one that comes with the app.
CREATE TABLE scenes (
    -- The word for the scene, as the routines and the steps have it.
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    -- The word for the scene of the app whose picture it shows, or "file" for the picture of a person.
    shows TEXT NOT NULL,
    -- The names of files in the folder of the pictures.
    picture TEXT,
    picture_light TEXT,
    -- "usual" is the movement that belongs to a picture of the app.
    movement TEXT NOT NULL,
    -- The word for the scene that it sounds like, or "none".
    sound TEXT NOT NULL,
    volume REAL NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    changed_at INTEGER NOT NULL
) STRICT;

-- A sound that a person added, for the alerts and the scenes.
CREATE TABLE sounds (
    -- The word for the sound, as the routines and the scenes have it.
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    -- The name of a file in the folder of the sounds.
    file TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    changed_at INTEGER NOT NULL
) STRICT;

-- The Slack status from before a focus step, so it comes back also after a crash. One row at most.
CREATE TABLE slack_before (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    text TEXT NOT NULL,
    emoji TEXT NOT NULL,
    ends_at INTEGER,
    our_text TEXT NOT NULL,
    our_emoji TEXT NOT NULL,
    our_ends_at INTEGER,
    -- The end of the pause of notifications that the app began.
    quiet_until INTEGER,
    changed_at INTEGER NOT NULL
) STRICT;
