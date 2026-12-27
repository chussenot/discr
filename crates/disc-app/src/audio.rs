//! Original `.SPL` sound effects, read at startup from the disk image through
//! `disc-assets`, and the front end's share of when they start.
//!
//! Each of the image's 11 `*.SPL` files is headerless signed 8-bit mono PCM
//! ending in one zero byte, the value the original's streamer stops on
//! (`openspec/changes/original-audio/design.md`). The true contents are not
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
//! The samples and priorities are those of the original's large-memory set,
//! measured at its start sites (`tests/fixtures/sound_starts.provenance.md`).
//! `disc-core` does not report sounds yet (`original-audio` group 4), so the
//! front end cues only what it can already see: [`event_cue`], [`state_cues`]
//! and, in `main.rs`, the throw and the end of a round. Unheard for now:
//! rebounds ([`Cue::Rebound`]), the bonus mark ([`Cue::Bonus`]), the parry
//! (`disc-core` has [`Event::DiscReflected`] but never emits it in play), time
//! up ([`Cue::TimeUp`], the app has no clock) and a hit on a player that
//! neither costs energy nor knocks them down. `DIC13` is never started by the
//! original.
//!
//! # Missing image
//!
//! [`load`] fails if the image, the table or one of the samples cannot be
//! read; there is no substitute source. A sample macroquad cannot decode is
//! logged and its cue stays silent.

mod mixer;

use std::cell::RefCell;
use std::rc::Rc;

use disc_assets::{AssetError, DiskImage};
use disc_core::player::{STATE_DEAD, STATE_STRUCK_DOWN, STATE_STRUCK_UP};
use disc_core::tile::WALK_COPY_OFFSET;
use disc_core::{Event, Player, PlayerId};
use macroquad::audio::{Sound, load_sound_from_bytes, play_sound_once, stop_sound};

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
const CHUTE: usize = 0;
const DESDALLE: usize = 1;
const IMPACT: usize = 2;
const LAUNCH: usize = 3;
const MORT: usize = 4;
const PARADE: usize = 5;
const VICTOIRE: usize = 6;
const GONG: usize = 7;
const TOUCHDEF: usize = 8;
const VITRE15K: usize = 9;

/// The true contents of every sample file, in [`SAMPLE_FILES`] order.
fn read_samples(image: &DiskImage) -> Result<Vec<(&'static str, Vec<u8>)>, AssetError> {
    SAMPLE_FILES
        .iter()
        .map(|&name| Ok((name, image.file(name)?)))
        .collect()
}

/// One reason the original starts a sample. `PlayerId::One` is the player of a
/// one-player match, `Two` the opponent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// A disc is thrown (`$a894`, `$a972`).
    Throw,
    /// A disc rings off a wall and no tile takes it (`$a6e8`).
    #[allow(dead_code, reason = "no event yet: original-audio group 4")]
    Rebound,
    /// A back wall tile takes a hit and stays (`$a0de`, `$a3d8`).
    TileHit,
    /// A back wall tile is destroyed (`$a0a4`, `$a372`).
    TileDestroyed,
    /// A disc strikes a player (`$1115e`, `$c996`).
    Struck,
    /// A disc hits the bonus mark (`$9baa`, `$9c1c`).
    #[allow(dead_code, reason = "no event yet: original-audio group 4")]
    Bonus,
    /// A shield turns a disc back (`$11086`, `$c8d4`).
    Parry,
    /// A player loses their footing (`$105c2`-`$10f92`, `$bebe`-`$c7e0`).
    Fall(PlayerId),
    /// Player one is knocked out (`$f190`). The opponent has no such sound.
    KnockedOut,
    /// A player wins (`$f144`, `$abf0`).
    Victory(PlayerId),
    /// The match clock runs out (`$9792`).
    #[allow(dead_code, reason = "the app has no match clock yet")]
    TimeUp,
}

impl Cue {
    /// The sample, as an index into [`SAMPLE_FILES`], and the priority the
    /// start site tests against `$6c5c`.
    const fn sample(self) -> (usize, u8) {
        match self {
            Cue::Throw => (LAUNCH, 1),
            Cue::Rebound => (VITRE15K, 1),
            Cue::TileHit => (IMPACT, 1),
            Cue::TileDestroyed => (DESDALLE, 3),
            Cue::Struck | Cue::Bonus => (TOUCHDEF, 1),
            Cue::Parry => (PARADE, 1),
            Cue::Fall(PlayerId::One) => (CHUTE, 5),
            Cue::Fall(PlayerId::Two) => (CHUTE, 4),
            Cue::KnockedOut => (MORT, 5),
            Cue::Victory(PlayerId::One) => (VICTOIRE, 5),
            Cue::Victory(PlayerId::Two) => (VICTOIRE, 4),
            Cue::TimeUp => (GONG, 6),
        }
    }
}

