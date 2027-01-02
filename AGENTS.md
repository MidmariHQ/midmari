# Rules for agents

Midmari is an animated interval timer and day planner, in Rust and Slint. It runs on macOS, Linux, Windows, Android, and iPhone. macOS comes first, and Linux second.

Read these before a change:

- `CONTEXT.md`: the words to use
- `docs/architecture.md`: the modules, the patterns, and the performance targets
- `docs/features.md`: what the app does
- `docs/design.md`: how it looks and moves. `design/DESIGN.md` is the short guide, with the values
- `docs/adr/`: the decisions, and why

## Code

- Keep the direction of dependencies: `app` uses `adapters` and `core`, `adapters` uses `core`, and `core` uses neither.
- Keep `core` free of I/O, Slint, SQL, threads, and clocks. Pass the time in.
- Put each rule of the product in `core`. The UI shows values and sends clicks.
- Add a trait only when the app needs several implementations, or a test needs a fake.
- Put code for one operating system in its own file under `crates/adapters/src/platform/`.
- Ask what the system supports, such as a tray icon. Do not check the name of the system in the UI.
- Use a maintained library before you write your own. Check its license, and its behavior on macOS and Linux.
- Share a UI component on its second use. The theme and the ring are shared from the start.
- An outside failure, such as Slack being offline, never stops a session.

## Performance

- Draw only what changes, and draw nothing while the window is hidden.
- Never run network calls, calendar reads, or long queries on the UI thread.
- Measure against the targets in `docs/architecture.md` when a change draws, or runs all the time.

## Checks

Run this before you call a change done. It checks the format, the code, the tests, the dependencies, and their licenses:

```sh
make check
```

The same checks run before each commit, through pre-commit. Another hook checks the form of the commit subject. Never skip them.

GitHub runs `make check` on Linux for each pull request, and compiles the code for Windows. Once a week it runs on macOS, Linux, and Windows. See `docs/github.md`.

- Never skip a test or loosen a check to make it pass.
- For a visual change, run the app and look at it in each window size it affects.

## Secrets

Tokens live in the secret store of the system. Never write one to the database, the settings file, a log, or the repository.

## Writing

- Describe the app as it is. Leave out history, options that were tried, and who asked for what.
- A comment says why the code is this way.
- A choice that is costly to undo gets a record in `docs/adr/`.
- A commit subject has the form `type(scope): subject`, and the body says why. No line credits an AI.
- Commit or push only when the user asks.
- Update the docs in the same change as the behavior they describe.
