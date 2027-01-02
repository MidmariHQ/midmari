# Design

The app looks calm during focus and lively at the moments that matter. One ring carries the whole design.

## Style

- The dark theme is a night blue, with a soft glow behind the ring. The light theme keeps the same shapes, with white cards on a cream page.
- A card stands a little above the page: a faint light on its upper edge, and a soft shadow.
- One card on a screen may be colorful: flat berry, with one darker curve at its foot. It holds the most important thing on the screen: the summary of a routine, a message in My day, or the total in Stats. Its words are white, and so is the button of its first choice. On the dark theme, the page shows through it a little, so its color stays calm.
- Other content stands on flat cards, one for each topic, so a screen with a lot to read stays calm.
- The time is the largest thing on the screen. Its digits all have the same width, so they do not jump.
- The font is Ubuntu Sans. All its digits have the same width, so the words beside a number stand still while it changes.
- Colors, type sizes, and motion times are named values in the Slint theme. A component never holds its own. Spacing goes in steps of 2 pixels, and the round ends of a button or a chip follow its height.
- The name, the icon, the colors, and the artwork are our own or licensed.

## Colors

Each color has a job, named after its role in Material Design 3. The values are our own, and each theme has its own value for a role. See [decision 0034](adr/0034-plum-look.md).

| Role | Job |
|---|---|
| Primary | Focus: coral |
| Tertiary | Rest and walking: cream on the dark theme, plum on the light one |
| Secondary | Prepare: lilac |
| Error | A lost treadmill, and actions that delete data |
| Surface levels | The page, a card, and a dialog, each one level above the other: night blue on the dark theme, cream and white on the light one |
| Accent | The one colorful card of a screen: berry |

- Berry and coral stand out because the surfaces are quiet. The page, the cards, and the bar never take them.
- The time marker and the name of the step take the role of the current step. Start and Pause are always coral, like the first button of every screen.
- Words in a step color use the value that is readable on the page. The ring may use a brighter one.
- Each category has an icon in a tinted circle: amber for Training, violet for Work, green for Study. Each group of Settings has an icon in the same style. The tint stays in the icon, its circle, and the bar of its total in Stats. Other bars and rings keep the colors of focus and rest.
- A scene never changes a role. A surface behind the words keeps them readable.

## Controls

A control has the same shape, size, and states on every screen. It looks the same on every system. Menus and the names of shortcuts follow the system. See [decision 0008](adr/0008-system-controls.md).

- One filled button has the main action of a screen. Other actions are soft cards, so they look like buttons.
- An icon stands alone only when everyone knows it and its place says what it acts on: plus to add to the list under it, a cross to close, a trash can to delete, arrows to move, and play and stop for a sound. It is a circle of 36 pixels in a touch area of 44. A screen reader says the full action, such as "Add to my day".
- Every other action has a word: "Plan my day", "Export", "Suggest", "Connect", "Remove", and the end of each form. A word tells what the button does before the first press, and no icon says these as well.
- The action that starts something has both: a play sign and "Start", "Start now", or "Start again". An empty list has the plus sign and the word, because nothing around it explains the plus.
- The navigation has an icon and a word for each item, in one bar with round corners. It floats at the bottom of every screen, away from the edges of the window. In a list that scrolls, the last row can move up from behind it. Rows fade out at a bar that fills the width, so no part of one shows under it. A light in the color of the step falls on the open screen, with a mark at the edge of the bar.
- In a short window the bar is 56 pixels high and stands in the right half of every screen. The left half stays free down to its end. The hexagon is smaller and has no word. The names in the bar show together, or not at all when one of them does not fit.
- Start and Pause are a raised hexagon in the middle of the bar. While a session is open, it stays there on every screen, so you can pause from anywhere. With no session it shows only on the timer screen. In full screen, which has no bar, it is a wide button beside or under the ring.
- A screen that opens over another one has an arrow at the top left that goes back, beside its title. The Escape key and the Back button of Android do the same. Changes stay.
- A screen of the bar always opens at its start: at its top, with no entry, routine, or session open. A change that you made there stays. Stats keeps its range and its category.
- Back, Skip, 1 minute, and Stop are four equal tiles, each with an icon and a word.
- While a session is open, a lock stands beside the button for the theme. A window under 360 pixels of width has room for the lock only. On a locked screen, one wide tile with the words "Hold to unlock" takes the place of the four, and the bar and the buttons of the header go. The hexagon stays while the session runs, because it pauses. The tile fills with coral for the second that a person holds it. A key can hold it too, and a screen reader opens it with one action.
- Hover, press, focus, and disabled each look different. A ring in the color of the text marks the control that has the focus.
- A click anywhere on the row of a switch turns it on or off. A switch is coral when it is on.
- A text field and a drop-down list have the same box.
- A drop-down list is as tall as its choices. It scrolls only when it has more than 12.
- A control is at least 44 pixels high and wide to touch, and at least 40 pixels in a landscape window with a pointer.
- The speed of a step has a slider with minus and plus, from the minimum speed of the treadmill to the maximum speed you allow. It shows only while the treadmill switch of the routine is on.
- A short message at the bottom confirms a change, and offers Undo.
- The timer screen reads in one order: time, step, then speed and lap. Everything else is quieter.

