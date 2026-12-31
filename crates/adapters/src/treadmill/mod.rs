//! The connection to a treadmill over Bluetooth. One thread owns it, so two commands never meet.

pub mod log;
mod marker;
mod protocol;
mod radio;
mod talk;

pub use marker::Marker;

use btleplug::api::{Central, Characteristic, Peripheral as _, ScanFilter, WriteType};
use btleplug::platform::{Adapter, Peripheral};
use futures_util::StreamExt;
use midmari_core::belt::{Command, Reason, Report};
use radio::{Radio, wait_for_radio};
use std::cell::RefCell;
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;
use talk::{End, Line, Order, talk};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::time::{Instant, sleep, timeout};
use uuid::Uuid;

const SEARCH: Duration = Duration::from_secs(20);
const CONNECT: Duration = Duration::from_secs(10);
const PAUSE: Duration = Duration::from_secs(1);

/// A treadmill that was found. The ID is only valid on this computer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Device {
    pub id: String,
    pub name: String,
}

/// What the thread of the treadmill tells.
#[derive(Clone, PartialEq, Debug)]
pub enum News {
    Found(Device),
    /// The search is over. The app found each device before.
    Searched(Result<(), Reason>),
    Report(Report),
    /// Bluetooth does not work until the person does something. The search or the connection waits for it.
    Blocked(Reason),
    /// Bluetooth works now, so the search or the connection goes on.
    Unblocked,
}

/// The search for treadmills, or the connection to one. Dropping it stops a belt that the app moves,
/// and ends the connection, but does not wait for it. An end can take seconds, and the window would stand still.
pub struct Treadmill {
    orders: UnboundedSender<Order>,
    /// It says at its end whether it stopped a belt that moved.
    worker: Option<JoinHandle<bool>>,
}

/// The threads that end now. The next connection waits for them, because the end of an old one would also cut the new one.
static ENDS: Mutex<Vec<JoinHandle<bool>>> = Mutex::new(Vec::new());

fn ending() -> Vec<JoinHandle<bool>> {
    std::mem::take(&mut ENDS.lock().unwrap_or_else(PoisonError::into_inner))
}

impl Treadmill {
    /// Looks for treadmills for a while. The system asks for its permission the first time.
    pub fn search(tell: impl Fn(News) + Send + 'static) -> Self {
        Self::start(Vec::new(), async move |orders| {
            search(orders, tell).await;
            false
        })
    }

    /// Connects, and stays connected. `tell` runs on the thread of the treadmill.
    pub fn connect(id: String, tell: impl Fn(News) + Send + 'static) -> Self {
        Self::start(ending(), move |orders| stay(id, false, orders, tell))
    }

    /// Connects to a treadmill whose belt can still move from an earlier run of the app. It never gives up.
    pub fn find_again(id: String, tell: impl Fn(News) + Send + 'static) -> Self {
        Self::start(ending(), move |orders| stay(id, true, orders, tell))
    }

    fn start<F: Future<Output = bool>>(
        before: Vec<JoinHandle<bool>>,
        work: impl FnOnce(UnboundedReceiver<Order>) -> F + Send + 'static,
    ) -> Self {
        let (orders, inbox) = unbounded_channel();
        let worker = std::thread::spawn(move || {
            for before in before {
                let _ = before.join();
            }
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            match runtime {
                Ok(runtime) => runtime.block_on(work(inbox)),
                Err(e) => {
                    eprintln!("The treadmill has no thread: {e}");
                    false
                }
            }
        });
        Self {
            orders,
            worker: Some(worker),
        }
    }

    pub fn send(&self, command: Command) {
        let _ = self.orders.send(Order::Send(command));
    }

    /// Ends the connection, and waits for its end. Says whether the belt moved until now, and is still.
    pub fn close(mut self) -> bool {
        let _ = self.orders.send(Order::End);
        let worker = self.worker.take();
        worker.is_some_and(|w| w.join().unwrap_or(false))
    }

    /// Waits until the commands so far are with the treadmill, such as before the computer sleeps.
    pub fn flush(&self, longest: Duration) {
        let (done, wait) = mpsc::channel();
        if self.orders.send(Order::Flush(done)).is_ok() {
            let _ = wait.recv_timeout(longest);
        }
    }
}

impl Drop for Treadmill {
    fn drop(&mut self) {
        let _ = self.orders.send(Order::End);
        let mut ends = ENDS.lock().unwrap_or_else(PoisonError::into_inner);
        ends.retain(|end| !end.is_finished());
        ends.extend(self.worker.take());
    }
}

