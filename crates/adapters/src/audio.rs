//! Sounds: a short one for each alert, and one under a scene. The app makes the alerts
//! itself, and plays recordings and the files of a person.

use crate::platform::{self, Others};
use midmari_core::routine::{Scene, Sound};
use midmari_core::sound::MakesWay;
use rodio::buffer::SamplesBuffer;
use rodio::cpal::BufferSize;
use rodio::decoder::{Decoder, DecoderBuilder, DecoderError, LoopedDecoder};
use rodio::{
    ChannelCount, DeviceSinkBuilder, DeviceSinkError, MixerDeviceSink, SampleRate, Source,
};
use std::error::Error;
use std::f32::consts::TAU;
use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek};
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

const RATE: SampleRate = NonZero::new(44_100).unwrap();
const MONO: ChannelCount = NonZero::new(1).unwrap();

/// An open connection to the speakers costs CPU time, so it closes after this time without a sound.
const IDLE: Duration = Duration::from_secs(4);

/// The time between two looks at the other apps, and while a system still measures them.
const LOOK: Duration = Duration::from_secs(1);
const FIRST_LOOK: Duration = Duration::from_millis(100);

/// A file for an alert can be a whole song. It fades out before this time.
const LONGEST: f64 = 6.0;
/// The time in seconds that such a file fades out.
const FADE: f64 = 0.4;

/// Most files of a person are as loud as they can be, and the sounds of the app are soft.
const FILE_LEVEL: f32 = 0.5;

/// The recordings have the same loudness, but the song is louder. These levels make them equal.
const PLACE_LEVEL: f32 = 1.4;
const SONG_LEVEL: f32 = 0.5;

/// The recording under a scene and its level. It is one round, and its end goes on into its start.
fn recording(scene: Scene) -> Option<(&'static [u8], f32)> {
    let place: &[u8] = match scene {
        Scene::RainyRoom => include_bytes!("../sounds/rainy-room.mp3"),
        Scene::SnowyBlossoms => include_bytes!("../sounds/snowy-blossoms.mp3"),
        Scene::AutumnForest => include_bytes!("../sounds/autumn-forest.mp3"),
        Scene::LanternNight => include_bytes!("../sounds/lantern-night.mp3"),
        Scene::DesertStars => include_bytes!("../sounds/desert-stars.mp3"),
        Scene::NightTrain => include_bytes!("../sounds/night-train.mp3"),
        Scene::UnderTheSea => include_bytes!("../sounds/under-the-sea.mp3"),
        Scene::QuietBeach => include_bytes!("../sounds/beach.mp3"),
        Scene::NorthernLights => include_bytes!("../sounds/northern-lights.mp3"),
        Scene::RamadanNight => {
            return Some((include_bytes!("../sounds/ramadan-night.mp3"), SONG_LEVEL));
        }
        Scene::Plain | Scene::EveningHills | Scene::Own(_) => return None,
    };
    Some((place, PLACE_LEVEL))
}

/// What an alert sounds for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    /// One of the numbers 3, 2, 1.
    Count,
    Prepare,
    Focus,
    Rest,
    Finish,
}

/// What plays under a scene.
#[derive(Clone, PartialEq, Debug)]
pub enum Under {
    /// The sound of a scene that comes with the app.
    Scene(Scene),
    /// A file of a person, again and again.
    File(PathBuf),
}

enum Job {
    Alert(Cue, Sound, Option<PathBuf>, f32),
    Under(Wish),
}

/// What a scene asks for.
#[derive(Default)]
struct Wish {
    under: Option<Under>,
    volume: f32,
    /// It is quiet while another app plays.
    makes_way: bool,
}

impl Wish {
    /// Without a sound that makes way, nobody needs to know what the others do.
    fn asks_the_system(&self) -> bool {
        self.makes_way && self.volume > 0.0 && self.under.is_some()
    }
}

/// The sounds of the app, on a thread of their own. They stop when it is dropped.
pub struct Audio {
    jobs: Sender<Job>,
    busy: Busy,
}

