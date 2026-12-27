//! Original `.SPL` sound effects, read at startup from the disk image through
//! `disc-assets`, and the front end's share of when they start.
//!
//! Each of the image's 11 `*.SPL` files is headerless signed 8-bit mono PCM
//! ending in one zero byte, the value the original's streamer stops on
//! (`openspec/changes/archive/2026-12-27-original-audio/design.md`). The true contents are not
//! the bytes at the directory's declared offset, which is why this module
//! does not read `assets/original/` (`docs/loriciel-formats.md` §6). Each
//! sample goes through the original's volume table ([`mixer`]) and is wrapped
//! in an in-memory WAV container so macroquad's `audio` feature can decode it.
//! Nothing derived is written to disk.
//!
//! # One voice
//!
//! The original has one voice with a priority per start; [`mixer::Slot`] keeps
//! it, and [`Sfx::tick`] counts its time in simulation ticks.
//!
//! # Which sample, and when
//!
//! `disc-core` decides: it reports [`Event::Sound`] each time the original
//! would reach a start site, and [`Sfx::play_events`] plays exactly those. The
//! samples are those of the original's large-memory set ([`Cue::sample`]).
//! `DIC13` is never started by the original.
//!
//! # Music
//!
//! The opening's tune is not a file of the image but a player in
//! `LAUNCHER.HA`, ported in [`music`]. One pass is rendered at [`load`] and
//! played round while [`Sfx::set_music`] says so; only the opening does.
//!
//! # No sound device
//!
//! macroquad starts its audio thread with the window, and that thread panics
//! if it cannot open a device; every later call then prints that it died.
//! [`run_silent_without_a_device`] holds the thread where it failed instead,
//! so one line is printed and the sounds go nowhere.
//!
//! # Missing image
//!
//! [`load`] fails if the image, the table or one of the samples cannot be
//! read; there is no substitute source. A sample macroquad cannot decode is
//! logged and its cue stays silent.

mod mixer;
mod music;

use std::cell::RefCell;
use std::rc::Rc;

use disc_assets::{AssetError, DiskImage, MusicData};
use disc_core::{Cue, Event};
use macroquad::audio::{
    PlaySoundParams, Sound, load_sound_from_bytes, play_sound, play_sound_once, stop_sound,
};

use mixer::{OUTPUT_HZ, Slot, VolumeTable};

/// Every sample file of the disk; [`Cue::sample`] indexes it.
const SAMPLE_FILES: [&str; 11] = [
    "CHUTE.SPL",
    "DESDALLE.SPL",
    "IMPACT.SPL",
    "LAUNCH.SPL",
    "MORT.SPL",
    "PARADE.SPL",
    "VICTOIRE.SPL",
    "GONG.SPL",
    "TOUCHDEF.SPL",
    "VITRE15K.SPL",
    "DIC13.SPL",
];
/// The true contents of every sample file, in [`SAMPLE_FILES`] order.
fn read_samples(image: &DiskImage) -> Result<Vec<(&'static str, Vec<u8>)>, AssetError> {
    SAMPLE_FILES
        .iter()
        .map(|&name| Ok((name, image.file(name)?)))
        .collect()
}

/// The cue's sample as an index into [`SAMPLE_FILES`].
fn index_of(cue: Cue) -> Option<usize> {
    let stem = cue.sample();
    SAMPLE_FILES
        .iter()
        .position(|name| name.strip_suffix(".SPL") == Some(stem))
}

/// The one voice and how many values each sample has.
#[derive(Debug, Default)]
struct Voice {
    slot: Slot,
    values: [usize; SAMPLE_FILES.len()],
    /// The sample last handed to the mixer.
    playing: Option<usize>,
    /// The tune is playing.
    music: bool,
}

impl Voice {
    /// The sample to start for `cue`, or `None` if a higher priority holds the
    /// voice.
    fn request(&mut self, cue: Cue) -> Option<usize> {
        let sample = index_of(cue)?;
        self.slot
            .start(cue.priority(), self.values[sample])
            .then_some(sample)
    }
}