fn uuid(short: u16) -> Uuid {
    btleplug::api::bleuuid::uuid_from_u16(short)
}

fn reason(error: &btleplug::Error) -> Reason {
    match error {
        btleplug::Error::PermissionDenied => Reason::NotAllowed,
        btleplug::Error::DeviceNotFound
        | btleplug::Error::NotConnected
        | btleplug::Error::TimedOut(_) => Reason::NotFound,
        // "Not found" would send the person to a treadmill that has no problem.
        _ => {
            log::note(&format!("Bluetooth failed: {error:?}"));
            Reason::Failed
        }
    }
}

/// Waits until the app can use Bluetooth, and gives its radio. A search that begins before finds nothing, and does
/// not say so.
async fn adapter(tell: &impl Fn(News)) -> Result<Adapter, btleplug::Error> {
    let mut mine = None;
    wait_for_radio(async || radio::look(&mut mine).await, tell).await?;
    mine.ok_or(btleplug::Error::NoAdapterAvailable)
}

/// The radio that searches now. On some systems it goes on until the app stops it, also when nobody waits for it.
type Searching = RefCell<Option<Adapter>>;

async fn stop(searching: &Searching) -> Result<(), btleplug::Error> {
    match searching.take() {
        Some(adapter) => adapter.stop_scan().await,
        None => Ok(()),
    }
}

/// Tells each treadmill that answers, until `found` says that it is enough, or the time is over.
async fn scan(
    adapter: &Adapter,
    searching: &Searching,
    longest: Duration,
    mut found: impl FnMut(Device, Peripheral) -> bool,
) -> Result<(), btleplug::Error> {
    let services = vec![uuid(protocol::SERVICE)];
    // A treadmill of an earlier search can be off by now. On Android a connection shares this list, and would be lost with it.
    if !Connected::is_there() {
        let _ = adapter.clear_peripherals().await;
    }
    searching.replace(Some(adapter.clone()));
    adapter.start_scan(ScanFilter { services }).await?;
    let end = Instant::now() + longest;
    'look: while Instant::now() < end {
        sleep(PAUSE).await;
        for peripheral in adapter.peripherals().await? {
            let Some(about) = peripheral.properties().await? else {
                continue;
            };
            let device = Device {
                id: peripheral.id().to_string(),
                name: about.local_name.unwrap_or_else(|| "Treadmill".into()),
            };
            if about.services.contains(&uuid(protocol::SERVICE)) && found(device, peripheral) {
                break 'look;
            }
        }
    }
    stop(searching).await
}

async fn search(mut orders: UnboundedReceiver<Order>, tell: impl Fn(News)) {
    let searching = Searching::default();
    let work = async {
        let mut told = Vec::new();
        loop {
            let adapter = adapter(&tell).await?;
            let done = scan(&adapter, &searching, SEARCH, |device, _| {
                if !told.contains(&device) {
                    told.push(device.clone());
                    tell(News::Found(device));
                }
                false
            });
            let done = done.await;
            // Someone can switch it off in the middle. Then the search begins again when it is on.
            if radio::look(&mut Some(adapter)).await? != Radio::Off {
                return done;
            }
        }
    };
    tokio::select! {
        result = work => tell(News::Searched(result.map_err(|e| reason(&e)))),
        _ = ended(&mut orders) => {}
    }
    // The person left the page, or the search failed in the middle.
    let _ = timeout(PAUSE, stop(&searching)).await;
}

/// Waits for the end, while there is no treadmill that could take a command.
async fn ended(orders: &mut UnboundedReceiver<Order>) {
    while let Some(order) = orders.recv().await {
        match order {
            Order::Send(_) => {}
            Order::Flush(done) => {
                let _ = done.send(());
            }
            Order::End => return,
        }
    }
}

/// Works until the end is asked for.
async fn unless_ended<T>(
    orders: &mut UnboundedReceiver<Order>,
    work: impl Future<Output = T>,
) -> Option<T> {
    tokio::select! {
        done = work => Some(done),
        () = ended(orders) => None,
    }
}

/// Connects, makes the treadmill ready, and lets it go when that fails or the end comes first.
/// The end waits until the system has answered. Android keeps a connection that the app gives up while it begins,
/// and no other device finds the treadmill then.
async fn ready_unless_ended<T>(
    orders: &mut UnboundedReceiver<Order>,
    connect: impl Future<Output = bool>,
    prepare: impl Future<Output = Option<T>>,
    let_go: impl Future<Output = ()>,
) -> Option<Result<T, Reason>> {
    let ready = if connect.await {
        unless_ended(orders, prepare).await
    } else {
        Some(None)
    };
    match ready {
        Some(Some(ready)) => return Some(Ok(ready)),
        _ => let_go.await,
    }
    // It answers the search but not the connection: something else holds it.
    ready.map(|_| Err(Reason::InUse))
}