impl Default for Audio {
    fn default() -> Self {
        let (jobs, inbox) = channel();
        let busy = Busy::default();
        let beat = busy.clone();
        std::thread::spawn(move || work(&inbox, &beat));
        Self { jobs, busy }
    }
}

impl Audio {
    /// Plays an alert. The volume goes from 0 to 1. A sound of a person needs its file, and is the bell without one.
    pub fn alert(&self, cue: Cue, sound: Sound, file: Option<PathBuf>, volume: f32) {
        if volume > 0.0 {
            let _ = self.jobs.send(Job::Alert(cue, sound, file, volume));
        }
    }

    /// Fades to the sound under a scene, or to silence. The volume goes from 0 to 1. With `makes_way`, the sound is quiet
    /// while another app plays, and comes back after it.
    pub fn under(&self, under: Option<Under>, volume: f32, makes_way: bool) {
        let _ = self.jobs.send(Job::Under(Wish {
            under,
            volume,
            makes_way,
        }));
    }

    /// Whether the speakers take a long sound right now. A call or the system can stop them at any time.
    pub fn plays(&self) -> bool {
        self.busy.age() < Duration::from_secs(1)
    }
}

/// Whether the app can play a file.
pub fn can_play(file: &Path) -> bool {
    read(file, DecoderBuilder::build).is_some_and(|mut sound| sound.next().is_some())
}

type Reader = BufReader<File>;

fn read<T>(
    path: &Path,
    build: impl FnOnce(DecoderBuilder<Reader>) -> Result<T, DecoderError>,
) -> Option<T> {
    let open = || -> Result<T, Box<dyn std::error::Error>> {
        let file = File::open(path)?;
        let length = file.metadata()?.len();
        let ending = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let builder = Decoder::builder()
            .with_data(BufReader::new(file))
            .with_byte_len(length)
            .with_seekable(true)
            .with_hint(ending);
        Ok(build(builder)?)
    };
    open()
        .map_err(|e| eprintln!("A sound cannot be read: {e}"))
        .ok()
}

fn read_again_and_again(scene: Scene) -> Option<LoopedDecoder<Cursor<&'static [u8]>>> {
    let (sound, _) = recording(scene)?;
    let sound = Decoder::builder()
        .with_data(Cursor::new(sound))
        .with_byte_len(sound.len() as u64)
        .with_seekable(true)
        .with_hint("mp3");
    let sound = sound.build_looped();
    sound
        .map_err(|e| eprintln!("The sound of a scene cannot be read: {e}"))
        .ok()
}

