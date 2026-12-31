//! Whether the app can use Bluetooth now: the person allows it, and it is switched on.

use super::{News, log};
use crate::platform::{self, Permission};
use btleplug::api::{Central, CentralState, Manager as _};
use btleplug::platform::{Adapter, Manager};
use midmari_core::belt::Reason;
use std::time::Duration;
use tokio::time::{Instant, sleep};

/// The time between two looks while the app waits.
const LOOK: Duration = Duration::from_millis(100);
/// A radio that does not say what it does gets this long. Then the app tries it.
const PATIENCE: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Radio {
    On,
    Off,
    NotAsked,
    NotAllowed,
    /// It has not said yet.
    Quiet,
}

/// Looks at the permission, and then at the radio. `adapter` keeps the radio for the next look. Without the permission,
/// the app does not touch the radio, because some systems ask the person as soon as an app does.
pub async fn look(adapter: &mut Option<Adapter>) -> Result<Radio, btleplug::Error> {
    match platform::bluetooth() {
        Permission::NotAsked => return Ok(Radio::NotAsked),
        Permission::Refused | Permission::Missing => return Ok(Radio::NotAllowed),
        Permission::Allowed => {}
    }
    let adapter = match adapter {
        Some(adapter) => adapter,
        None => {
            let adapters = Manager::new().await?.adapters().await?;
            let first = adapters.into_iter().next();
            adapter.insert(first.ok_or(btleplug::Error::NoAdapterAvailable)?)
        }
    };
    match platform::bluetooth_is_on() {
        Some(true) => return Ok(Radio::On),
        Some(false) => return Ok(Radio::Off),
        None => {}
    }
    Ok(match adapter.adapter_state().await? {
        CentralState::PoweredOn => Radio::On,
        CentralState::PoweredOff => Radio::Off,
        CentralState::Unknown => Radio::Quiet,
    })
}

/// Waits until the radio is on, however long the person takes. It tells each new thing that stands in the way.
pub async fn wait_for_radio<E>(
    mut look: impl AsyncFnMut() -> Result<Radio, E>,
    tell: &impl Fn(News),
) -> Result<(), E> {
    let mut told = None;
    let mut quiet_since = Instant::now();
    loop {
        let radio = look().await?;
        let blocked = match radio {
            Radio::On => None,
            Radio::Quiet if quiet_since.elapsed() < PATIENCE => {
                sleep(LOOK).await;
                continue;
            }
            Radio::Quiet => {
                log::note("Bluetooth does not say whether it is on");
                None
            }
            Radio::Off => Some(Reason::Off),
            Radio::NotAsked => Some(Reason::NotAsked),
            Radio::NotAllowed => Some(Reason::NotAllowed),
        };
        let Some(reason) = blocked else {
            if told.is_some() {
                log::note("Bluetooth works again");
                tell(News::Unblocked);
            }
            return Ok(());
        };
        if told != Some(reason) {
            log::note(&format!("waits for the person: {reason:?}"));
            tell(News::Blocked(reason));
            told = Some(reason);
        }
        quiet_since = Instant::now();
        sleep(LOOK).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// What the app hears when the radio answers like this, one answer for each look, and how long it took.
    async fn heard(answers: &[(Radio, usize)]) -> (Vec<News>, Duration) {
        let mut all = answers.iter().flat_map(|&(radio, n)| vec![radio; n]);
        let news = RefCell::new(Vec::new());
        let start = Instant::now();
        let look = async || Ok::<_, ()>(all.next().expect("the wait is over"));
        let done = wait_for_radio(look, &|n| news.borrow_mut().push(n)).await;
        assert_eq!(done, Ok(()));
        (news.into_inner(), start.elapsed())
    }

    #[tokio::test(start_paused = true)]
    async fn a_radio_that_is_on_says_nothing() {
        assert_eq!(heard(&[(Radio::On, 1)]).await, (vec![], Duration::ZERO));
        // It needs a moment to say that it is on.
        assert_eq!(heard(&[(Radio::Quiet, 3), (Radio::On, 1)]).await.0, []);
    }

    #[tokio::test(start_paused = true)]
    async fn the_app_waits_for_the_person_and_tells_each_problem_once() {
        let an_hour = 36_000;
        let answers = [
            (Radio::NotAsked, 50),
            (Radio::Quiet, 2),
            (Radio::Off, an_hour),
            (Radio::On, 1),
        ];
        let expected = [
            News::Blocked(Reason::NotAsked),
            News::Blocked(Reason::Off),
            News::Unblocked,
        ];
        assert_eq!(heard(&answers).await.0, expected);
    }

    #[tokio::test(start_paused = true)]
    async fn a_radio_that_never_answers_gets_a_try() {
        let (news, took) = heard(&[(Radio::Quiet, 51)]).await;
        assert!(news.is_empty() && took == PATIENCE);
    }
}
