//! One conversation with a connected treadmill: commands go out, and reports come back.

use super::log;
use super::protocol::{self, CONTROL, DATA, Event, STATUS};
use futures_util::{Stream, StreamExt};
use midmari_core::belt::{Command, Reason, Report, time_to_stop};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::{Instant, sleep, sleep_until, timeout};

/// Silence for this long while the belt moves counts as a lost connection.
const SILENCE: Duration = Duration::from_secs(2);
/// A still treadmill may say nothing. After this long, the app asks the system whether it is there.
const LOOK: Duration = Duration::from_secs(5);
const WRITE: Duration = Duration::from_secs(2);
const STOP_AGAIN: Duration = Duration::from_millis(1500);
const STILL: Duration = Duration::from_secs(1);

#[derive(Debug)]
pub enum Order {
    Send(Command),
    /// Tells when every order before it went out.
    Flush(std::sync::mpsc::Sender<()>),
    /// Stops a belt that the app moves, and ends the conversation.
    End,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum End {
    /// The app ended it. `stopped` says that the belt moved until then, and is still now.
    Asked { stopped: bool },
    /// Gone, and whether the belt moved at that moment.
    Lost { moving: bool },
}

/// The way to the treadmill: Bluetooth, or a fake one in a test.
pub trait Line {
    async fn write(&self, bytes: &[u8]) -> bool;
    async fn is_open(&self) -> bool;
}

/// What the conversation knows about the belt.
struct Belt {
    speed: f64,
    still_since: Option<Instant>,
    /// The app moved it.
    ours: bool,
    starting: bool,
    last_speed: f64,
}

impl Belt {
    fn may_move(&self) -> bool {
        self.speed > 0.0 || self.starting
    }