fn work(inbox: &Receiver<Job>, busy: &Busy) {
    let mut speakers: Option<MixerDeviceSink> = None;
    let mut now: Option<Plays> = None;
    let alerts: Arc<AtomicU32> = Arc::default();
    let mut wish = Wish::default();
    let mut way = MakesWay::default();
    let mut others: Option<Others> = None;
    let mut quiet = false;
    let mut last_look: Option<Instant> = None;
    let mut last_job = Instant::now();
    loop {
        let every = if way.knows() { LOOK } else { FIRST_LOOK };
        let wait = if wish.asks_the_system() { every } else { IDLE };
        let job = match inbox.recv_timeout(wait) {
            Ok(job) => Some(job),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let is_job = job.is_some();
        let alert = match job {
            Some(Job::Alert(cue, sound, file, volume)) => Some((cue, sound, file, volume)),
            Some(Job::Under(new)) => {
                wish = new;
                None
            }
            None => None,
        };
        if is_job {
            last_job = Instant::now();
        } else if last_job.elapsed() >= IDLE && Arc::strong_count(busy) == NO_SOUND {
            speakers = None;
        }
        let was_quiet = quiet;
        if !wish.asks_the_system() {
            (way, last_look, others) = (MakesWay::default(), None, None);
        } else if last_look.is_none_or(|at| at.elapsed() >= every) {
            last_look = Some(Instant::now());
            let others = others.get_or_insert_default();
            let sound = others.sound(speakers.is_some());
            way.look(sound, START.elapsed().as_secs_f64());
        }
        quiet = wish.asks_the_system() && way.is_quiet();
        if !is_job && quiet == was_quiet {
            continue;
        }
        // After a call, the speakers of a phone can stay still. Then they open again, and the sound starts again.
        if speakers.is_some() && Arc::strong_count(busy) > NO_SOUND && busy.age() > IDLE {
            (speakers, now) = (None, None);
        }
        let under = wish.under.as_ref().and_then(voice);
        let starts = aim(&mut now, under, wish.volume, quiet);
        // A silent scene needs no speakers, and one that goes on has them.
        if !starts && alert.is_none() {
            continue;
        }
        if speakers.is_none() {
            speakers = open();
        }
        let Some(open) = &speakers else {
            now = None;
            continue;
        };
        busy.beat();
        if starts && let Some(Plays { voice, target }) = &now {
            let level = Level::new(target.clone(), busy.clone());
            match voice {
                Voice::Recording(scene) => {
                    if let Some(file) = read_again_and_again(*scene) {
                        open.mixer().add(Loop { file, level });
                    }
                }
                Voice::File(path) => {
                    if let Some(file) = read(path, DecoderBuilder::build_looped) {
                        open.mixer().add(Loop { file, level });
                    }
                }
            }
        }
        if let Some((cue, sound, file, volume)) = alert {
            // The end of the alert before, when that one is long.
            let number = alerts.fetch_add(1, Ordering::Relaxed) + 1;
            // The numbers 3, 2, 1 need a short sound.
            let file = file.filter(|_| cue != Cue::Count);
            let clip = file.and_then(|file| read(&file, DecoderBuilder::build));
            let clip = clip.map(|f| Clip::new(f, volume, (number, alerts.clone()), busy.clone()));
            match clip {
                Some(clip) => open.mixer().add(clip),
                None => open
                    .mixer()
                    .add(SamplesBuffer::new(MONO, RATE, chime(cue, sound, volume))),
            }
        }
    }
}

fn open() -> Option<MixerDeviceSink> {
    platform::before_sound();
    match open_speakers() {
        Ok(mut speakers) => {
            speakers.log_on_drop(false);
            Some(speakers)
        }
        Err(e) => {
            let reason = e
                .source()
                .map_or_else(String::new, |why| format!(": {why}"));
            eprintln!("No sound: {e}{reason}");
            None
        }
    }
}

/// rodio asks for 50 ms at once, which saves CPU time. Some Bluetooth headsets take less, and refuse it. They then get the
/// size that the system chooses.
fn open_speakers() -> Result<MixerDeviceSink, DeviceSinkError> {
    let usual = DeviceSinkBuilder::from_default_device;
    usual()
        .and_then(DeviceSinkBuilder::open_stream)
        .or_else(|_| usual()?.with_buffer_size(BufferSize::Default).open_stream())
        // The last way also looks at the other speakers.
        .or_else(|_| DeviceSinkBuilder::open_default_sink())
}

/// The notes of an alert, one shortly after the other, each with a quick start and a long end.
fn chime(cue: Cue, sound: Sound, volume: f32) -> Vec<f32> {
    let notes: &[f32] = match cue {
        Cue::Count => &[880.0],
        Cue::Prepare => &[440.0],
        Cue::Focus => &[523.0, 784.0],
        Cue::Rest => &[587.0, 440.0],
        Cue::Finish => &[523.0, 659.0, 784.0, 1047.0],
    };
    let (pitch, level) = match sound {
        Sound::Bell | Sound::Own(_) => (1.0, 1.0),
        Sound::Whistle => (2.0, 0.25),
        Sound::SoftChime => (0.5, 1.2),
    };
    let (peak, length) = match cue {
        Cue::Count => (0.08, 0.16),
        _ => (0.16, 0.9),
    };
    /// The time in seconds from one note to the next.
    const GAP: f32 = 0.13;
    const RISE: f32 = 0.015;
    let rate = RATE.get() as f32;
    let secs = GAP * (notes.len() - 1) as f32 + length;
    // The design sets its level at a volume of 0.7, and a full volume is louder.
    let peak = peak * level * volume / 0.7;
    let mut out = vec![0.0; (secs * rate) as usize];
    for (k, note) in notes.iter().enumerate() {
        let start = (GAP * k as f32 * rate) as usize;
        for (n, sample) in out[start..].iter_mut().enumerate() {
            let t = n as f32 / rate;
            if t >= length {
                break;
            }
            let turn = (note * pitch * t).fract();
            let wave = match sound {
                Sound::Bell | Sound::Own(_) => (turn * TAU).sin(),
                Sound::Whistle => 1.0_f32.copysign(0.5 - turn),
                Sound::SoftChime => 1.0 - 4.0 * ((turn + 0.25).fract() - 0.5).abs(),
            };
            let gain = if t < RISE {
                t / RISE
            } else {
                // A fall by a factor of 1000 over the length of the note.
                0.001_f32.powf((t - RISE) / (length - RISE))
            };
            *sample += wave * gain * peak;
        }
    }
    out
}

/// A sound under a scene, ready to play.
#[derive(Clone, PartialEq, Debug)]
enum Voice {
    Recording(Scene),
    File(PathBuf),
}

/// Whether a scene of the app has a sound.
pub fn has_sound(scene: Scene) -> bool {
    voice(&Under::Scene(scene)).is_some()
}

fn voice(under: &Under) -> Option<Voice> {
    match under {
        Under::Scene(scene) => recording(*scene).map(|_| Voice::Recording(*scene)),
        Under::File(path) => Some(Voice::File(path.clone())),
    }
}

/// The volume that a sound goes to.
#[derive(Default)]
struct Target {
    volume: f32,
    /// It has faded out, and does not come back.
    over: bool,
    /// It goes on in silence, because it keeps the app alive.
    held: bool,
}

type Shared = Arc<Mutex<Target>>;

/// Each long sound holds a copy, so the count tells whether one still plays. The age tells whether it is heard.
type Busy = Arc<Beat>;
/// The copies of `Audio` and of its thread.
const NO_SOUND: usize = 2;

/// The last time that the speakers took a part of a long sound, in milliseconds.
#[derive(Default)]
struct Beat(AtomicU64);

/// The first beat comes after this, so an age before it is long.
static START: LazyLock<Instant> = LazyLock::new(|| {
    let now = Instant::now();
    now.checked_sub(IDLE * 2).unwrap_or(now)
});

impl Beat {
    fn beat(&self) {
        let now = START.elapsed().as_millis() as u64;
        self.0.store(now, Ordering::Relaxed);
    }

    fn age(&self) -> Duration {
        let last = Duration::from_millis(self.0.load(Ordering::Relaxed));
        START.elapsed().saturating_sub(last)
    }
}

fn lock(target: &Shared) -> std::sync::MutexGuard<'_, Target> {
    target.lock().unwrap_or_else(|e| e.into_inner())
}