/// Connects again after each loss. When the treadmill is not there at all, it ends, and the app asks again later.
/// After a loss with a moving belt it never gives up, because only a connection can stop the belt.
/// `must` says that the belt can move already. The answer says whether it stopped a belt at the end.
async fn stay(
    id: String,
    mut must: bool,
    mut orders: UnboundedReceiver<Order>,
    tell: impl Fn(News),
) -> bool {
    loop {
        log::note("connecting");
        let searching = Searching::default();
        let found = unless_ended(&mut orders, find(&id, &searching, &tell)).await;
        let _ = timeout(PAUSE, stop(&searching)).await;
        let opened = match found {
            Some(Ok(peripheral)) => open(&peripheral, &mut orders).await,
            Some(Err(why)) => Some(Err(why)),
            None => None,
        };
        let Some(opened) = opened else {
            return false;
        };
        let why = match opened {
            Ok((bluetooth, range, mut notes)) => {
                log::note(&format!("connected, {range:?} km/h"));
                tell(News::Report(Report::Connected(range)));
                let report = |r| tell(News::Report(r));
                let end = talk(&bluetooth, &mut notes, &mut orders, &report).await;
                disconnect(&bluetooth.peripheral).await;
                log::note(&format!("the connection ended: {end:?}"));
                match end {
                    End::Asked { stopped } => return stopped,
                    End::Lost { moving } => {
                        must |= moving;
                        report(talk::lost());
                        None
                    }
                }
            }
            Err(why) => {
                log::note(&format!("no connection: {why:?}"));
                Some(why)
            }
        };
        if let Some(why) = why {
            if !must {
                tell(News::Report(Report::Gone(why)));
                ended(&mut orders).await;
                return false;
            }
        } else if !must {
            ended(&mut orders).await;
            return false;
        }
        tokio::select! {
            () = sleep(PAUSE) => {}
            () = ended(&mut orders) => return false,
        }
    }
}

/// How many connections there are, or are about to be.
static CONNECTED: AtomicUsize = AtomicUsize::new(0);

/// Counts as a connection while it lives.
struct Connected;

impl Connected {
    fn new() -> Self {
        CONNECTED.fetch_add(1, Ordering::SeqCst);
        Self
    }

    fn is_there() -> bool {
        CONNECTED.load(Ordering::SeqCst) > 0
    }
}

impl Drop for Connected {
    fn drop(&mut self) {
        CONNECTED.fetch_sub(1, Ordering::SeqCst);
    }
}

struct Bluetooth {
    _connected: Connected,
    peripheral: Peripheral,
    control: Characteristic,
}

impl Line for Bluetooth {
    async fn write(&self, bytes: &[u8]) -> bool {
        let sent = self
            .peripheral
            .write(&self.control, bytes, WriteType::WithResponse);
        sent.await.is_ok()
    }

    async fn is_open(&self) -> bool {
        self.peripheral.is_connected().await.unwrap_or(false)
    }
}

/// The treadmill, its speeds, and what it says.
type Ready = (Bluetooth, RangeInclusive<f64>, Notes);

type Notes = std::pin::Pin<Box<dyn futures_util::Stream<Item = (u16, Vec<u8>)> + Send>>;

/// Finds the treadmill.
async fn find(id: &str, searching: &Searching, tell: &impl Fn(News)) -> Result<Peripheral, Reason> {
    let adapter = adapter(tell).await.map_err(|e| reason(&e))?;
    let mut here = None;
    scan(&adapter, searching, SEARCH, |device, peripheral| {
        let found = device.id == id;
        if found {
            here = Some(peripheral);
        }
        found
    })
    .await
    .map_err(|e| reason(&e))?;
    here.ok_or(Reason::NotFound)
}