    /// A belt that counts down is at zero too, so its zero has to last for longer than the countdown.
    fn zero_lasts(&self) -> Duration {
        if self.starting { STILL * 6 } else { STILL }
    }
}

pub async fn talk(
    line: &impl Line,
    notes: &mut (impl Stream<Item = (u16, Vec<u8>)> + Unpin),
    orders: &mut UnboundedReceiver<Order>,
    tell: &impl Fn(Report),
) -> End {
    let mut belt = Belt {
        speed: 0.0,
        still_since: None,
        ours: false,
        starting: false,
        last_speed: 0.0,
    };
    let mut heard = Instant::now();
    loop {
        let moving = belt.may_move();
        let patience = if moving { SILENCE } else { LOOK };
        let gone = End::Lost { moving };
        tokio::select! {
            biased;
            order = orders.recv() => {
                let mut waiting = vec![order.unwrap_or(Order::End)];
                while let Ok(more) = orders.try_recv() {
                    waiting.push(more);
                }
                // A stop goes ahead of everything that waits.
                let stops = waiting.iter().rposition(|o| matches!(o, Order::Send(Command::Stop)));
                for (k, order) in waiting.into_iter().enumerate() {
                    match order {
                        Order::Send(_) if stops.is_some_and(|stop| k < stop) => {}
                        Order::Send(command) => {
                            if !send(line, command, &mut belt).await {
                                // A command can arrive without its answer, so a start counts here, and a stop does not.
                                let moving = moving || belt.may_move();
                                return End::Lost { moving };
                            }
                        }
                        Order::Flush(done) => {
                            let _ = done.send(());
                        }
                        Order::End => {
                            let mut stopped = false;
                            if belt.ours && belt.may_move() {
                                // The last report can be older than the last command.
                                let speed = belt.speed.max(belt.last_speed);
                                let longest = belt.zero_lasts() + Duration::from_secs_f64(time_to_stop(speed));
                                let last = timeout(longest, last_stop(line, notes, &mut belt));
                                stopped = last.await.unwrap_or(false);
                            }
                            return End::Asked { stopped };
                        }
                    }
                }
            }
            note = notes.next() => {
                let Some((from, bytes)) = note else {
                    return gone;
                };
                heard = Instant::now();
                // Without the speeds, which come twice a second.
                if from != DATA {
                    log::note(&format!("{from:04x} says {bytes:02x?} at {} km/h", belt.speed));
                }
                if let Some(report) = read(from, &bytes, &mut belt) {
                    tell(report);
                }
                if from == STATUS && protocol::event(&bytes) == Some(Event::LostControl)
                    && !line.write(protocol::ASK_CONTROL).await
                {
                    return gone;
                }
            }
            () = sleep_until(heard + patience) => {
                if moving || !line.is_open().await {
                    return gone;
                }
                heard = Instant::now();
            }
        }
    }
}

async fn send(line: &impl Line, command: Command, belt: &mut Belt) -> bool {
    match command {
        Command::Start => (belt.ours, belt.starting) = (true, true),
        Command::Speed(speed) => (belt.ours, belt.last_speed) = (true, speed),
        // Also when an earlier run of the app started it.
        Command::Stop => (belt.ours, belt.starting) = (true, false),
    }
    let bytes = protocol::bytes(command);
    let sent = timeout(WRITE, line.write(&bytes)).await.unwrap_or(false);
    log::note(&format!("sent {command:?} {bytes:02x?}, arrived: {sent}"));
    sent
}

fn read(from: u16, bytes: &[u8], belt: &mut Belt) -> Option<Report> {
    match from {
        DATA => {
            let (speed, meters) = protocol::data(bytes)?;
            belt.speed = speed;
            if speed > 0.0 {
                (belt.starting, belt.still_since) = (false, None);
            } else {
                belt.still_since.get_or_insert_with(Instant::now);
            }
            Some(Report::Moves { speed, meters })
        }
        CONTROL => {
            let (command, accepted) = protocol::answer(bytes)?;
            let command = match command {
                0x07 => Command::Start,
                0x02 => Command::Speed(belt.last_speed),
                0x08 => Command::Stop,
                _ => return None,
            };
            Some(Report::Answer { command, accepted })
        }
        STATUS => match protocol::event(bytes)? {
            Event::StoppedByHand => Some(Report::StoppedByHand),
            Event::SafetyKey => Some(Report::SafetyKey),
            Event::SpeedByHand(speed) => Some(Report::SpeedByHand(speed)),
            Event::LostControl => None,
        },
        _ => None,
    }
}

/// Sends the stop until the belt is still, for the moment when nothing else of the app is left. Says whether it is still.
async fn last_stop(
    line: &impl Line,
    notes: &mut (impl Stream<Item = (u16, Vec<u8>)> + Unpin),
    belt: &mut Belt,
) -> bool {
    belt.still_since = None;
    let still = belt.zero_lasts();
    loop {
        send(line, Command::Stop, belt).await;
        let again = sleep(STOP_AGAIN);
        tokio::pin!(again);
        loop {
            tokio::select! {
                () = &mut again => break,
                note = notes.next() => {
                    let Some((from, bytes)) = note else { return false };
                    read(from, &bytes, belt);
                    if belt.still_since.is_some_and(|since| since.elapsed() >= still) {
                        return true;
                    }
                }
            }
        }
    }
}

/// The report for a conversation that ended by itself.
pub fn lost() -> Report {
    Report::Gone(Reason::Lost)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
    use tokio_stream::wrappers::UnboundedReceiverStream;

    #[derive(Default)]
    struct Fake {
        written: RefCell<Vec<Vec<u8>>>,
        broken: Cell<bool>,
        closed: Cell<bool>,
    }

    impl Line for Fake {
        async fn write(&self, bytes: &[u8]) -> bool {
            self.written.borrow_mut().push(bytes.to_vec());
            !self.broken.get()
        }
        async fn is_open(&self) -> bool {
            !self.closed.get()
        }
    }

    type Notes = UnboundedSender<(u16, Vec<u8>)>;

    /// Runs a conversation beside a script, on a clock that jumps to the next event.
    fn play(
        line: &Fake,
        script: impl AsyncFnOnce(Notes, UnboundedSender<Order>),
    ) -> (End, Vec<Report>) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .start_paused(true)
            .build()
            .unwrap();
        runtime.block_on(async {
            let (notes, inbox) = unbounded_channel();
            let (orders, mut to_do) = unbounded_channel();
            let reports = RefCell::new(Vec::new());
            let mut stream = UnboundedReceiverStream::new(inbox);
            let tell = |r| reports.borrow_mut().push(r);
            let (keep, held) = (notes.clone(), orders.clone());
            let talk = talk(line, &mut stream, &mut to_do, &tell);
            let end = tokio::join!(talk, script(notes, orders)).0;
            drop((keep, held));
            (end, reports.into_inner())
        })
    }

    fn moves(speed: f64) -> (u16, Vec<u8>) {
        let [low, high] = ((speed * 100.0) as u16).to_le_bytes();
        (DATA, vec![0, 0, low, high])
    }

    #[test]
    fn silence_while_the_belt_moves_is_a_lost_connection() {
        let line = Fake::default();
        let (end, reports) = play(&line, async |notes, _| {
            notes.send(moves(3.0)).unwrap();
        });
        assert_eq!(end, End::Lost { moving: true });
        assert_eq!(reports.len(), 1);
    }

    #[test]
    fn a_start_without_any_data_is_a_lost_connection() {
        let line = Fake::default();
        let (end, _) = play(&line, async |_, orders| {
            orders.send(Order::Send(Command::Start)).unwrap();
        });
        assert_eq!(end, End::Lost { moving: true });
    }