## Languages

| Language | Font |
|---|---|
| Arabic | Noto Kufi Arabic for titles, and Noto Naskh Arabic for other text, with the Latin letters and digits of Noto Sans |
| Hindi | Noto Sans Devanagari |
| Chinese | Noto Sans SC |
| All others, and the countdown in every language | Ubuntu Sans |

- The digits are 0 to 9 in every language.
- A name on the bottom bar, on a tile, in a chart, or in a row of choices becomes smaller when it does not fit. So does a time in a card: the total time in the editor, the numbers of My day, and those of Stats. Other text wraps.
- On a narrow phone, the kind and the time of a step have a line each.
- Buttons at the end of a row go under its words when they would leave too little room beside them.

In Arabic, the app reads from the right:

- Menus, cards, lists, switches, sliders, charts, the timeline, the bottom bar, and the arrow back are mirrored. The settings come in from the left.
- The time, the ring, the lap track, and the scenes are the same in every language. So is the row of Back, Skip, 1 minute, and Stop, as on a music player.
- A routine is برنامج, and the list of them is البرامج.

## The ring

The ring shows the current round, and a row of dots under it shows the rounds. The number of rounds never changes the ring.

- Each step is one arc, as long as its share of the round.
- Finished time is bright, the time to come is dim, and a white dot marks the current moment.
- An arc has a minimum length, so a short step stays visible.
- There is a dot for each round, in every session of 2 to 24 rounds. More are too small to see, so only the words say the round.
- Three fine lines around the ring drift slowly while a session runs. They move less than 2 pixels a second, so 2 pictures a second look smooth. They have no meaning, so the mini window has none.
- The ring is the same component in every place: timer, mini window, full screen, and editor.

## The lap track

During a step with a speed, a small running track stands inside the ring, under the time. The ring shows the time, and the track shows the distance.

- One lap is 400 m, seen from above, as 40 marks. Each mark is 10 m.
- The marks light up counterclockwise from the end of the lower straight, and only when the belt moves. The mark you are on grows as you cover it.
- A lit mark has the color of the step in which you covered it. The other marks are quiet, like the rail of the ring.
- The meters of the lap stand inside the track. After 400 m, a new lap starts with every mark dark.
- The text over the track gives the speed and the number of the lap. The speed is the one that the treadmill reports.
- The text is centered, and stands still while its numbers change.
- Slower and faster are two round buttons beside the track. One press changes 0.1 km/h, and holding goes on. A button is dim when the speed cannot go further.
- A message in the place of the next step names the new speed, and says that it holds for this session. It stays for 6 seconds.
- A step without a speed has no lap track and no speed buttons. The mini window and the tray icon have neither.

## Hexa

