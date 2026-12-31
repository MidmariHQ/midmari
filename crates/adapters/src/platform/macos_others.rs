//! What the other apps on macOS play.
//!
//! macOS tells which apps hold the speakers. A player that pauses can keep them and send silence, so the app measures how
//! loud those apps are. It keeps the loudest value only, and never the sound.

use objc2::AnyThread;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_core_audio::{
    AudioDeviceCreateIOProcID, AudioDeviceDestroyIOProcID, AudioDeviceIOProcID, AudioDeviceStart,
    AudioDeviceStop, AudioHardwareCreateAggregateDevice, AudioHardwareDestroyAggregateDevice,
    AudioObjectGetPropertyData, AudioObjectGetPropertyDataSize, AudioObjectID,
    AudioObjectPropertyAddress, AudioObjectPropertySelector, CATapDescription,
    kAudioAggregateDeviceIsPrivateKey, kAudioAggregateDeviceNameKey,
    kAudioAggregateDeviceTapListKey, kAudioAggregateDeviceUIDKey,
    kAudioHardwarePropertyProcessObjectList, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyScopeGlobal, kAudioObjectSystemObject,
    kAudioProcessPropertyIsRunningOutput, kAudioProcessPropertyPID, kAudioSubTapUIDKey,
};
use objc2_core_audio_types::{AudioBufferList, AudioTimeStamp};
use objc2_core_foundation::CFDictionary;
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};
use std::ffi::{CStr, c_void};
use std::ptr::{NonNull, null};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// The quietest sound that counts, 60 dB under the loudest one.
const HEARD: f32 = 0.001;

/// Without a measurement after this time, nothing counts as heard. A question of macOS can take as long as it likes.
const PATIENCE: Duration = Duration::from_secs(1);

/// A list of numbers that macOS holds for one of its sound objects, or nothing when it does not know the property.
fn sound_numbers(object: AudioObjectID, property: AudioObjectPropertySelector) -> Option<Vec<u32>> {
    const EACH: u32 = size_of::<u32>() as u32;
    let mut place = AudioObjectPropertyAddress {
        mSelector: property,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    };
    let place = NonNull::from(&mut place);
    let mut bytes = 0_u32;
    // SAFETY: every pointer is to a value that lives longer than the call, and none of these properties needs more.
    let asked = unsafe {
        AudioObjectGetPropertyDataSize(object, place, 0, null(), NonNull::from(&mut bytes))
    };
    let mut numbers = vec![0_u32; (bytes / EACH) as usize];
    if asked != 0 || numbers.is_empty() {
        return None;
    }
    let first = NonNull::new(numbers.as_mut_ptr())?.cast();
    // SAFETY: as above, and `bytes` is the size of the list, so macOS writes nothing after its end.
    let read = unsafe {
        AudioObjectGetPropertyData(object, place, 0, null(), NonNull::from(&mut bytes), first)
    };
    numbers.truncate((bytes / EACH) as usize);
    (read == 0).then_some(numbers)
}

/// The programs that use sound, as macOS counts them. Before macOS 14.2, it does not tell.
fn sound_programs() -> Option<Vec<AudioObjectID>> {
    let system = kAudioObjectSystemObject as AudioObjectID;
    sound_numbers(system, kAudioHardwarePropertyProcessObjectList)
}

/// Whether the system tells what the other apps play.
pub fn tells_others() -> bool {
    sound_programs().is_some()
}

/// The other programs that hold the speakers, also in silence.
fn holders() -> Vec<AudioObjectID> {
    let one = |program, property| sound_numbers(program, property)?.first().copied();
    let own = std::process::id();
    let mut programs = sound_programs().unwrap_or_default();
    programs.retain(|program| {
        one(*program, kAudioProcessPropertyIsRunningOutput) == Some(1)
            && one(*program, kAudioProcessPropertyPID) != Some(own)
    });
    programs.sort_unstable();
    programs
}

/// Listens to the other apps until it is dropped.
#[derive(Default)]
pub struct Others(Option<Meter>);