/// The cue for one `disc-core` event, if it has one.
pub fn event_cue(event: &Event) -> Option<Cue> {
    match *event {
        Event::DiscServed { .. } => Some(Cue::Throw),
        Event::DiscReflected { .. } => Some(Cue::Parry),
        Event::TileDamaged { .. } => Some(Cue::TileHit),
        // The same event comes again when the collapse ends, naming the copy
        // of the cell the movement code reads; the original is silent then.
        Event::TileDestroyed { cell } if cell <= WALK_COPY_OFFSET => Some(Cue::TileDestroyed),
        Event::PlayerFell { player } => Some(Cue::Fall(player)),
        _ => None,
    }
}

/// The cues that only show as a change of the players over one tick: a hit
/// (energy lost, or knocked down) and player one's knock-out.
pub fn state_cues(prev: &[Player; 2], cur: &[Player; 2]) -> Vec<Cue> {
    let mut cues = Vec::new();
    for (i, (prev, cur)) in prev.iter().zip(cur).enumerate() {
        let entered = |states: &[u8]| {
            states.contains(&cur.state_index) && !states.contains(&prev.state_index)
        };
        if cur.energy < prev.energy || entered(&[STATE_STRUCK_DOWN, STATE_STRUCK_UP]) {
            cues.push(Cue::Struck);
        }
        if i == 0 && entered(&[STATE_DEAD]) {
            cues.push(Cue::KnockedOut);
        }
    }
    cues
}

/// The one voice and how many values each sample has.
#[derive(Debug, Default)]
struct Voice {
    slot: Slot,
    values: [usize; SAMPLE_FILES.len()],
    /// The sample last handed to the mixer.
    playing: Option<usize>,
}

impl Voice {
    /// The sample to start for `cue`, or `None` if a higher priority holds the
    /// voice.
    fn request(&mut self, cue: Cue) -> Option<usize> {
        let (sample, priority) = cue.sample();
        self.slot
            .start(priority, self.values[sample])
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
}

impl Sfx {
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

/// Read the volume table and every sample from `image` and convert them. Call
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
        assert_eq!(v.request(Cue::Struck), Some(TOUCHDEF));
        assert_eq!(v.request(Cue::KnockedOut), Some(MORT));
        assert_eq!(v.request(Cue::Victory(PlayerId::Two)), None);
        let mut v = voice();
        assert_eq!(v.request(Cue::Fall(PlayerId::Two)), Some(CHUTE));
        assert_eq!(v.request(Cue::Victory(PlayerId::One)), Some(VICTOIRE));
    }

    #[test]
    fn events_map_to_the_original_samples() {
        assert_eq!(event_cue(&Event::DiscServed { slot: 0 }), Some(Cue::Throw));
        assert_eq!(
            event_cue(&Event::TileDamaged { cell: 3, hp: 1 }),
            Some(Cue::TileHit)
        );
        assert_eq!(
            event_cue(&Event::TileDestroyed { cell: 8 }),
            Some(Cue::TileDestroyed)
        );
        // The end of cell 8's collapse, 49 ticks later.
        assert_eq!(event_cue(&Event::TileDestroyed { cell: 16 }), None);
        assert_eq!(
            event_cue(&Event::PlayerFell {
                player: PlayerId::Two
            }),
            Some(Cue::Fall(PlayerId::Two))
        );
    }

    #[test]
    fn hits_and_the_knock_out_are_seen_from_the_players() {
        let prev = [Player {
            energy: 1,
            ..Player::default()
        }; 2];
        assert_eq!(state_cues(&prev, &prev), []);

        let mut cur = prev;
        cur[1].energy = 0;
        assert_eq!(state_cues(&prev, &cur), [Cue::Struck]);

        let mut cur = prev;
        cur[0].state_index = STATE_STRUCK_UP;
        assert_eq!(state_cues(&prev, &cur), [Cue::Struck]);

        let mut cur = prev;
        cur[0].state_index = STATE_DEAD;
        cur[1].state_index = STATE_DEAD;
        assert_eq!(state_cues(&prev, &cur), [Cue::KnockedOut]);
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