/// The samples, converted once at startup, and the voice that plays them.
/// Clones share the voice. A sample is `None` when it failed to decode, or in
/// [`Sfx::default`].
#[derive(Clone, Default)]
pub struct Sfx {
    sounds: [Option<Sound>; SAMPLE_FILES.len()],
    voice: Rc<RefCell<Voice>>,
    /// One pass of the tune.
    music: Option<Sound>,
}

impl Sfx {
    /// Play what one tick of the simulation reported, in its order.
    pub fn play_events(&self, events: &[Event]) {
        for event in events {
            if let Event::Sound(cue) = *event {
                self.play(cue);
            }
        }
    }

    /// Start `cue`'s sample, cutting the one playing, unless that one has a
    /// higher priority.
    pub fn play(&self, cue: Cue) {
        let mut voice = self.voice.borrow_mut();
        let Some(sample) = voice.request(cue) else {
            return;
        };
        self.stop(voice.playing.replace(sample));
        if let Some(sound) = &self.sounds[sample] {
            play_sound_once(sound);
        }
    }

    /// One simulation tick of the playing sample passes. Call before the
    /// tick's cues.
    pub fn tick(&self) {
        self.voice.borrow_mut().slot.tick();
    }

    /// Start the tune from its beginning, looping, or cut it. Nothing to do
    /// if it already does that.
    pub fn set_music(&self, on: bool) {
        if std::mem::replace(&mut self.voice.borrow_mut().music, on) == on {
            return;
        }
        let Some(tune) = &self.music else { return };
        if on {
            let looped = PlaySoundParams {
                looped: true,
                volume: 1.0,
            };
            play_sound(tune, looped);
        } else {
            stop_sound(tune);
        }
    }

    /// Whether the tune was last told to play.
    #[cfg(test)]
    pub fn music_on(&self) -> bool {
        self.voice.borrow().music
    }

    /// Whether a sample is still playing (`$6c5b`). Its interrupts slow what
    /// the program draws meanwhile, which the wipe after a match shows.
    #[must_use]
    pub fn busy(&self) -> bool {
        self.voice.borrow().slot.busy()
    }

    /// Cut whatever plays and free the voice.
    pub fn silence(&self) {
        let mut voice = self.voice.borrow_mut();
        voice.slot.clear();
        self.stop(voice.playing.take());
    }

    fn stop(&self, sample: Option<usize>) {
        if let Some(sound) = sample.and_then(|s| self.sounds[s].as_ref()) {
            stop_sound(sound);
        }
    }
}

/// Is a panic at `file` the audio backend failing to set up or keep its
/// device? The path is quad-snd's ALSA backend, the one used on Linux and BSD.
fn is_audio_backend(file: &str) -> bool {
    file.ends_with("alsa_snd.rs") && file.contains("quad-snd")
}

/// Install the panic hook of the module's "No sound device". Call before the
/// window opens. Other panics go to the hook already there.
pub fn run_silent_without_a_device() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if info.location().is_some_and(|l| is_audio_backend(l.file())) {
            let why = info.payload_as_str().unwrap_or("the audio thread failed");
            eprintln!("disc-app: audio: no sound device ({why}); running silent");
            // The hook does not return, so the thread never unwinds and its
            // end of the mixer's channel stays open: sends go on succeeding.
            loop {
                std::thread::park();
            }
        }
        previous(info);
    }));
}

/// `--dump-music <file.wav> [seconds]`: write the tune as it is played, by
/// default one pass, to a WAV file and print its levels. `None` if `args` does
/// not ask for it. The file is the original's music: not to be committed.
pub fn dump_music(
    mut args: impl Iterator<Item = String>,
    image: &DiskImage,
) -> Option<Result<(), String>> {
    args.find(|a| a == "--dump-music")?;
    Some((|| {
        let usage = "usage: --dump-music <file.wav> [seconds]";
        let path = args.next().ok_or(usage)?;
        let data = MusicData::load(image)?;
        let samples = match args.next() {
            Some(n) => music::seconds(&data, n.parse().map_err(|_| usage)?)?,
            None => music::pass(&data)?,
        };
        let peak = samples.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
        let squares: u64 = samples
            .iter()
            .map(|&s| u64::from(s.unsigned_abs()).pow(2))
            .sum();
        let rms = (squares as f64 / samples.len().max(1) as f64).sqrt();
        std::fs::write(&path, wav16(&samples, OUTPUT_HZ)).map_err(|e| format!("{path}: {e}"))?;
        println!(
            "{path}: {} samples at {OUTPUT_HZ} Hz, peak {peak}, rms {rms:.1}",
            samples.len()
        );
        Ok(())
    })())
}

