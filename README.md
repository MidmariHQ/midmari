# Midmari

Midmari (مضماري, "my track") is an interval timer, a focus timer, and a day planner in one app, for work, study, and training. Choose a routine and press Start. Midmari counts down each step, and a sound tells you when to focus and when to rest. It also shows which routine fits before your next meeting. It runs on macOS, Windows, Linux, Android, and iPhone.

## Why

Most timers do one thing: focus sessions, intervals, or a daily plan. Midmari does all three with one idea, the routine: timed steps, repeated for a number of rounds. The same app times your training, your work, and your study, and shows what fits before your next meeting.

One ring shows the current round, and a row of dots shows the rounds, so you see where you are at a glance.

## Start

You need [Rust](https://rustup.rs). From this folder, run:

```sh
make run
```

The timer window opens with the presets. Press Start.

On Linux, install the system libraries first: `scripts/libraries.sh` does it on Debian and Ubuntu. [Development](docs/development.md) lists the tools for each system, to check a change and to build for macOS, Windows, Linux, Android, and iPhone.

`make` alone lists every command.

## When to use it

- You do interval training, and need sounds and a timer you can read from across the room.
- You work or study in focus sessions, and want each rest to start automatically.
- Your day is full of meetings, and you want to make the most of your free time.
- You walk on a Bluetooth treadmill, and want its speed to follow your routine.

It is not a calendar, a project management tool, or an app and website blocker.

## License

Midmari is closed source, and all rights are [reserved](LICENSE). The fonts, the recordings, and the libraries have their own licenses. See [Third-party parts](THIRD-PARTY.md).

<a href="https://slint.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-dark.svg">
    <img alt="Made with Slint" src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-light.svg" height="80">
  </picture>
</a>

## Docs

| Document | What it answers |
|---|---|
| [Features](docs/features.md) | What does the app do? |
| [Design](docs/design.md) | How does it look and move? |
| [Architecture](docs/architecture.md) | How is it built? |
| [Development](docs/development.md) | Which tools does a build need? |
| [Treadmill](docs/treadmill.md) | How does it drive a treadmill? |
| [Release](docs/release.md) | How does it get to other computers? |
| [GitHub](docs/github.md) | How are the repositories set up? |
| [Sounds](docs/sounds.md) | Where can a new sound come from? |
| [Windows](docs/windows.md) and [phones](docs/phones.md) | What does the app need to run there? |
| Decisions, in `docs/adr/` | Why is it built this way? |
| [Word list](CONTEXT.md) | What does each term mean? |