    #[test]
    fn a_still_treadmill_may_say_nothing() {
        let line = Fake::default();
        let (end, _) = play(&line, async |notes, _| {
            notes.send(moves(0.0)).unwrap();
            sleep(Duration::from_secs(60)).await;
            line.closed.set(true);
        });
        assert_eq!(end, End::Lost { moving: false });
    }

    #[test]
    fn a_stop_goes_ahead_of_a_new_speed() {
        let line = Fake::default();
        play(&line, async |_, orders| {
            orders.send(Order::Send(Command::Start)).unwrap();
            orders.send(Order::Send(Command::Speed(3.0))).unwrap();
            orders.send(Order::Send(Command::Stop)).unwrap();
            orders.send(Order::End).unwrap();
        });
        assert_eq!(*line.written.borrow(), [[0x08, 0x01]]);
    }

    #[test]
    fn an_answer_names_its_command() {
        let line = Fake::default();
        let (_, reports) = play(&line, async |notes, orders| {
            orders.send(Order::Send(Command::Speed(4.5))).unwrap();
            sleep(Duration::from_millis(100)).await;
            notes.send((CONTROL, vec![0x80, 0x02, 0x04])).unwrap();
            sleep(Duration::from_millis(100)).await;
            orders.send(Order::End).unwrap();
        });
        let command = Command::Speed(4.5);
        let accepted = false;
        assert_eq!(reports, [Report::Answer { command, accepted }]);
    }

    #[test]
    fn a_write_that_fails_is_a_lost_connection() {
        let line = Fake::default();
        line.broken.set(true);
        let (end, _) = play(&line, async |_, orders| {
            orders.send(Order::Send(Command::Stop)).unwrap();
        });
        assert_eq!(end, End::Lost { moving: false });
    }

    #[test]
    fn a_start_without_an_answer_can_move_the_belt() {
        let line = Fake::default();
        line.broken.set(true);
        let (end, _) = play(&line, async |_, orders| {
            orders.send(Order::Send(Command::Start)).unwrap();
        });
        assert_eq!(end, End::Lost { moving: true });
    }

    #[test]
    fn a_stop_that_does_not_arrive_leaves_the_belt_moving() {
        let line = Fake::default();
        let (end, _) = play(&line, async |_, orders| {
            orders.send(Order::Send(Command::Start)).unwrap();
            sleep(Duration::from_millis(100)).await;
            line.broken.set(true);
            orders.send(Order::Send(Command::Stop)).unwrap();
        });
        assert_eq!(end, End::Lost { moving: true });
    }

    #[test]
    fn the_last_stop_repeats_until_the_belt_is_still() {
        let line = Fake::default();
        let (end, _) = play(&line, async |notes, orders| {
            orders.send(Order::Send(Command::Start)).unwrap();
            notes.send(moves(3.0)).unwrap();
            sleep(Duration::from_millis(500)).await;
            orders.send(Order::End).unwrap();
            for speed in [3.0, 3.0, 3.0, 2.0, 1.0, 0.0, 0.0, 0.0, 0.0] {
                sleep(Duration::from_millis(500)).await;
                let _ = notes.send(moves(speed));
            }
        });
        assert_eq!(end, End::Asked { stopped: true });
        let stops = line
            .written
            .borrow()
            .iter()
            .filter(|b| b[0] == 0x08)
            .count();
        assert_eq!(stops, 3);
    }

    /// How long the app waits for a belt with this speed that never stops.
    fn waits(speed: f64) -> Duration {
        let line = Fake::default();
        let took = Cell::new(Duration::ZERO);
        let (end, _) = play(&line, async |notes, orders| {
            orders.send(Order::Send(Command::Start)).unwrap();
            notes.send(moves(speed)).unwrap();
            sleep(Duration::from_millis(500)).await;
            let start = Instant::now();
            orders.send(Order::End).unwrap();
            while orders.send(Order::End).is_ok() && start.elapsed() < Duration::from_secs(60) {
                let _ = notes.send(moves(speed));
                let writes = line.written.borrow().len();
                sleep(Duration::from_millis(100)).await;
                if line.written.borrow().len() > writes {
                    took.set(start.elapsed());
                }
            }
        });
        assert_eq!(end, End::Asked { stopped: false });
        took.get()
    }

    #[test]
    fn a_faster_belt_gets_more_time_to_stop() {
        let (slow, fast) = (waits(1.0), waits(8.0));
        assert!(slow < Duration::from_secs(8), "{slow:?}");
        assert!(fast > Duration::from_secs(20), "{fast:?}");
        assert!(fast < Duration::from_secs(26), "{fast:?}");
    }

    #[test]
    fn a_belt_that_a_person_started_goes_on_when_the_app_ends() {
        let line = Fake::default();
        play(&line, async |notes, orders| {
            notes.send(moves(3.0)).unwrap();
            sleep(Duration::from_millis(500)).await;
            orders.send(Order::End).unwrap();
        });
        assert!(line.written.borrow().is_empty());
    }
}
