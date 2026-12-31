# Midmari

The words this project uses. Use each one in the docs, the code, and the commits. The app uses them too, except where people know another word from apps for timers, fitness, and planning.

## Timer

**routine**: A list of steps, repeated for a number of rounds. The user creates it, names it, and runs it.
_Avoid_: workout, program, template

**step**: One timed part of a routine. It has a name, a length, and a type: prepare, focus, or rest.
_Avoid_: phase, stage

**focus**: The type of a step in which the user works, trains, or studies.
_Avoid_: work step, active step

**rest**: The type of a step in which the user recovers.
_Avoid_: break, pause step

**prepare**: The type of a short step before the first focus step.
_Avoid_: warm-up, lead-in

**round**: One pass through the repeated steps of a routine.
_Avoid_: lap, cycle

**preset**: A routine that comes with the app. The user can change it, copy it, and restore the original.
_Avoid_: built-in routine

**session**: One run of a routine, from start to finish or stop.
_Avoid_: timer run

**alert**: A planned moment at which the app must get the user's attention, such as the end of a step.
_Avoid_: alarm

**notification**: The message that the operating system shows for an alert.
_Avoid_: toast, banner

**lasting notification**: The notification that stays on a phone while a session goes on and Midmari is not on the screen. It counts down, shows the step, and has buttons.
_Avoid_: live card, widget

**focus action**: Something the app does outside itself when a focus step starts or ends, such as a change of Slack status.
_Avoid_: automation, integration

## Treadmill

**treadmill**: A machine that the app reads and controls over Bluetooth during a session.
_Avoid_: walking pad, running machine

**default treadmill**: The one that a session uses when a person chooses no other.
_Avoid_: main, primary, favorite

**belt**: The part of the treadmill that moves. The app starts it, sets its speed, and stops it. A text of the app names the treadmill, except when a person stands beside the belt.

**speed**: How fast the belt moves, in kilometers per hour. A step can have one.
_Avoid_: pace

**lap**: 400 m on the treadmill, as on a real running track.
_Avoid_: round, which is a pass through the steps

**lap track**: The small running track inside the ring that shows where the user is in the lap.
_Avoid_: distance bar

## Day

**meeting**: An entry read from the user's calendar, or added by hand.
_Avoid_: appointment

**calendar link**: The address of a calendar file (ICS) that the app reads. It is a secret, because it can open a private calendar.
_Avoid_: feed, subscription

**free time**: A stretch of the day with no meeting and no planned routine.
_Avoid_: free slot, opening

**planned routine**: A routine that the user placed at a time of the day.
_Avoid_: time block

**repeat**: The rule for a planned routine that comes again, such as every weekday. Each day gets a planned routine of its own.
_Avoid_: recurrence, series

**suggestion**: A routine that the app offers for free time. It becomes a planned routine when the user accepts it.
_Avoid_: recommendation

**reminder**: The word over every screen, 5 minutes before a meeting.
_Avoid_: meeting alert

**task**: A thing the user wants to get done. A session can belong to one.
_Avoid_: todo, to-do

**category**: The area a routine or a task belongs to: training, work, or study.
_Avoid_: tag

**goal**: An amount of focus time or a number of sessions that the user wants to reach in a day or a week.
_Avoid_: quota

## Look

**Hexa**: The character of the app, drawn from the raised start button.
_Avoid_: mascot, robot

**ring**: The circle that shows the current round. Each step is one arc.
_Avoid_: dial, progress circle

**scene**: A picture behind the ring, such as a rainy room, with a movement and an ambient sound. Some come with the app, and a person can add more.
_Avoid_: wallpaper

**movement**: The parts that move over the picture of a scene, such as rain or fireflies. On the screen its name is "Animation", the word that people know from other apps.
_Avoid_: effect, animation

**sound**: What an alert or a scene plays. Some come with the app, and a person can add more from files.
_Avoid_: tone, track, audio

**mini window**: The small window that stays on top of other windows.
_Avoid_: widget, floating window

**tray icon**: The icon of the app in the system's own bar: the menu bar on macOS, the tray on Windows and Linux.
_Avoid_: status item, menu bar icon

## Code

**command**: A request to the session, such as start, pause, or skip.

**event**: A fact that the session returns after a command, such as "step finished".

**port**: A trait in `core` that says what the app needs from outside.

**adapter**: The code that talks to one outside thing, such as Slack or the database.
_Avoid_: connector, provider

**controller**: The part of `app` that sends commands to the session and passes its events on.

**view model**: The plain values that the UI shows, made from the state of the session.