/// The sound under the scene now.
struct Plays {
    voice: Voice,
    target: Shared,
}

/// Points the sound under the scene to a new one. Returns whether that one has to start.
///
/// The same sound goes on. Any other fades out while the next one starts.
///
/// A quiet one fades out too. Where its sound keeps the app alive, it goes on in silence.
fn aim(now: &mut Option<Plays>, voice: Option<Voice>, volume: f32, quiet: bool) -> bool {
    let voice = voice.filter(|_| volume > 0.0 && (!quiet || platform::SOUND_KEEPS_ALIVE));
    let volume = if quiet { 0.0 } else { volume };
    if let Some(plays) = now {
        let mut target = lock(&plays.target);
        let goes_on = voice.as_ref() == Some(&plays.voice);
        (target.volume, target.held) = (0.0, false);
        if goes_on && !target.over {
            target.held = quiet;
            target.volume = level_of(voice.as_ref(), volume);
            return false;
        }
    }
    let Some(voice) = voice else { return false };
    let target = Target {
        volume: level_of(Some(&voice), volume),
        over: false,
        held: quiet,
    };
    *now = Some(Plays {
        voice,
        target: Arc::new(Mutex::new(target)),
    });
    true
}

fn level_of(voice: Option<&Voice>, volume: f32) -> f32 {
    match voice {
        Some(Voice::Recording(scene)) => volume * recording(*scene).map_or(0.0, |(_, level)| level),
        Some(Voice::File(_)) => volume * FILE_LEVEL,
        None => 0.0,
    }
}