Hexa is the character of the app, and of the website. Its head is the hexagon of the start button, and its eyes are the two bars of a pause sign. It wears a cream shirt, berry trousers, and cream shoes.

It stands in the ring over the time, and does what the person does.

| Pose | When | Movement |
|---|---|---|
| Waves | Before a session, in the time to get ready, in Welcome, in About, and on Stats before the first session | The arm swings, and the head goes with it |
| Works | Focus in a routine for work | The hands type behind a laptop, and the eyes glide along the text |
| Studies | Focus in a routine for study | The eyes follow two lines of a book, and a page turns |
| Trains | Focus in a routine for training | One dumbbell goes up while the other one comes down |
| Walks | A step with a speed | Steps, with the arms against the legs |
| Runs | A step with a speed of 7 km/h or more | Longer steps, with a moment in the air |
| Rests | Rest, and the list of tasks when it is empty | A cup goes up for a sip, and down |
| Cheers | The end of a session | A jump, while confetti falls |
| Scratches its head | When the history cannot be read | The hand moves at the head |

- Each movement belongs to its pose. The feet and the hips stay still when the legs have nothing to do. Only "cheers" jumps.
- Hexa stands still in a pause, on a computer that runs on its battery, with reduced motion, and in the row of About. When no session runs, it stops after 12 seconds.
- A ring under 230 pixels has no Hexa, because the digits need the room. Neither has one under 300 pixels with a lap track, the mini window, or the full screen.
- Hexa never stands in a warning.
- Its head and its arms are coral in every pose and in both themes.
- The words beside Hexa say everything, so a screen reader skips the drawing.
- `design/hexa/draw.mjs` draws every pose from its joints. [The design system](../design/README.md) has the raw files and samples.

## Motion

| Moment | Motion |
|---|---|
| Session starts | The ring draws itself |
| Focus and rest | The dot glides with a soft trail, the glow breathes slowly, and the fine lines drift |
| Last 3 seconds of a step | The digits pulse on 3, 2, 1 |
| Step changes | Color and glow fade to the next step, and its name shows for a moment |
| A walk starts or ends | The scene fades to the next one, and the lap track appears or leaves |
| A lap ends | Every mark goes dark, and the number of the lap goes up |
| Session finishes | The ring closes with a burst of light |
| Window becomes the mini window | The ring shrinks into place |
| Settings open or close | The panel slides at the right side |
| A page of the settings opens or closes | The page slides over the one before it, which moves a little to the left |
| Today shows or hides | The panel slides at the right side. In a landscape window, the ring moves to the middle of the space that is left |
| The Start button comes or goes | It rises out of the bar while the items make room, or sinks back into it |
| Start or Pause | The play sign turns into the two bars of pause, and back |
| Another screen opens | The light in the bar slides to its item, and the icons change color |
| Stats open | The bars grow |
| Session finished opens | The goal ring fills |
| A first routine is chosen | Its ring draws itself |
| Hexa shows | It moves in its pose, 20 pictures a second |

Big motion belongs to the start, the change of a step, and the finish. Focus stays quiet.

With reduced motion, nothing moves, and each change shows at once. It follows the system setting, and the user can turn it on in the app.

## Scenes

A scene is a still picture, a movement over it, such as rain or falling snow, and an ambient sound. Every movement works on every picture. The table shows the scenes of the app as they come. A layer in the color of the page sits behind the digits, so they stay readable. The plain glow is the default.

