# Features

Midmari runs routines, records them, and fits them into your day.

## Routines

A routine is a list of steps, repeated for a number of rounds.

- Create, edit, and delete a routine. A deleted routine can come back with "Undo" for a few seconds, and its sessions stay in the history.
- Change a routine that comes with the app like one of your own, or make a copy of it. "Restore original" brings it back to how it was. Its sessions and its plans stay with it. From the first change on, it keeps its own sound and scene, and no longer follows the ones in the settings.
- Leaving the editor saves the changes, with "Undo" too.
- Set the number of rounds or the total time. The app works out the other one.
- Add a prepare step before the first round, and one final step after the last round, such as a long rest.
- Skip the last rest.
- Choose for each step whether it starts automatically or waits for you.
- Choose the category, the sounds, the scene, and the focus actions.
- Give a step its own scene, such as the night train for work and evening hills for a walk. Without one, it uses the scene of the routine, its "Background" in the editor. A step on the treadmill uses the evening hills instead.
- Export a routine to a file, and send it to another person. They get it with an import in the settings, beside the routines that they have. The file leaves out your own pictures and sounds.
- Start another routine at any time. The session that runs ends by itself, and stays in the history.

These presets come with the app:

| Preset | Steps | Rounds | Total |
|---|---|---|---|
| Training | 2m focus, 2m rest | 4 | 16m |
| Stretching | 45s focus, 15s rest | 10 | 10m |
| Wall sit | 2m focus, 2m rest | 4 | 16m |
| Lunges | 45s left leg, 45s right leg, 30s rest | 4 | 8m |
| Pomodoro | 25m focus, 5m rest | 4 | 2h |
| Study and recall | 20m read, 5m recall, 5m rest | 3 | 1h 30m |
| Interval walk | 2m focus at 4 km/h, 2m rest at 3 km/h | 4 | 16m |
| Work and walk | 25m focus, 10m walk at 4 km/h | 3 | 1h 45m |

The last two use the treadmill. The walk in "Work and walk" is a rest step with a speed. Their steps follow each other by themselves. You can change a step so that it waits for you.

## Session

A session is one run of a routine.

- Start, pause, resume, skip a step, go back a step, add time, and stop. After a stop, the routine is ready from its first step.
- A skip starts the next step, also when the session is paused. A step that waits for you still waits.
- See the time left, the step, the round, the next step, and the time at which the session ends. A walk has its speed and lap in the place of the end.
- Lock the screen while a session is open, to prevent accidental touches beside a treadmill. A locked screen takes a pause, which also stops the belt, and "Not yet" before a belt starts. It takes nothing that can start the belt. Only a press of one second ends the lock. It also ends with the session, and when another screen, the settings, or a question opens. The buttons of the lock screen of a phone, the tray icon, and the treadmill work as before.
- Closing the window keeps the session running. The tray icon shows it, and its menu controls it. On a Mac, the app leaves the Dock until its window opens again. On a desktop without tray icons, the app ends with its window, and the session waits for the next start.
- Quitting the app keeps the session too. The next start offers to recover it. The app first stops the belt and saves the last change. It ends when the belt is still. A faster belt gets more time for that: up to about 7 seconds from 1 km/h, and 19 from 6 km/h.
- On Android, the Back button goes back one page. On the timer it leaves the app, as the Home button does, and the session goes on.
- The screen stays awake while the window is open or a session runs. A switch in the settings and in the menus lets the screen sleep, and the app remembers the choice.
- The session pauses when the computer sleeps. On wake, the app opens its window and offers to resume. On a phone, the session goes on while the screen is off.
- After a crash or a restart, the app offers to recover the session. When the belt could move at that moment, the app first connects and stops it.
- At the end, a summary shows the time in focus, the progress of a goal, and what comes next in your day. You can add a note, and mark the task as completed.
- From the summary you can start again, or take a rest of 5 minutes. Such a rest is not kept in the history. When it ends, the routine before it is ready again.
- When you stop a session early, a message says how much was kept, and offers a note.

## Alerts