impl Others {
    /// Whether another app sounds now, or nothing while the first measurement runs.
    pub fn sound(&mut self, _: bool) -> Option<bool> {
        let programs = holders();
        if programs.is_empty() {
            self.0 = None;
            return Some(false);
        }
        match &self.0 {
            Some(meter) if meter.programs == programs => meter.hears(),
            _ => {
                self.0 = Some(Meter::new(programs));
                None
            }
        }
    }
}

/// How loud some programs are. Its thread ends when it is dropped.
struct Meter {
    programs: Vec<AudioObjectID>,
    level: Arc<Level>,
    since: Instant,
    _lives: Sender<()>,
}

/// The loudest value since the last look. The thread of the speakers writes it, so it has no lock.
#[derive(Default)]
struct Level {
    /// The bits of a number from 0 on. Those have the order of the numbers.
    peak: AtomicU32,
    measured: AtomicBool,
}

impl Meter {
    fn new(programs: Vec<AudioObjectID>) -> Self {
        let level = Arc::<Level>::default();
        let (lives, end) = channel();
        let (to, of) = (level.clone(), programs.clone());
        std::thread::spawn(move || {
            if let Err(e) = measure(&of, &to, &end) {
                eprintln!("The sound of the other apps cannot be measured: {e}");
            }
        });
        Self {
            programs,
            level,
            since: Instant::now(),
            _lives: lives,
        }
    }

    fn hears(&self) -> Option<bool> {
        let peak = f32::from_bits(self.level.peak.swap(0, Ordering::Relaxed));
        let knows = self.level.measured.load(Ordering::Relaxed) || self.since.elapsed() > PATIENCE;
        knows.then_some(peak > HEARD)
    }
}

type CreateTap = unsafe extern "C-unwind" fn(Option<&CATapDescription>, *mut AudioObjectID) -> i32;
type DestroyTap = unsafe extern "C-unwind" fn(AudioObjectID) -> i32;

/// A function of macOS by its name. An older macOS does not have those for a tap, and would not start an app that needs them.
fn function(name: &CStr) -> Result<*mut c_void, String> {
    // SAFETY: the name ends with a zero, and the call only looks it up.
    let found = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
    if found.is_null() {
        return Err(format!("macOS has no {}", name.to_string_lossy()));
    }
    Ok(found)
}

/// Runs its action at the end, also after an error in the next step.
struct Finally<F: FnMut()>(F);

impl<F: FnMut()> Drop for Finally<F> {
    fn drop(&mut self) {
        (self.0)();
    }
}

fn check(step: &str, status: i32) -> Result<(), String> {
    match status {
        0 => Ok(()),
        _ => Err(format!("{step} gave {status}")),
    }
}

/// Measures until the other end of `end` is gone. The first time, macOS asks the person for the permission.
fn measure(
    programs: &[AudioObjectID],
    level: &Arc<Level>,
    end: &Receiver<()>,
) -> Result<(), String> {
    // SAFETY: these are the types of the two functions in the header of macOS.
    let (create, destroy) = unsafe {
        (
            std::mem::transmute::<*mut c_void, CreateTap>(function(
                c"AudioHardwareCreateProcessTap",
            )?),
            std::mem::transmute::<*mut c_void, DestroyTap>(function(
                c"AudioHardwareDestroyProcessTap",
            )?),
        )
    };
    let numbers = programs.iter().map(|p| NSNumber::new_u32(*p));
    let numbers = NSArray::from_retained_slice(&numbers.collect::<Vec<_>>());
    // SAFETY: the list holds the numbers of sound objects, as the call wants.
    let tap = unsafe {
        let tap = CATapDescription::initMonoMixdownOfProcesses(CATapDescription::alloc(), &numbers);
        tap.setPrivate(true);
        tap
    };
    let mut tap_id = 0;
    // SAFETY: the description and the place for the number live longer than the call.
    check("the tap", unsafe { create(Some(&tap), &raw mut tap_id) })?;
    // SAFETY: the tap exists, and nothing uses it after this.
    let _tap = Finally(|| {
        unsafe { destroy(tap_id) };
    });

    // SAFETY: the tap is alive.
    let uid = unsafe { tap.UUID() }.UUIDString();
    let setup = setup(&uid);
    // SAFETY: a dictionary of Foundation is one of Core Foundation too.
    let setup = unsafe { &*(&raw const *setup).cast::<CFDictionary>() };
    let mut device = 0;
    // SAFETY: the dictionary has the keys and the values that the header names.
    check("the device", unsafe {
        AudioHardwareCreateAggregateDevice(setup, NonNull::from(&mut device))
    })?;
    // SAFETY: the device exists, and nothing uses it after this.
    let _device = Finally(|| {
        unsafe { AudioHardwareDestroyAggregateDevice(device) };
    });

    let mut reader: AudioDeviceIOProcID = None;
    // SAFETY: `level` lives longer than the reader, which goes away before this function ends.
    check("the reader", unsafe {
        let level = Arc::as_ptr(level).cast_mut().cast();
        AudioDeviceCreateIOProcID(device, Some(read), level, NonNull::from(&mut reader))
    })?;
    // SAFETY: the reader belongs to this device, and nothing uses it after this.
    let _reader = Finally(|| {
        unsafe { AudioDeviceDestroyIOProcID(device, reader) };
    });
    // SAFETY: as above.
    check("the start", unsafe { AudioDeviceStart(device, reader) })?;
    let _ = end.recv();
    // SAFETY: as above.
    check("the stop", unsafe { AudioDeviceStop(device, reader) })
}