/// The volume of a sound under a scene. It moves slowly to its target.
struct Level {
    target: Shared,
    want: f32,
    volume: f32,
    count: u32,
    busy: Busy,
}

/// The samples between two looks at the target.
const BLOCK: u32 = 64;

fn near(now: f32, want: f32, secs: f32, slow: f32) -> f32 {
    want + (now - want) * (-secs / slow).exp()
}

impl Level {
    fn new(target: Shared, busy: Busy) -> Self {
        Self {
            want: 0.0,
            target,
            volume: 0.0,
            count: 0,
            busy,
        }
    }

    /// Whether this sample is the first of a block.
    fn begins(&mut self) -> bool {
        let first = self.count == 0;
        self.count = (self.count + 1) % BLOCK;
        first
    }

    /// Moves a step to the target. Returns false when the sound has faded out.
    fn turn(&mut self, secs: f32) -> bool {
        // The speakers must never wait for another thread, so a busy lock keeps the last target.
        if let Ok(mut target) = self.target.try_lock() {
            self.want = target.volume;
            if self.want == 0.0 && self.volume < 0.0002 && !target.held {
                target.over = true;
                // The speakers ask again after the end, and the answer stays the same.
                self.count = 0;
                return false;
            }
        }
        self.volume = near(self.volume, self.want, secs, 0.5);
        self.busy.beat();
        true
    }
}

/// The length of some samples of a sound, in seconds.
fn secs(samples: u32, sound: &impl Source) -> f64 {
    f64::from(samples) / (f64::from(sound.sample_rate().get()) * f64::from(sound.channels().get()))
}

/// A recording or a file under a scene. It starts again at its end.
struct Loop<R: Read + Seek> {
    file: LoopedDecoder<R>,
    level: Level,
}

impl<R: Read + Seek> Iterator for Loop<R> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.level.begins() && !self.level.turn(secs(BLOCK, &self.file) as f32) {
            return None;
        }
        Some(self.file.next()? * self.level.volume)
    }
}

impl<R: Read + Seek> Source for Loop<R> {
    fn current_span_len(&self) -> Option<usize> {
        self.file.current_span_len()
    }
    fn channels(&self) -> ChannelCount {
        self.file.channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.file.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// A file for an alert. It fades out when it is too long, or when the next alert starts.
struct Clip {
    file: Decoder<Reader>,
    volume: f32,
    /// The seconds until it is over.
    left: f64,
    /// Its number, and the number of the last alert.
    turn: (u32, Arc<AtomicU32>),
    busy: Busy,
}

impl Clip {
    fn new(file: Decoder<Reader>, volume: f32, turn: (u32, Arc<AtomicU32>), busy: Busy) -> Self {
        Self {
            file,
            volume: volume * FILE_LEVEL,
            left: LONGEST,
            turn,
            busy,
        }
    }
}

impl Iterator for Clip {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.turn.0 != self.turn.1.load(Ordering::Relaxed) {
            self.left = self.left.min(FADE);
        }
        self.left -= secs(1, &self.file);
        self.busy.beat();
        if self.left <= 0.0 {
            return None;
        }
        Some(self.file.next()? * self.volume * (self.left / FADE).min(1.0) as f32)
    }
}

impl Source for Clip {
    fn current_span_len(&self) -> Option<usize> {
        self.file.current_span_len()
    }
    fn channels(&self) -> ChannelCount {
        self.file.channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.file.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loudest(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0, |max, x| max.max(x.abs()))
    }

    #[test]
    fn every_alert_can_be_heard_and_stays_clean() {
        for sound in midmari_core::sound::BUILT_IN {
            for cue in [Cue::Count, Cue::Prepare, Cue::Focus, Cue::Rest, Cue::Finish] {
                let peak = loudest(&chime(cue, sound, 1.0));
                assert!((0.01..0.9).contains(&peak), "{sound:?} {cue:?}: {peak}");
                assert_eq!(loudest(&chime(cue, sound, 0.0)), 0.0);
            }
        }
    }