- With the sounds of the app, focus, rest, and finish each sound different. A 3-2-1 countdown comes before each change.
- Your own sound is the same at each change. It fades out after 6 seconds, or when the next alert starts. The numbers 3, 2, 1 keep their short sound.
- A notification appears at each change when Midmari is not in front. A phone also shows it while its screen is locked.
- On an iPhone, the sound of the scene goes on while the phone is locked, and also in silent mode. The countdown and the sound of each step come with it. When the scene is silent, iOS plays its own sound at each change.
- On Android, a lasting notification shows the session while Midmari is not on the screen: the step, a countdown, what comes next, and a bar with the steps in their colors that moves with the time. It has the same design as on an iPhone. Android shows it closed at first, with the countdown, the line, and all buttons.
- On an iPhone, the lasting notification stands on the lock screen and in the Dynamic Island. It holds the next eight steps. With a scene that plays, Midmari adds more while the phone is locked. Without one, a longer session ends there with a line that asks you to open Midmari.
- The buttons of a lasting notification pause, resume, skip, and stop, also on the lock screen. Stop ends the session at once, without a question, and the history keeps the time. A session that you pause there keeps the notification, so you can resume from there. With a treadmill on Android, the notification also shows the speed, and it stays while Midmari is on the screen.
- Volume and mute are separate from the ambient sound of a scene.
- While another app plays, or during a call, the sound of a scene is quiet. It comes back by itself about three seconds later. The session and its alerts go on. When you start a session with music on, the music goes on and the scene stays quiet. "Mute when other apps play" in the settings turns this off, and then both play together. A player that is paused does not count. macOS asks for the permission to record the sound of the system, because the app measures how loud the others are. It never keeps their sound, and without the permission the scene plays. Linux does not tell about a call, and macOS can measure from version 14.2 on.

## Treadmill

A routine can drive a treadmill that follows the Bluetooth standard for fitness machines. Each step sets the speed of the belt, such as 2 minutes at 4 km/h, then 2 minutes at 3 km/h.