/// A device with the tap as its only input, which no other app sees.
fn setup(tap: &NSString) -> Retained<NSDictionary<NSString, AnyObject>> {
    let key = |key: &CStr| NSString::from_str(&key.to_string_lossy());
    let sub = NSDictionary::from_slices(&[&*key(kAudioSubTapUIDKey)], &[tap]);
    let taps = NSArray::from_retained_slice(&[sub]);
    let name = NSString::from_str("Midmari");
    let uid = NSString::from_str(&format!("com.midmari.others.{tap}"));
    let private = NSNumber::new_bool(true);
    let values: [&AnyObject; 4] = [&name, &uid, &private, &taps];
    let keys = [
        &*key(kAudioAggregateDeviceNameKey),
        &*key(kAudioAggregateDeviceUIDKey),
        &*key(kAudioAggregateDeviceIsPrivateKey),
        &*key(kAudioAggregateDeviceTapListKey),
    ];
    NSDictionary::from_slices(&keys, &values)
}

/// Takes the loudest value of one part of the sound. The thread of the speakers calls this, so it never waits.
unsafe extern "C-unwind" fn read(
    _: AudioObjectID,
    _: NonNull<AudioTimeStamp>,
    input: NonNull<AudioBufferList>,
    _: NonNull<AudioTimeStamp>,
    _: NonNull<AudioBufferList>,
    _: NonNull<AudioTimeStamp>,
    level: *mut c_void,
) -> i32 {
    // SAFETY: this is the `Level` that `measure` gave, and it is still alive.
    let level = unsafe { &*level.cast::<Level>() };
    // SAFETY: macOS gives a list with as many parts as it says. A mono tap has one, and its samples are numbers of 32 bits.
    let samples = unsafe {
        let list = input.as_ref();
        let part = list.mBuffers[0];
        if list.mNumberBuffers == 0 || part.mData.is_null() {
            return 0;
        }
        let count = part.mDataByteSize as usize / size_of::<f32>();
        std::slice::from_raw_parts(part.mData.cast::<f32>(), count)
    };
    let peak = samples.iter().fold(0.0_f32, |most, x| most.max(x.abs()));
    level.peak.fetch_max(peak.to_bits(), Ordering::Relaxed);
    level.measured.store(true, Ordering::Relaxed);
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_tells_what_plays() {
        // A version before 14.2 has no list, and one after it always has the system in it.
        assert_eq!(
            tells_others(),
            sound_programs().is_some_and(|all| !all.is_empty())
        );
        for program in sound_programs().unwrap_or_default() {
            // A program can end between the two questions.
            let plays = sound_numbers(program, kAudioProcessPropertyIsRunningOutput);
            assert!(plays.is_none_or(|plays| plays.len() == 1 && plays[0] <= 1));
        }
    }
}