/// Read the volume table and every sample from `image` and convert them, and
/// render the tune. Call
/// once, before the first match starts.
pub async fn load(image: &DiskImage) -> Result<Sfx, String> {
    let memory = image.resident_image().map_err(|e| e.to_string())?;
    let table = VolumeTable::from_memory(&memory)
        .ok_or_else(|| "the program has no volume table at $8410".to_string())?;
    let mut sfx = Sfx::default();
    let samples = read_samples(image).map_err(|e| e.to_string())?;
    for (i, (name, raw)) in samples.iter().enumerate() {
        let body = mixer::body(raw);
        sfx.voice.borrow_mut().values[i] = body.len();
        let wav = wav16(&mixer::convert(body, &table), OUTPUT_HZ);
        match load_sound_from_bytes(&wav).await {
            Ok(sound) => sfx.sounds[i] = Some(sound),
            Err(err) => eprintln!(
                "disc-app: audio: {name} failed to decode ({err:?}); this sample will be silent"
            ),
        }
    }
    let tune = music::pass(&MusicData::load(image)?)?;
    match load_sound_from_bytes(&wav16(&tune, OUTPUT_HZ)).await {
        Ok(sound) => sfx.music = Some(sound),
        Err(err) => eprintln!("disc-app: audio: the music failed to decode ({err:?}); silent"),
    }
    Ok(sfx)
}

/// Wrap signed 16-bit mono PCM as a WAV file at `rate` Hz, in memory.
fn wav16(samples: &[i16], rate: u32) -> Vec<u8> {
    let pcm16: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    const BITS_PER_SAMPLE: u16 = 16;
    const CHANNELS: u16 = 1;
    let block_align: u16 = CHANNELS * BITS_PER_SAMPLE / 8;
    let byte_rate: u32 = rate * u32::from(block_align);
    #[allow(clippy::cast_possible_truncation)]
    let data_len = pcm16.len() as u32;

    let mut buf = Vec::with_capacity(44 + pcm16.len());
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_len).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&CHANNELS.to_le_bytes());
    buf.extend_from_slice(&rate.to_le_bytes());
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    buf.extend_from_slice(&block_align.to_le_bytes());
    buf.extend_from_slice(&BITS_PER_SAMPLE.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_len.to_le_bytes());
    buf.extend_from_slice(&pcm16);
    buf
}

#[cfg(test)]
mod tests {
    use super::*;
    use disc_core::PlayerId;
    use sha2::{Digest, Sha256};

