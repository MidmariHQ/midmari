# Treadmill

A step can set the speed of a treadmill. This page says what the app sends, what it reads, and what it does at a failure. The rules for safety are in [Features](features.md#treadmill), and the choice of the standard is in [decision 0006](adr/0006-treadmill.md).

## Commands

The app writes a command to the control point, characteristic `2AD9` of service `1826`. The treadmill answers with `80`, the command, and a result, where `01` is success. Bytes are in hexadecimal.

| Command | Bytes | Use in the app |
|---|---|---|
| Request control | `00` | Once after each connection, before any other command |
| Set speed | `02`, then the speed in 0.01 km/h, low byte first | On the way to the speed of a step, and when you change the speed |
| Start or resume | `07` | When you press start or resume, and at a step with a speed while the belt is still |
| Stop | `08 01` | At a step without a speed, and on pause, wait, stop, finish, sleep, and quit. On a phone, also when a person swipes the app away, or when the phone does not let it run |
| Pause | `08 02` | Not used: a stop is safe on every treadmill |
| Reset | `01` | Not used |

The standard also has commands for incline, resistance, power, heart rate, and targets such as distance. A treadmill lists the ones it accepts in characteristic `2ACC`. The app sends only the commands in the table.

A treadmill can jump to a new speed in less than a second. So the app goes there in steps of 0.3 km/h, four in a second: from 1 to 4 km/h in about 3 seconds. The last step is smaller when it has to be, so the belt comes to exactly the speed that you chose and never passes it. This holds at a start and at each new step, for a faster and for a slower belt. A stop goes out at once. When the treadmill refuses a speed on the way, the app sends the speed of the step.

While you hold a speed button, the app sends only the newest speed, after the treadmill has answered the one before. A stop goes ahead of a new speed.

3.0 km/h is 300 in units of 0.01 km/h, so the command is `02 2C 01`.

## Data

| Characteristic | Gives | When |
|---|---|---|
| `2ACC` | What the treadmill measures and accepts | Read once after the connection |
| `2AD4` | Minimum speed, maximum speed, and the smallest change | Read once after the connection |
| `2ACD` | Speed, distance, energy, and elapsed time | Sent by the treadmill, about twice a second |
| `2AD3` | Idle, countdown, moving, or slowing down | Sent at each change |
| `2ADA` | Started or stopped, and by whom | Sent at each change |

The first two bytes of `2ACD` say which values follow, so the adapter reads the flags first and never assumes a fixed layout. Distance and time go back to zero when the belt stops, so the app adds up the distance of a session itself.

## States

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="diagrams/belt-states-dark.svg">
  <img alt="The states of the belt" src="diagrams/belt-states.svg">
</picture>

- A start takes a few seconds, because the treadmill counts down. The first step begins when the speed is over zero.
- A stop takes a few seconds, because the belt slows down. Zero must last before the app says that the belt stopped.
- A stop is allowed in every state, also during the countdown.
- Every way to quit stops the belt: the menu, the tray, the Dock, a logout, and a terminal. The app ends when zero lasts. The time that the app waits depends on the speed: `time_to_stop` in `core` counts with a belt that loses 0.4 km/h each second, and a real one loses 0.5.
- A forced quit or a crash cannot send a stop, and the belt goes on. The safety key and the stop button of the treadmill are for those. The file `moving-belt` beside the log is there from before each start until the belt is still. When the app finds it at its next start, it looks for that treadmill until it is there, and stops the belt before a walk can begin.
- At a step with a speed, the app starts a still belt at once, so the countdown of the treadmill is the only wait. A treadmill without a countdown moves at once, at its minimum speed. A notice shows in the last 10 seconds of the step before.
- After "Not yet", a connection that was lost while the belt moved, sleep, a restart, or a stop on the treadmill, the belt waits for a start from you.

## Failures

| What happens | What the app does |
|---|---|
| You press start or resume while the app connects | The session waits for the treadmill, and then the belt starts. A calm card says "Connecting to", with the name of the treadmill |
| The treadmill is not found | Offers to try again, or to run the routine as a plain timer |
| The app never asked for Bluetooth | Says why it needs Bluetooth. "Continue" brings the question of the system. This happens at the first search or the first walk, never when the app opens |
| Bluetooth is not allowed | Offers to open the settings of the system, or to run the routine as a plain timer |
| Bluetooth is off | Says so, and offers the Bluetooth settings where the system has a page for them. When Bluetooth is on again, the search and the connection go on by themselves. The belt still waits for a press on start |
| Bluetooth goes off while the belt moves | Pauses the session, and says that Bluetooth is off and to press stop on the treadmill. When Bluetooth is on again, the app connects and sends a stop |
| Bluetooth is on, but fails | Says that Bluetooth does not work now, and offers to try again. The reason is in the log |
| Another app holds the connection | Says so, and names the likely cause |
| A start is refused, or the belt does not move within 12 seconds | Sends a stop, and keeps the session ready |
| A speed is refused | Keeps the speed it has until the next step, and shows a warning |
| The belt gets no slower after a stop | Sends the stop again until the belt is still, and warns after about 5 seconds. A belt that slows down gets no warning for 30 seconds, because a fast one needs more than 12 |
| Another phone stopped the belt just before the app connected | Goes on with the start. The treadmill repeats that stop for up to 3 seconds, and it is not a stop by you |
| No data for 2 seconds while the belt moves | Treats the connection as lost |
| The connection is lost while the belt moves | Pauses the session, warns over every screen, connects again, and then sends a stop. Resume works only after that, or after you say that the belt is still |
| The app ended while the belt moved | At the next start, says that the belt can still move, connects, and sends a stop. No walk starts before the belt is still, or before you say that it is |
| The connection is lost while the belt is still | Goes on, and looks for the treadmill again until it is back or the session does not run. A walk that begins before that waits for you |
| The treadmill is back, but does not say whether the belt moves | Shows no notice and sends no start. After 10 seconds, the walk waits for you |
| The belt moves within 20 seconds after a start that the app took back | Sends a stop, and the session stays paused |
| You change the speed on the treadmill | Uses your speed for this step, and for the same step in later rounds |
| You stop the belt during a walk, or pull the safety key | Pauses the session, and waits for you to resume in the app or start the belt on the treadmill |
| The treadmill says that a person stopped it, while the app stops the belt or the belt is still | Follows the session, because a treadmill can call each stop of the app one by a person, several times. During a countdown and at the start of a walk, this holds for 3 seconds after the last stop of the app |
| The speed goes over your maximum speed | Sends a stop |
| You lower the maximum speed during a faster walk | Slows the belt down, and the walk goes on. When the belt stays too fast, sends a stop |

## The log

The app writes what it sends, what the treadmill answers, and each change of the belt to `treadmill.log`, beside the database. Each change says why the belt moves or stands still, so the file answers why a start did not go out. It holds no names and no routines. It stays on your computer, and begins again after 1 MB.

## Limits

- The standard channel has no word for a safety key that is out. It can only say "idle".
- The speed on the screen is the one that the treadmill reports.