    #[test]
    fn an_alert_ends_in_silence() {
        let samples = chime(Cue::Rest, Sound::Bell, 0.7);
        assert!(samples.last().unwrap().abs() < 0.001);
    }

    /// Aims at a sound, and returns the level for a source that has to start.
    fn start(now: &mut Option<Plays>, voice: Voice, volume: f32) -> Level {
        assert!(aim(now, Some(voice), volume, false));
        Level::new(now.as_ref().unwrap().target.clone(), Arc::default())
    }

    const RAIN: Voice = Voice::Recording(Scene::RainyRoom);

    fn raining(level: Level) -> Loop<Cursor<&'static [u8]>> {
        let file = read_again_and_again(Scene::RainyRoom).unwrap();
        Loop { file, level }
    }

    #[test]
    fn a_scene_fades_in_and_out() {
        let mut now = None;
        let level = start(&mut now, RAIN, 1.0);
        let mut rain = raining(level);
        let rate = 2 * RATE.get() as usize;
        let first: Vec<f32> = rain.by_ref().take(rate / 100).collect();
        let later: Vec<f32> = rain.by_ref().skip(3 * rate).take(rate / 10).collect();
        assert!(loudest(&first) < 0.2 * loudest(&later));
        assert!(loudest(&later) < 1.0);
        assert!(!aim(&mut now, None, 1.0, false));
        assert!(
            rain.by_ref().count() < 10 * rate,
            "the sound ends by itself"
        );
        assert_eq!(rain.count(), 0, "and it stays silent");
        assert!(aim(&mut now, Some(RAIN), 1.0, false), "a new one starts");
    }

    #[test]
    fn only_a_sound_that_the_speakers_take_is_heard() {
        let (jobs, _inbox) = channel();
        let busy = Busy::default();
        let audio = Audio {
            jobs,
            busy: busy.clone(),
        };
        assert!(!audio.plays());
        let mut now = None;
        assert!(aim(&mut now, Some(RAIN), 1.0, false));
        let level = Level::new(now.as_ref().unwrap().target.clone(), busy);
        let mut rain = raining(level);
        assert!(!audio.plays(), "nobody took a part of it yet");
        rain.next();
        assert!(audio.plays());
    }

    #[test]
    fn the_evening_hills_are_silent() {
        assert_eq!(voice(&Under::Scene(Scene::EveningHills)), None);
        let rain = voice(&Under::Scene(Scene::RainyRoom));
        assert!(!aim(&mut None, rain, 0.0, false));
    }

    /// The scenes with a recording, the frames in one round of each, and its channels.
    const ROUNDS: [(Scene, usize, usize); 10] = [
        (Scene::RainyRoom, 2_293_200, 2),
        (Scene::SnowyBlossoms, 2_469_600, 2),
        (Scene::AutumnForest, 2_116_800, 2),
        (Scene::LanternNight, 2_116_800, 1),
        (Scene::DesertStars, 2_116_800, 2),
        (Scene::NightTrain, 2_116_800, 2),
        (Scene::UnderTheSea, 2_469_600, 2),
        (Scene::QuietBeach, 2_469_600, 2),
        (Scene::NorthernLights, 1_499_400, 2),
        (Scene::RamadanNight, 1_476_938, 2),
    ];

    #[test]
    fn a_round_of_a_recording_has_no_padding_and_no_seam() {
        let recorded = midmari_core::scene::BUILT_IN.into_iter();
        let recorded: Vec<Scene> = recorded.filter(|s| recording(*s).is_some()).collect();
        assert_eq!(recorded, ROUNDS.map(|(scene, ..)| scene));
        for (scene, frames, channels) in ROUNDS {
            let one = Decoder::try_from(Cursor::new(recording(scene).unwrap().0)).unwrap();
            assert_eq!(usize::from(one.channels().get()), channels, "{scene:?}");
            let one: Vec<f32> = one.collect();
            // An MP3 can add a moment of silence at its ends. The cut has this many frames.
            assert_eq!(one.len(), frames * channels, "{scene:?}");
            assert!(loudest(&one) < 1.0, "{scene:?}");
            let second = 44_100 * channels;
            let mut again = read_again_and_again(scene).unwrap();
            assert!(again.by_ref().take(one.len()).eq(one.iter().copied()));
            let next: Vec<f32> = again.take(second).collect();
            assert!(
                next == one[..second],
                "{scene:?}: the second round is the first"
            );
            // The step over the seam is as small as any other step of the sound.
            let steps = one.iter().zip(&one[channels..]);
            let usual = steps.map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            let ends = one[one.len() - channels..].iter().zip(&one);
            assert!(ends.map(|(a, b)| (a - b).abs()).all(|step| step <= usual));
        }
    }