| Scene | Dark mode | Light mode | What moves | Sound |
| --- | --- | --- | --- | --- |
| Rainy room | A window over a street at night | The same street by day | Drops run down the glass | Rain on a window, with thunder |
| Snowy blossoms | Snow on cherry trees in bloom, a red bridge, and a temple under the moon | The same view by day | Snowflakes and pink petals fall | A cold, even wind |
| Autumn forest | A path between red and gold trees, with fog and a lamp | The same path in the morning | Leaves fall and turn | Birds, and wind in leaves |
| Lantern night | An old town on a river, with strings of lanterns | The same town by day | Paper lanterns rise | A river at night |
| Desert stars | Dunes and a small camp under the Milky Way | The dunes under a warm sun | Stars twinkle, and sand drifts | Low wind |
| Night train | Villages and mountains from a train | The same view by day | The near view slides past | Inside an old train |
| Under the sea | A reef with glowing jellyfish | The reef under rays of the sun | Bubbles rise, and fish cross | Deep water |
| Quiet beach | A beach between palms, with the moon and its path on the sea | The beach under a low sun, with a sailboat | Waves run up the sand and pull back, crests come in, and stars twinkle at night | Waves on a beach |
| Northern lights | A frozen lake and a cabin under green lights | A pale winter day | The lights wave at night, and light snow falls by day | A howling polar wind |
| Evening hills | Quiet hills under a wide sky | The hills in the morning | A few fireflies | None |
| Ramadan night | A grand mosque with lit windows, dark gardens, and a gold moon | The same mosque in golden mist, with green gardens and a few birds | Lanterns of brass and colored glass swing on chains, and stars twinkle at night | A calm nasheed |

- The menu and the settings have the same list of scenes, in the same order.
- Each scene fills the whole window. It goes on under the ring and takes the color of the page slowly towards the bottom. The controls stand on cards there, and the line about the next step on a soft ground of its own.
- A painted scene has one picture for portrait and one for landscape. The middle of the picture stands under the ring, and its ground meets the lower edge of the ring.
- The evening hills have no track of their own, so the lap track is the only one.
- Each preset has its own scene. In your own routines, a step with a speed uses the evening hills until you choose another scene for it.
- The list of scenes starts with "Same as routine". Another choice there replaces the scene in every step of the presets.
- The picture is painted once for each size and theme. Only a few parts move. The train and the northern lights have one long picture with ends that meet. It slides over the still one.
- The moving parts are drawn 20 times a second.
- Moving parts stay away from words and controls. The chains of the Ramadan lanterns start under the title, and the lanterns hang between the bars and panels at the sides.
- The scene moves and sounds only while a session runs. A pause stops every moving part. With reduced motion, the picture is still.
- A change of scene is a fade of 1.6 seconds. With reduced motion, the next scene shows at once. A change during a fade waits until the fade is over. Then the old scene is unloaded, so only one scene uses memory and CPU time.
- The sound of a scene fades in and out over a few seconds.
- The mini window has no scene.
- A picture that a person adds fills the window and keeps its shape, so its edges can be cut off. It gets the same calm ground as a painted scene.
- The near view of the train and the waves of the northern lights belong to their pictures. Another movement comes on top of them. "None" stops them too.
- Sand, stars, and fireflies are darker or more golden in the light theme, so they show on a pale picture.
- The page of all scenes shows small pictures side by side, two or more in a row. The last place adds a new scene. A click opens a page for one scene. At its top the picture moves as it does in the timer, and a scene with its own light mode picture shows that one beside it. With reduced motion, the picture is still.
- The sounds that a person adds are a list of rows, each with "Play" and "Remove". "Remove" asks in the same row. The last row adds a sound.

| Preset | Scene |
| --- | --- |
| Training | Rainy room |
| Pomodoro | Rainy room for focus, lantern night for rest |
| Study and recall | Snowy blossoms |
| Wall sit | Desert stars |
| Stretching | Quiet beach |
| Lunges | Northern lights |
| Work and walk | Night train for work, evening hills for the walk |
| Interval walk | Autumn forest |

## Today

- In a large landscape window, a button beside the one for the settings shows and hides today. It is hidden at first, and the app keeps the choice. Today slides in as a side panel like the one in Stats: it goes from top to bottom at the right edge, with straight edges and a thin line at its side. The scene ends at the panel, and the ring moves to the middle of the space that is left.
- While today is hidden, a dot on the button says that the session runs into a meeting.
- In a tall portrait window, the same button opens today over the screen, as the settings do: the screen turns darker, and the arrow, Escape, and a click beside the panel close it. The ring keeps the whole width.
- Every block has its true start and length.
- A meeting that the session runs into is an outline over the session. The time that they share is darker, and the name of the session ends before the meeting.