- Add a treadmill once, on the Treadmills page of the settings. The app reads its minimum and maximum speed, and offers only speeds between them.
- Add more than one, such as one at home and one at work. Each has a name, and one of them is the default. The page also searches for new ones, and removes one after a question.
- Choose the treadmill each time you pick a routine that uses one. The default has the mark, and a new treadmill can be added there. You press start once, beside the belt, and then the app connects. The choice holds until you pick such a routine again, and does not change the default.
- Or walk without a treadmill. The same steps then run as a plain timer.
- Choose the treadmill for a routine with one switch. The belt then starts, changes speed, pauses, resumes, and stops with the session, by itself.
- It works in both directions: when you stop the belt on the treadmill, the session pauses. When you start it there within 30 seconds, the session goes on. After that, press Resume in the app.
- Give a step a speed, or leave it out. A step without a speed stops the belt, so you can sit down and work.
- Change the speed while you walk, with minus and plus on the timer screen, the up and down arrow keys, or the buttons of the treadmill. The new speed also holds for the same step in later rounds of the session. The routine keeps its own speed.
- See the speed, and where you are on a [lap track](design.md#the-lap-track) of 400 m. The distance goes on from one walk to the next in the same session. The history keeps the distance and the average speed.
- A routine with speeds also runs without the treadmill, as a plain timer without a lap track.

The belt moves under a person, so these rules always hold:

- The belt starts by itself only in a running session that uses the treadmill. The time of the step begins when the belt moves, after the treadmill's own countdown.
- You press start once, also when the app is not connected yet. It connects, and then the belt starts.
- The countdown of the treadmill is the only wait at a walk, also after a skip. The app sends the start at once, and shows "Treadmill starting" over every screen until the belt moves.
- Before a walk that begins by itself, a sound and a notice over every screen come in the last 10 seconds of the step before.
- Both notices have a "Not yet" button. It keeps the belt still, also during the countdown, and the step waits for you.
- The belt never starts by itself after sleep of the computer, a restart of the app, a stop on the treadmill, or a connection that went away while it moved. Then you press resume, or within 30 seconds of a pause, start on the treadmill.
- When the connection goes away while the belt is still, the session goes on and the app connects again. The next walk then starts by itself, but only when the treadmill says that the belt is still. When the walk begins and the app is neither connected nor connecting, the step waits for you.
- The belt starts at its minimum speed, and changes its speed little by little, by about 1 km/h each second, until it has exactly the speed of the step. It never goes past it. A stop does not wait for that.
- The 3-2-1 countdown comes before each change of speed, and the screen shows the new speed.
- A treadmill takes one connection, so only a session that runs holds it. Start and Resume connect. After Stop or the end, the app lets the treadmill go as soon as the belt is still. A pause keeps it for 30 seconds more, but not when you lock the phone or open another app. Then another device can use it. "Test" in the settings connects for a moment, and reads the speeds of the belt.
- You set a maximum speed for each treadmill. It is 6 km/h until you change it. The speed buttons stop there.
- A new speed never starts a still belt.
- The belt stops when a step has no speed, when the session pauses, waits, stops, or finishes, and before the computer sleeps or the app quits. On a phone, a walk goes on when you lock the screen or open another app, and the belt stops when you swipe Midmari away. Wear the safety key: when the phone ends Midmari by force, only the treadmill can stop the belt, until Midmari opens again.
- The app says that the belt stopped only after the treadmill reports it.
- The buttons and the safety key of the treadmill come first. When you change the speed there, the app follows it.
- When the connection is lost while the belt moves, the session pauses, and a warning over every screen tells you to use the stop button of the treadmill.

## My day

My day shows today's meetings, planned routines, and free time in one list, in the order of the day.

- You add the meetings of the day by hand.
- For each stretch of free time of at least 20 minutes, the app offers a suggestion: an open task with its routine first, then the longest routine that fits, with fewer rounds when that helps. Training comes last, and the routine that runs now is left out. A task comes in one gap only. You accept it, move it, ask for another one, or reject it.
- A planned routine starts with one click. It leaves the list, and the session takes its place.
- "Plan my day" proposes a whole day. Nothing is planned until you approve it, and one Undo takes all of it back.
- The app warns you when a routine runs into a meeting. For a planned routine, it offers fewer rounds, or the nearest free time. The timer screen says before the start that the session would run into a meeting.
- When the time of a planned routine is over and it did not start, the app offers the next free time for it, or removes it.
- The app reminds you 5 minutes before a meeting, also during a focus step. It knows the meetings of today, so one in the first minutes after midnight gets a late reminder or none.
- Set your working hours and a buffer around each meeting.
- My day covers one day. At midnight, a new one starts, and the plans of the last one go.
- A planned routine can repeat: every day, every weekday, or every week, such as each Monday at 18:00. What you change in its detail counts for each day. What you move in the timeline, answer to a message, start, or remove counts for today only. "Does not repeat" ends it.

## Tasks, goals, and stats

- Keep a simple list of tasks, each with a category, an optional routine, and an optional due date.
- The task that is due first comes first in the list, and in the free time of the day. A task that is still open after that day says "Overdue".
- Start a task from the list, or give it to a planned routine. The session then belongs to the task.
- A completed task stays in the list until you delete it, or all completed tasks together. Its sessions keep its name.
- Compare the planned time of a task with the time spent.
- Set a goal, such as 4 hours of focus a day or 3 training sessions a week. A daily goal can count on weekdays only.
- See totals for each day, week, and category, with streaks and the full history.
- See the last 7 or 30 days as a chart with your goal on it, and move to earlier days.
- Open a session of the history to add a note, start its routine again, or delete it.
- Add a session of the past yourself: its routine, day, start, and minutes in focus. It counts for goals and streaks like each other session, and the history says "added manually". It cannot end in the future.
- Only time that ran counts as focus. The part of a step that you skip does not.
- A session over midnight belongs to the day on which it started.
- A session that you stop before a minute of it ran is not kept. The time to get ready does not count for that. A walk without focus is kept too.
- Export the history as a table (CSV), from the Stats screen. A spreadsheet opens it, with one row for each session. The times are in whole minutes, and the distance in meters.
- Export all data to a file, from the settings. It is in your downloads, and on an iPhone in the app Files, under Midmari. The session that runs now and the settings are not in it.
- Import that file on another device. The app adds what the device does not have, and changes nothing that is there. So you can import the same file again. The settings say what is new.
- An import leaves out a scene or a sound of your own when its file is not on the device, and says so. It also leaves out plans and meetings of days that are over.

## Scenes

A scene has three layers: a picture, a movement over it, and a sound. Each one is a choice of its own. Eleven scenes come with the app. The settings show each one as a small picture.

- Choose the picture of any scene: one of those that the app paints, or your own, JPG or PNG. Your own picture can have a second one for the light theme.
- Choose its movement, on any picture: none, rain, snow, petals, snow and petals, leaves, lanterns, stars, drifting sand, bubbles and fish, waves, fireflies, or Ramadan lanterns. "Original" is the movement that belongs to a picture of the app. "None" keeps the whole picture still.
- Watch the picture and the movement together at the top of the page of the scene, while you choose.
- Add a scene. It starts with the evening hills and without a sound, and appears in every list of scenes, after those of the app.
- Choose its sound, which is none, that of a scene of the app, or your own, and its volume. Your own sound plays on repeat while the session runs, and starts from its beginning after a pause. "Play" lets you hear it for a few seconds.
- Change the picture, the movement, and the sound of a scene that comes with the app too. "Restore original" brings it back to how it was.
- On a phone, a picture comes from your photos. Midmari sees only the one that you choose.
- Midmari keeps a copy of each picture, so you can move or delete the first file. The export names the pictures and does not hold them.
- Delete your own scene after a question. A routine or a step that used it shows no scene.
- A picture that cannot be read shows no scene, and the session goes on.

## Your sounds

Alerts and scenes can use your own sounds, beside those of the app.

- Add an MP3, WAV, FLAC, OGG (Vorbis), or M4A file in the settings, or on the page of a scene, which then uses it at once.
- The sound appears in the lists for the alerts, the routines, and the scenes, under the name of its file. "Play" lets you hear it.
- Midmari keeps a copy of each sound, so you can move or delete the first file. The export names the sounds and does not hold them.
- Remove a sound after a question. An alert that used it rings the bell, and a scene is silent. The same happens when its file is gone.
- A file that Midmari cannot play is refused with a reason. This includes a song with copy protection.

## Settings

- General: open at login, global shortcut, keep the screen awake (on by default), working hours, buffer around meetings
- Appearance: the language, which is the one of the system or your choice; the theme, which is the same as the system (the default), dark, or light, also with a button on the timer screen while no session is open; reduced motion; saving battery, which turns off scene animations on battery power
- Scenes: scene from the routine, or one scene for all presets and new routines. Change a scene that comes with the app, or add your own. See [Scenes](#scenes).
- Sounds: sound for presets and new routines, volume and mute for alerts and for scenes, both at full volume until you lower them, whether scenes are quiet for other apps (on by default), your own sounds, notifications. See [Your sounds](#your-sounds).
- Treadmills: add, name, default, maximum speed, connect, remove
- Data: export all data, import an export, or delete everything
- About: a page with the version, the owner, and what the app is for

The languages are Arabic, Chinese, English, French, German, Hindi, Russian, and Turkish. When the system uses another one, the app is in English. A new choice counts at once, also while a session runs.

The settings slide in at the side of the window. They open from the button on the timer, from the menu, or with Command and comma (Control and comma on Windows and Linux). A change counts at once, without a save button. Deleting all data asks first, because it cannot be undone, and then shows the welcome screen. What goes:

- Routines, sessions, goals, tasks, the day, and your scenes and sounds
- The treadmills. One whose belt moves stays, because the app must be able to stop it, and a message says so.

The other settings stay.

The shortcut starts and pauses a session from any app. The app has none until a person sets one:

- It holds two of Control, Option, and Command, because other apps use most keys with one of them.
- It names a key by its place on the keyboard, so it works in every language that a person types in.
- The app refuses keys that the system or another app uses, and says so.
- When the belt of the treadmill needs a person, the shortcut also opens the window.
- On Linux, the shortcut works on X11. Wayland gives no app the keys of others, so its row says that this system does not offer it.

The system decides what opens at login, so the switch shows what the system says. A person can change it in both places.

The app asks for a permission when a feature needs it, not at the first start. When a system does not offer something, such as a global shortcut, its row says so.

## Calendars and Slack

The app does not offer these. Their code and their tests stay in the repository, and `accounts` in `Outside` turns them on. On Android, they also need the permissions for the internet and for the calendars in the manifest.

Calendars:

- Meetings come from the Calendar app on macOS and an iPhone, from the calendars of an Android phone, and from calendar links (ICS).
- When a meeting moves, the app offers to move the planned routines around it.
- Choose which calendars of the system count.
- A meeting that you decline, that lasts all day, or that shows you as free takes no time. A calendar link does not say which answer is yours, so a meeting that you decline there still counts.
- When a calendar does not answer, the last meetings stay, with their time.
- If you turn it on, the app writes the planned routines of today to a calendar that you choose, so others see you as busy. They see the name of the routine, and not the task.
- "Delete everything" takes the planned routines that are not over out of the calendar, and the addresses of the links out of the secret store.

Slack is a focus action. A focus action runs when a focus step starts, and is undone when the step ends, pauses, or stops.

The Slack action sets your status, such as "Focusing", with an end time, and pauses Slack notifications.

- It is off until you turn it on, and you choose it for each routine.
- Because of the end time, the status clears automatically if the app stops.
- The app saves your earlier status before it changes it, and restores it afterwards.
- It leaves your status alone during a meeting.
- When Slack fails, the session goes on and the app shows a small warning.
- "Delete everything" brings the earlier status back before the app forgets the account.
- [Slack](slack.md) says how the app connects.

## Not included

- An app or website blocker
- Accounts and sync
- Control of the system's Do Not Disturb
- Exercise libraries and rep counting