    #[test]
    fn the_sound_of_a_scene_goes_on_without_a_gap() {
        for (scene, frames, channels) in ROUNDS {
            let mut now = None;
            let voice = Voice::Recording(scene);
            let level = start(&mut now, voice.clone(), 1.0);
            let mut sound = Loop {
                file: read_again_and_again(scene).unwrap(),
                level,
            };
            let second = 44_100 * channels;
            // From before the end of a round to after its start, and no moment of it is silent.
            let before = (frames / 44_100 - 2) * second;
            let all: Vec<f32> = sound.by_ref().skip(before).take(5 * second).collect();
            assert_eq!(all.len(), 5 * second);
            assert!(all.chunks(second / 10).all(|part| loudest(part) > 0.004));
            assert!(loudest(&all) < 0.9, "{scene:?}");
            assert!(!aim(&mut now, Some(voice), 0.5, false), "it goes on");
            assert!(!aim(&mut now, None, 1.0, false));
            assert!(sound.by_ref().count() < 10 * second, "it fades out");
        }
    }

    #[test]
    fn an_alert_tells_the_cues_apart_and_ends_before_the_speakers_close() {
        for sound in midmari_core::sound::BUILT_IN {
            let cues = [Cue::Prepare, Cue::Focus, Cue::Rest, Cue::Finish];
            let all = cues.map(|cue| chime(cue, sound, 1.0));
            for (k, one) in all.iter().enumerate() {
                assert!((one.len() as f32) < IDLE.as_secs_f32() * RATE.get() as f32);
                assert!(all[k + 1..].iter().all(|other| other != one));
            }
        }
    }

    #[test]
    fn a_quiet_scene_comes_back() {
        let mut now = None;
        let mut rain = raining(start(&mut now, RAIN, 1.0));
        let rate = 2 * RATE.get() as usize;
        rain.by_ref().take(3 * rate).for_each(drop);
        assert!(!aim(&mut now, Some(RAIN), 1.0, true));
        let silent: Vec<f32> = rain.by_ref().skip(8 * rate).take(rate).collect();
        assert!(loudest(&silent) < 0.001);
        let goes_on = silent.len() == rate;
        assert_eq!(goes_on, platform::SOUND_KEEPS_ALIVE);
        assert_eq!(aim(&mut now, Some(RAIN), 1.0, false), !goes_on);
        let mut rain = match goes_on {
            true => rain,
            false => raining(Level::new(
                now.as_ref().unwrap().target.clone(),
                Arc::default(),
            )),
        };
        assert!(loudest(&rain.by_ref().take(3 * rate).collect::<Vec<_>>()) > 0.01);
    }

    #[test]
    fn the_same_sound_goes_on() {
        let file = |name: &str| Some(Voice::File(name.into()));
        let mut now = None;
        let _level = start(&mut now, file("a.mp3").unwrap(), 1.0);
        assert!(
            !aim(&mut now, file("a.mp3"), 0.5, false),
            "only its volume changes"
        );
        assert_eq!(lock(&now.as_ref().unwrap().target).volume, 0.25);
        assert!(!aim(&mut now, None, 1.0, false), "a pause fades it out");
        assert!(
            !aim(&mut now, file("a.mp3"), 1.0, false),
            "and it was not gone yet"
        );
        let before = now.as_ref().unwrap().target.clone();
        assert!(aim(&mut now, file("b.mp3"), 1.0, false));
        assert_eq!(lock(&before).volume, 0.0, "the one before fades out");
        let rain = voice(&Under::Scene(Scene::RainyRoom));
        assert!(aim(&mut now, rain.clone(), 1.0, false));
        assert!(!aim(&mut now, rain, 0.5, false), "the same rain goes on");
        let train = voice(&Under::Scene(Scene::NightTrain));
        assert!(aim(&mut now, train, 1.0, false), "and a train starts");
    }

