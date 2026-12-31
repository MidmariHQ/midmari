//! What the other apps on Windows play.
//!
//! Windows has a meter for each app, the one that the volume mixer shows. A player that pauses can keep the speakers and
//! send silence, so the app asks how loud each one is.

use windows::Win32::Foundation::S_OK;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator,
    eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::core::{Interface, Result};

/// The quietest sound that counts, 60 dB under the loudest one.
const HEARD: f32 = 0.001;

/// Whether the system tells what the other apps play.
pub fn tells_others() -> bool {
    true
}

/// Asks the meters. It belongs to the thread that asks.
#[derive(Default)]
pub struct Others(Option<IMMDeviceEnumerator>);

impl Others {
    /// Whether another app sounds now. A computer without speakers has no other sound.
    pub fn sound(&mut self, _: bool) -> Option<bool> {
        if self.0.is_none() {
            // SAFETY: a thread may ask for this again and again. It fails when a library chose another way for the
            // thread, and then that way works too.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            // SAFETY: Windows is ready on this thread now.
            self.0 = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.ok();
        }
        let loudest = self.0.as_ref().map(loudest);
        Some(matches!(loudest, Some(Ok(peak)) if peak > HEARD))
    }
}

/// The loudest value of the other apps on the speakers in use, from 0 to 1.
fn loudest(devices: &IMMDeviceEnumerator) -> Result<f32> {
    let mut most = 0.0_f32;
    // SAFETY: each call takes an object that the one before gave.
    unsafe {
        let speakers = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let manager: IAudioSessionManager2 = speakers.Activate(CLSCTX_ALL, None)?;
        let sessions = manager.GetSessionEnumerator()?;
        for n in 0..sessions.GetCount()? {
            // An app can end between two calls.
            let Ok(session) = sessions.GetSession(n) else {
                continue;
            };
            let who: IAudioSessionControl2 = session.cast()?;
            let own = who.GetProcessId().is_ok_and(|id| id == std::process::id());
            if own || who.IsSystemSoundsSession() == S_OK {
                continue;
            }
            let meter: IAudioMeterInformation = session.cast()?;
            most = most.max(meter.GetPeakValue().unwrap_or_default());
        }
    }
    Ok(most)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_computer_without_other_sound_gives_an_answer() {
        assert!(Others::default().sound(false).is_some());
    }
}