/// Connects, and asks for the control. Gives nothing when the end came first.
async fn open(
    peripheral: &Peripheral,
    orders: &mut UnboundedReceiver<Order>,
) -> Option<Result<Ready, Reason>> {
    log::note("found");
    let _connected = Connected::new();
    let connect = async {
        let done = timeout(CONNECT, peripheral.connect()).await;
        if !matches!(done, Ok(Ok(()))) {
            log::note(&format!("the treadmill does not connect: {done:?}"));
        }
        matches!(done, Ok(Ok(())))
    };
    let prepare = async {
        match timeout(CONNECT, prepare(peripheral.clone())).await {
            Ok(Ok(ready)) => Some(ready),
            failed => {
                let why = failed.map(Result::err);
                log::note(&format!("the treadmill does not get ready: {why:?}"));
                None
            }
        }
    };
    let let_go = async {
        disconnect(peripheral).await;
        log::note("the connection ended before it was ready");
    };
    ready_unless_ended(orders, connect, prepare, let_go).await
}

/// Ends the connection. As long as the system keeps it, no other device finds the treadmill, so the log tells a failure.
async fn disconnect(peripheral: &Peripheral) {
    match timeout(CONNECT, peripheral.disconnect()).await {
        Ok(Ok(())) => {}
        failed => log::note(&format!("the treadmill is not let go: {failed:?}")),
    }
}

async fn prepare(peripheral: Peripheral) -> Result<Ready, btleplug::Error> {
    let connected = Connected::new();
    let missing = || btleplug::Error::NoSuchCharacteristic;
    peripheral.discover_services().await?;
    let all = peripheral.characteristics();
    let find = |short: u16| all.iter().find(|c| c.uuid == uuid(short)).cloned();
    let control = find(protocol::CONTROL).ok_or_else(missing)?;
    let data = find(protocol::DATA).ok_or_else(missing)?;
    let speeds = find(protocol::SPEEDS).ok_or_else(missing)?;
    let range = protocol::speeds(&peripheral.read(&speeds).await?).ok_or_else(missing)?;
    let notes = peripheral.notifications().await?;
    let mut notes: Notes = Box::pin(notes.map(|note| {
        let short = note.uuid.as_fields().0;
        (short as u16, note.value)
    }));
    let status = find(protocol::STATUS);
    for wanted in [Some(&control), Some(&data), status.as_ref()]
        .into_iter()
        .flatten()
    {
        peripheral.subscribe(wanted).await?;
    }
    peripheral
        .write(&control, protocol::ASK_CONTROL, WriteType::WithResponse)
        .await?;
    while let Some((from, bytes)) = notes.next().await {
        if from != protocol::CONTROL {
            continue;
        }
        if let Some((0, accepted)) = protocol::answer(&bytes) {
            let line = Bluetooth {
                _connected: connected,
                peripheral,
                control,
            };
            return if accepted {
                Ok((line, range, notes))
            } else {
                Err(btleplug::Error::PermissionDenied)
            };
        }
    }
    Err(btleplug::Error::NotConnected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_treadmill_ends_by_itself_and_the_next_one_waits_for_it() {
        let slow = Duration::from_millis(400);
        let order = std::sync::Arc::new(Mutex::new(Vec::new()));
        let (first, second) = (order.clone(), order.clone());
        let old = Treadmill::start(Vec::new(), async move |mut orders| {
            orders.recv().await;
            sleep(slow).await;
            first.lock().unwrap().push("the old one ends");
            false
        });
        let begin = std::time::Instant::now();
        drop(old);
        assert!(begin.elapsed() < slow, "the window does not wait");
        let new = Treadmill::start(ending(), async move |mut orders| {
            second.lock().unwrap().push("the new one begins");
            orders.recv().await;
            true
        });
        assert!(new.close());
        assert_eq!(
            *order.lock().unwrap(),
            ["the old one ends", "the new one begins"]
        );
    }

    /// Asks for the end while the system connects, and gives what happened in which order.
    async fn end_while_it_connects(connects: bool) -> Vec<&'static str> {
        let (orders, mut inbox) = unbounded_channel();
        let steps = RefCell::new(Vec::new());
        let connect = async {
            let _ = orders.send(Order::End);
            sleep(PAUSE).await;
            steps.borrow_mut().push("the system answers");
            connects
        };
        let let_go = async { steps.borrow_mut().push("the app lets it go") };
        let ready = std::future::pending::<Option<()>>();
        let ready = ready_unless_ended(&mut inbox, connect, ready, let_go).await;
        assert_eq!(ready.is_none(), connects);
        steps.into_inner()
    }

    #[tokio::test(start_paused = true)]
    async fn an_end_while_it_connects_waits_for_the_system_and_lets_the_treadmill_go() {
        let both = ["the system answers", "the app lets it go"];
        assert_eq!(end_while_it_connects(true).await, both);
        assert_eq!(end_while_it_connects(false).await, both);
    }
}