    /// A folder with a sound of this length, on two channels. It goes when the test ends.
    struct Tone(PathBuf);

    const TONE_RATE: usize = 8000;

    impl Tone {
        fn new(secs: f32) -> Self {
            let folder = std::env::temp_dir().join(crate::storage::new_id());
            std::fs::create_dir_all(&folder).unwrap();
            let samples = (secs * TONE_RATE as f32) as usize * 2;
            let bytes = samples as u32 * 2;
            let mut wav = Vec::new();
            wav.extend(b"RIFF");
            wav.extend((36 + bytes).to_le_bytes());
            wav.extend(b"WAVEfmt ");
            wav.extend(16_u32.to_le_bytes());
            for word in [1_u16, 2] {
                wav.extend(word.to_le_bytes());
            }
            wav.extend((TONE_RATE as u32).to_le_bytes());
            wav.extend((TONE_RATE as u32 * 4).to_le_bytes());
            for word in [4_u16, 16] {
                wav.extend(word.to_le_bytes());
            }
            wav.extend(b"data");
            wav.extend(bytes.to_le_bytes());
            for k in 0..samples {
                let high = (k / 2) % 16 < 8;
                wav.extend((if high { 16_000_i16 } else { -16_000 }).to_le_bytes());
            }
            std::fs::write(folder.join("tone.wav"), wav).unwrap();
            Self(folder)
        }

        fn path(&self) -> PathBuf {
            self.0.join("tone.wav")
        }
    }

    impl Drop for Tone {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_file_under_a_scene_starts_again_at_its_end() {
        let tone = Tone::new(0.25);
        let mut now = None;
        let level = start(&mut now, Voice::File(tone.path()), 1.0);
        let file = read(&tone.path(), DecoderBuilder::build_looped).unwrap();
        let mut sound = Loop { file, level };
        assert_eq!(
            (sound.channels().get(), sound.sample_rate().get()),
            (2, 8000)
        );
        let second = TONE_RATE * 2;
        let later: Vec<f32> = sound.by_ref().skip(5 * second).take(second).collect();
        assert_eq!(later.len(), second, "it is far past the end of the file");
        assert!((0.2..0.3).contains(&loudest(&later)));
        assert!(!aim(&mut now, None, 1.0, false));
        assert!(sound.by_ref().count() < 10 * second, "it fades out");
        assert_eq!(sound.count(), 0, "and it stays silent");
    }

    #[test]
    fn a_long_file_for_an_alert_ends_early() {
        let tone = Tone::new(10.0);
        let last: Arc<AtomicU32> = Arc::new(1.into());
        let clip = || {
            let file = read(&tone.path(), DecoderBuilder::build).unwrap();
            Clip::new(file, 1.0, (1, last.clone()), Arc::default())
        };
        let second = TONE_RATE * 2;
        let samples: Vec<f32> = clip().collect();
        assert!(samples.len().abs_diff(6 * second) < second / 10);
        assert!(loudest(&samples[..second]) > 0.2);
        assert!(loudest(&samples[samples.len() - 20..]) < 0.01);
        let mut clip = clip();
        assert_eq!(clip.by_ref().take(second).count(), second);
        last.store(2, Ordering::Relaxed);
        assert!(clip.count() < second / 2, "the next alert ends it");
    }

    #[test]
    fn a_file_that_is_no_sound_is_refused() {
        let tone = Tone::new(0.1);
        assert!(can_play(&tone.path()));
        let text = tone.0.join("notes.mp3");
        std::fs::write(&text, "These are only words.").unwrap();
        assert!(!can_play(&text));
        assert!(!can_play(&tone.0.join("gone.wav")));
    }
}