## Screens

The main navigation has four items: Timer, My day, Routines, and Stats. Settings opens from an icon, over the screen that is open.

| Screen | Contents |
|---|---|
| Welcome | Choice of a category, then a first routine |
| Timer | Ring, time, step, round, next step, lap track, controls |
| Session finished | Summary, note, start again, take a rest |
| Routines | List by category, presets |
| Routine editor | Treadmill switch, steps with their speed and scene, rounds, sounds, focus actions, live ring |
| My day | Timeline, suggestions, tasks |
| Stats | Totals, goals, streaks, history |
| Settings | The groups listed in [Features](features.md#settings) |

Small [dialogs](#dialogs) cover the questions that cannot wait. A routine that runs into a meeting shows a message in its screen.

Each form stands on flat cards: rows that belong together share one. When a row is too narrow for its name and its control, the control goes under the name.

Each screen also has a design for no data, loading, an error, and a missing permission, where these can happen.

### My day

My day is a list, from the first entry to the last. Each entry is a row: its start and its end, a slim bar, and its name with its length. The bar of a planned routine shows its steps in the colors of the ring, the bar of a meeting is violet, and a suggestion is paler. A longer entry has a slightly taller row, so a full day still fits on a small screen.

- The same dot of light as on the ring marks the time now: on the bar of what runs, or on a line of its own between two rows.
- The times and the bar of a routine are its handle: drag them to move the routine in steps of 5 minutes. The times follow the drag. The detail offers the same move from the keyboard.
- "Plan my day" lights up every suggestion. One button accepts them all.
- The colorful card shows one message at a time, the most urgent first: a meeting that moved, a routine that runs into a meeting, then a problem with a calendar.
- With no message, three small cards take its place: what comes next, the time planned, and the focus so far against the daily goal. A short landscape window leaves them out.
- Each task is a card, with the icon of its category and the time spent. The tasks are beside the timeline in a wide window. A narrow one shows the timeline or the tasks.
- A meeting that a routine runs into has a tinted row.
- The detail takes the place of the tasks in a wide window, and covers the timeline in a narrow one. In a short landscape window, a message goes above the tasks and the detail. The first task then follows at once, and the line for a new task comes last.
- A meeting that starts soon shows its reminder over every screen, in the card that the treadmill uses for its warning.
- Without calendar access, routines, tasks, and meetings added by hand still work.
- After each change in the timeline, a message offers Undo. The detail changes at once, and shows the values that you can set back.

### Stats

Stats covers the last 7 or 30 days, and can go back in time. It counts back from today, so a new week does not start with an empty screen.

- Focus is coral, as in the ring. A category has an icon, a filter, and a total, and the bar of the total has the color of the icon.
- The colorful card has the total and the comparison with the days before. The chart follows, then three small cards: the average of the days with a session, the number of sessions, and the distance walked. With no walk, the third one shows the best day.
- Each day is one bar. A short line over the bar shows the daily goal, on the days that count for it.
- Each goal is a ring that fills, with its streak, and the icon of its category in the middle. A day or a week that is still open never breaks a streak.
- The history has one card for each day, with its sessions and a total, and holds the exact numbers behind the bars. A walk also shows its distance, and its average speed in the detail. A session that stopped early shows its missed steps dim.
- The plus over the history opens the form of a past session. It starts with the routine that ran last, today, half an hour that ends now. When there is no session yet, the empty screen has the same button.
- A click on a bar shows only that day in the history.
- When the history takes longer than a third of a second to read, gray shapes stand where the numbers will be.

### Settings

Settings is a panel at the right side of the window, with straight edges and a thin line, like Today. It slides in over the screen that is open, and that screen turns darker. The arrow, Escape, and a click beside the panel close it. The session goes on under it.

The panel is one page of groups, and each group has its own card. The scenes and the page of one scene open in the same panel, and the arrow goes back one page. On the page of one scene, only its preview moves, and the scene behind the panel stands still. While the panel is open, Tab stays in it, and the keys of the timer do nothing.

- A setting that has a second switch elsewhere, such as the one that keeps the screen awake, is the same value in both places.
- A row that needs a permission has one button: connect, or open the settings of the system.
- The scenes are a row of small pictures. A click chooses the scene for presets and new routines, and the chosen one has a frame and a mark. "All scenes" opens the page where a person changes them.
- About is one row at the end, with Hexa and the version. It opens a page of its own, which slides in like the page of the scenes. There a person reads what the name means and what the app is for, in plain and friendly words, and the logo of Slint stands at the bottom at its smallest size.
- An account that does not answer says so in its row, with a button to try again.
- The default treadmill has one row with its name, its state, and its speeds. A button beside it opens the page of all treadmills, which slides in as the scenes do. The page lists yours, each with "Connected", "Nearby", or "Not connected". Under them are the nearby treadmills that are new. The search begins by itself, with a small spinner beside the title. When it ends, a button in the place of the spinner searches again. Each treadmill has a page of its own: its connection with a "Test" button, the default, its name, the slider for its maximum speed, and a button that removes it after a question.

### The question before a walk

- It lies over the whole window, and the screen under it waits. It says which routine moves the belt.
- It has the same list as the page of the treadmills, with a round mark in place of the arrow. The default has the mark. The nearby treadmills stand under it.
- "Use this treadmill" is the coral button. "Walk without a treadmill" and "Cancel" stand beside it. Without a treadmill in the list, the walk without one is the coral button.
- While the belt moves, only its own treadmill can be used, and a line says why.
- When Bluetooth waits for you, the nearby treadmills give way to one line that says why, with one button: "Continue" before the question of the system, or "Open settings". This is then the only coral button. The spinner comes back by itself when Bluetooth works.
- A session that runs goes on until the person answers. "Cancel" and Escape change nothing.
- A problem of the belt shows over this question.

### Welcome

Welcome is one screen. A category shows its presets, and a choice of preset draws its ring. One button starts it, and another opens the app without a start. It asks for no account and no permission. It shows once, and again after a person deletes all data. A start from anywhere, such as the menu or the tray icon, ends it.

### Session finished

The timer screen stays, with its ring complete. The ring shows how long the session ran, and under it the part that was focus. The summary takes the place of the controls: the next entry of the day, the goal, the task, and a line for a note. In a window with little height, the goal and the task leave their room to the ring and the title. The line for the note always stays. The mini window and the full screen show no goal, task, or note.

### Dialogs

Before a walk that begins by itself, a notice counts down from 10 over every screen, with the speed and one large "Not yet" button. While the treadmill counts down, the same card says "Treadmill starting", without a number. It also shows in the mini window.

A problem with the treadmill shows as one message over every screen, also in the mini window. The [table of failures](treadmill.md#failures) lists them.

- The message has a sign in the color for errors, what happened, and what to do. When the belt may still move, the first line says to press stop on the treadmill.
- While the app cannot stop the belt, Resume is dim and does nothing. The message stays when you stop the session or open another screen.
- After the connection returns, the message says that the belt is still, and offers Resume.
- While the app connects, the message has a neutral color and a spinner, because nothing is wrong. It names the treadmill, and offers "Continue without it".
- When Bluetooth is off, not allowed, or not asked for yet, the button that helps stands before "Continue without it".
- When the treadmill is not found or in use, "Try again" and "Continue without it" stand beside each other.
- A message opens the window when only the tray icon is visible.

One small dialog serves the questions that cannot wait: resume after sleep, recover a session, and delete all data. The ring in the dialog shows how far the session was. The safe answer has the focus. Escape changes nothing, so a session stays paused. In the mini window the session waits as paused, without a dialog.

## Sizes

The layout follows the size and the shape of the window, not the device. The app works in portrait and in landscape, and turning a screen changes the layout while the session goes on.

| Window | Timer screen | Routines screen | My day | Stats |
|---|---|---|---|---|
| Portrait, small | Ring, then controls, then the navigation bar | The list, or the editor | The timeline, or the tasks | One column: chart, goals, history |
| Portrait, tall | Ring, controls, and the navigation bar, with today's timeline in a panel over them while it is open | List beside editor | Timeline beside tasks | Chart beside goals and history |
| Landscape, short | Ring, with the controls and the navigation bar on the right | List beside editor, with Save and Start at the top | Timeline beside tasks, with messages over the tasks | Chart beside goals and history |
| Landscape, large | Ring, controls, and the navigation bar, beside a side panel with today's timeline while it is shown | List, editor, and a large ring | Timeline beside tasks | Chart beside goals and history |
| Full screen | Scene, ring, and time readable from 3 meters | None | None | None |
| Mini window | Ring, time, pause, skip | None | None | None |

The menu "Size" sets the window to one of five shapes: portrait small and tall, landscape short and large, and the mini window. It also has the full screen. Only macOS shows the menu, at the top of the screen. On Windows and Linux, a person drags the window to a size, opens the mini window from the tray icon, and presses F11 for the full screen.

A window is short up to 540 pixels of height. It is tall from 640 by 900 pixels, and large from 820 pixels of width. A landscape window between short and large looks like the large one, without today.

The settings panel is 420 pixels wide. Under 520 pixels it fills the window. The mini window closes it. Welcome puts the ring above the choices in portrait, and beside them in landscape.

The header of the timer screen has a button for the light and the dark theme while no session is open. It shows a sun in the dark theme and a moon in the light one. While the theme is System, the button follows the system. A click fixes the theme to the other one, until a person picks System again in the settings.

### Lasting notification

One design on both phones, so a session looks the same on the lock screen of each. It borrows from the timer screen: the countdown first, then the step, then the rest.

- The countdown is the largest thing and stands in the center. The round and its dots stand under it, as on the timer screen. The step is at the start, and the next step at the end. The icon stands beside them, and Midmari with the name of the routine over them.
- The line is the ring made straight: the steps of the current round, each with round ends and a small gap to the next. What is over has the color of its step, and the rest is gray, so the end of the color is the time.
- Stop, pause, and skip are three round icons. Pause is coral and in the middle, and turns into a play sign in a pause. A screen reader says the words.
- The card is see-through, so the picture of the lock screen shows through it. On an iPhone it is the dark page, 80 percent solid in both themes. With less, the small words are hard to read on a white picture.
- On Android the card is the see-through one of the system, with no second card in it. It is light or dark with the phone, and so are the colors of the words.
- The line and the buttons run from left to right in every language. The words are mirrored for Arabic.
- Android closes a card until a person opens it, and an app cannot change that. So the closed one also has the step, the countdown, the line, and the three buttons. Only the round and the next step need the open one.

### Tray icon

The tray icon is a small ring in one color, so its shape tells the state: focus fills the ring, rest empties it, and a pause shows two bars. The time left stands beside it as text where the system allows it: whole minutes, and "< 1 min" in the last minute of a step.

The system draws the menu. The first row always shows the step and the time left, so nothing is lost without the text.

| State | Menu |
|---|---|
| Session runs | Pause, skip, add 1 minute, stop |
| No session | The next planned routine, then start the current routine or one of three others |
| Always | Open the app, mini window, keep the screen awake, settings, quit |

The planned routine has its time, such as "Start Pomodoro, 14:45".

The mini window offers pause and skip, because some Linux desktops show no tray icon. The rest is in the window of the usual size.

## Accessibility

- Color never carries meaning alone: the name of the step is always shown.
- Text has a contrast of at least 4.5 to 1. The part of a control that shows its state has at least 3 to 1.
- Every action works from the keyboard, with a visible focus outline.
- Screen readers get the name and value of every control. Two buttons on one screen never have the same name.
- Slint limits two things: a screen reader can leave an open dialog for the screen behind it, and TalkBack gets nothing on Android.