    #[test]
    fn wav_header_is_well_formed_and_the_values_are_kept() {
        let samples = [0_i16, 256, -256, -32768, 32512];
        let wav = wav16(&samples, 8000);

        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(u16::from_le_bytes([wav[20], wav[21]]), 1, "PCM format tag");
        assert_eq!(u16::from_le_bytes([wav[22], wav[23]]), 1, "mono");
        assert_eq!(
            u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]),
            8000
        );
        assert_eq!(
            u16::from_le_bytes([wav[34], wav[35]]),
            16,
            "bits per sample"
        );
        assert_eq!(&wav[36..40], b"data");

        let data_len = u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]) as usize;
        assert_eq!(data_len, samples.len() * 2);
        let pcm = &wav[44..44 + data_len];
        for (i, &w) in samples.iter().enumerate() {
            let got = i16::from_le_bytes([pcm[i * 2], pcm[i * 2 + 1]]);
            assert_eq!(got, w, "sample {i}");
        }
    }

    /// What the app loads is each sample's true contents: length and SHA-256
    /// equal to the reference made by the Python decoder
    /// (`crates/disc-assets/tests/reference_hashes.provenance.md`).
    #[test]
    fn loaded_samples_match_the_reference() {
        let image = DiskImage::open(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/disch/DSC"
        ))
        .expect("the tracked image parses");
        let samples = read_samples(&image).expect("every sample reads");
        let mut checked = 0;
        for line in include_str!("../../disc-assets/tests/reference_hashes.txt").lines() {
            let mut fields = line.split_whitespace();
            let Some(name) = fields.next().filter(|n| n.ends_with(".SPL")) else {
                continue;
            };
            let len: usize = fields.next().expect("length").parse().expect("number");
            let hash = fields.next().expect("sha256");
            let (_, data) = samples
                .iter()
                .find(|(n, _)| *n == name)
                .unwrap_or_else(|| panic!("{name} is not loaded"));
            assert_eq!(data.len(), len, "{name} length");
            let got: String = Sha256::digest(data)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            assert_eq!(got, hash, "{name} contents");
            checked += 1;
        }
        assert_eq!(checked, 11);
        assert_eq!(samples.len(), 11);
    }

    fn voice() -> Voice {
        let image = DiskImage::open(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/disch/DSC"
        ))
        .expect("the tracked image parses");
        let mut voice = Voice::default();
        for (i, (_, data)) in read_samples(&image).expect("reads").iter().enumerate() {
            voice.values[i] = mixer::body(data).len();
        }
        voice
    }

    #[test]
    fn every_cue_has_a_loaded_sample() {
        let v = voice();
        for who in [PlayerId::One, PlayerId::Two] {
            for cue in [
                Cue::Throw,
                Cue::Rebound,
                Cue::TileHit,
                Cue::TileDestroyed,
                Cue::Struck,
                Cue::Barrier,
                Cue::Parry,
                Cue::Fall(who),
                Cue::KnockedOut,
                Cue::Victory(who),
                Cue::TimeUp,
            ] {
                let sample = index_of(cue).unwrap_or_else(|| panic!("{cue:?}"));
                assert!(v.values[sample] > 0, "{cue:?}");
            }
        }
    }

    const DESDALLE: usize = 1;

    #[test]
    fn a_hit_during_a_destruction_is_silent() {
        let mut v = voice();
        assert_eq!(v.request(Cue::TileDestroyed), Some(DESDALLE));
        v.slot.tick();
        assert_eq!(v.request(Cue::TileHit), None);
        assert_eq!(v.request(Cue::Throw), None);
    }

    /// `sound_starts.provenance.md`: the opponent's victory sample is dropped
    /// while player one's death sample plays.
    #[test]
    fn player_ones_death_drops_the_opponents_victory() {
        let mut v = voice();
        assert_eq!(v.request(Cue::Struck), index_of(Cue::Struck));
        assert_eq!(v.request(Cue::KnockedOut), index_of(Cue::KnockedOut));
        assert_eq!(v.request(Cue::Victory(PlayerId::Two)), None);
        let mut v = voice();
        assert_eq!(
            v.request(Cue::Fall(PlayerId::Two)),
            index_of(Cue::Fall(PlayerId::Two))
        );
        assert_eq!(
            v.request(Cue::Victory(PlayerId::One)),
            index_of(Cue::Victory(PlayerId::One))
        );
    }

    #[test]
    fn only_the_audio_backends_panics_are_held() {
        assert!(is_audio_backend(
            "/home/u/.cargo/registry/src/index.crates.io-0/quad-snd-0.2.8/src/alsa_snd.rs"
        ));
        assert!(!is_audio_backend("crates/disc-app/src/audio.rs"));
        assert!(!is_audio_backend("crates/disc-app/src/alsa_snd.rs"));
    }

    /// With nothing loaded, as in `Sfx::default`, a cue plays nothing and the
    /// voice stays free.
    #[test]
    fn playing_an_unloaded_cue_is_a_silent_no_op() {
        let sfx = Sfx::default();
        sfx.play(Cue::TimeUp);
        sfx.tick();
        sfx.silence();
        assert!(!sfx.voice.borrow().slot.busy());
    }
}
