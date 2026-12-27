//! Original `.SPL` sound effects, read at startup from the disk image through
//! `disc-assets`.
//!
//! Each of the image's 11 `*.SPL` files is headerless signed 8-bit mono PCM
//! ending in one zero byte, the value the original's streamer stops on
//! (`openspec/changes/original-audio/design.md`). The true contents are not
//! the bytes at the directory's declared offset, which is why this module
//! does not read `assets/original/` (`docs/loriciel-formats.md` §6). Each
//! sample is wrapped in an in-memory WAV container (`sample * 256`, exact) so
//! macroquad's `audio` feature can decode it. Nothing derived is written to
//! disk.
//!
//! # The event mapping
//!
//! Nine of the eleven samples map to something `disc-core`/this crate's own
//! `round.rs` can actually observe. Two (`DIC13`, `VITRE15K`) are
//! undocumented (`dscfs`'s own `EVENT_MAP` calls them "unknown") and are
//! loaded but never cued -- see [`Cue`]'s doc for exactly which state each
//! wired sample fires on and why.
//!
//! # Sample rate
//!
//! [`RATE_HZ`] is the original's replay rate for these samples: Timer A with
//! prescaler 4 and data 124, 2457600 / 4 / 124 = 4954.8 values per second
//! (`openspec/changes/original-audio`, requirement "Replay rate").
//!
//! The volume table, the one-voice priority and the true trigger points are
//! not applied here; they belong to that change.
//!
//! # Missing image
//!
//! [`load`] fails if the image or one of its samples cannot be read; there is
//! no substitute source. A sample macroquad cannot decode is logged and its
//! cue stays silent.

use disc_assets::{AssetError, DiskImage};
use macroquad::audio::{Sound, load_sound_from_bytes, play_sound_once};

/// The original's replay rate, rounded to a whole number for the WAV header.
/// See the module doc.
const RATE_HZ: u32 = 4955;

/// Every sample file of the disk. `DIC13` and `VITRE15K` are read but not
/// cued.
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

/// One event this crate can trigger a sample for.
///
/// Four map onto real `disc-core::Event`s returned by
/// [`disc_core::GameState::tick`] (`Serve`/`Block`/`TileDestroyed`/`Impact`);
/// the rest are edge-detected in `main.rs`/`round.rs` against state this
/// crate already tracks for its own bookkeeping -- `disc-core` itself does
/// not model death, round-over or win/loss (`round.rs`'s own module doc), so
/// there is no core event to hang them off. None of this is a decode of
/// which ST code site queues which sample; it is this crate's own policy for
/// when each ALREADY-DECODED sample is a reasonable fit, exactly the same
/// status as `round.rs`'s other app-level policy choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cue {
    /// `LAUNCH.SPL`. `disc_core::Event::DiscServed`, or
    /// `MatchState::serve_workaround` putting a disc in play (the workaround
    /// calls `disc-core`'s own `disc::serve` directly, bypassing the event
    /// list -- see that method's doc).
    Serve,
    /// `PARADE.SPL`. `disc_core::Event::DiscReflected` -- a disc turning
    /// around (`disc::reflect`, `$a606`). "Block" is dscfs's own
    /// `EVENT_MAP` gloss for `PARADE`; a reflected disc is the one thing
    /// this crate's event stream reports that plausibly fits it.
    Block,
    /// `DESDALLE.SPL`. `disc_core::Event::TileDestroyed` -- direct, exact
    /// match to dscfs's own `EVENT_MAP` gloss.
    TileDestroyed,
    /// `IMPACT.SPL`. `disc_core::Event::TileDamaged` -- a disc struck a
    /// cell and reduced its HP without destroying it: the literal "disc
    /// impact" dscfs's own `EVENT_MAP` gloss names.
    Impact,
    /// `MORT.SPL`. A player's `state_index` entering
    /// `disc_core::player::STATE_DEAD`, edge-detected against the previous
    /// tick's state (same edge `round::Match::observe`'s own `was_dead`
    /// tracks, read independently here so the cue fires the tick death
    /// actually happens rather than the tick `observe` tallies it).
    Death,
    /// `VICTOIRE.SPL`. `round::Phase` transitioning into `GameOver`.
    Win,
    /// `GONG.SPL`. A fresh round being dealt (`round::Phase::RoundOver` ->
    /// `Playing`), including the first round of a new match.
    Round,
    /// `TOUCHDEF.SPL`. A player's `state_index` entering
    /// `disc_core::player::STATE_INTERCEPT` or `STATE_CATCH19` -- the two
    /// states `player.rs`'s own animation tables name as a defensive catch
    /// (`ANIM_INTERCEPT`/`ANIM_P1_CATCH19_COMMIT` docs), the closest fit on
    /// hand to dscfs's "hit_defended" gloss.
    DefendedHit,
    /// `CHUTE.SPL`. A player's `state_index` entering
    /// `disc_core::player::STATE_STRUCK_DOWN` or `STATE_STRUCK_UP` -- a
    /// knock-down, the closest fit on hand to dscfs's "fall" gloss.
    Fall,
}

/// The cued samples, decoded once at startup. `None` when a sample failed to
/// decode, or in [`Sfx::default`].
#[derive(Clone, Default)]
pub struct Sfx {
    launch: Option<Sound>,
    parade: Option<Sound>,
    desdalle: Option<Sound>,
    impact: Option<Sound>,
    mort: Option<Sound>,
    victoire: Option<Sound>,
    gong: Option<Sound>,
    touchdef: Option<Sound>,
    chute: Option<Sound>,
}

impl Sfx {
    /// Play `cue`'s sample once, or do nothing if it never loaded.
    pub fn play(&self, cue: Cue) {
        let sound = match cue {
            Cue::Serve => &self.launch,
            Cue::Block => &self.parade,
            Cue::TileDestroyed => &self.desdalle,
            Cue::Impact => &self.impact,
            Cue::Death => &self.mort,
            Cue::Win => &self.victoire,
            Cue::Round => &self.gong,
            Cue::DefendedHit => &self.touchdef,
            Cue::Fall => &self.chute,
        };
        if let Some(sound) = sound {
            play_sound_once(sound);
        }
    }
}

/// Read every sample from `image` and decode the cued ones. Call once, before
/// the first match starts.
pub async fn load(image: &DiskImage) -> Result<Sfx, AssetError> {
    let mut sfx = Sfx::default();
    for (name, raw) in read_samples(image)? {
        let slot = match name {
            "LAUNCH.SPL" => &mut sfx.launch,
            "PARADE.SPL" => &mut sfx.parade,
            "DESDALLE.SPL" => &mut sfx.desdalle,
            "IMPACT.SPL" => &mut sfx.impact,
            "MORT.SPL" => &mut sfx.mort,
            "VICTOIRE.SPL" => &mut sfx.victoire,
            "GONG.SPL" => &mut sfx.gong,
            "TOUCHDEF.SPL" => &mut sfx.touchdef,
            "CHUTE.SPL" => &mut sfx.chute,
            _ => continue,
        };
        match load_sound_from_bytes(&spl_to_wav16(&raw, RATE_HZ)).await {
            Ok(sound) => *slot = Some(sound),
            Err(err) => eprintln!(
                "disc-app: audio: {name} failed to decode ({err:?}); this cue will be silent"
            ),
        }
    }
    Ok(sfx)
}

/// Wrap headerless signed 8-bit mono PCM as a 16-bit-per-sample mono WAV
/// file at `rate` Hz, in memory. Mirrors
/// `crates/disc-tools/src/bin/dscfs.rs`'s `pcm8_to_wav16` byte for byte
/// (same scale-up, same chunk layout) -- duplicated rather than imported so
/// `disc-app` does not have to pull in `disc-tools`' dependency tree (clap
/// etc.) for one WAV header, matching this crate's own "the only dependency"
/// policy in `Cargo.toml`.
fn spl_to_wav16(samples: &[u8], rate: u32) -> Vec<u8> {
    let mut pcm16 = Vec::with_capacity(samples.len() * 2);
    for &b in samples {
        let s16 = i16::from(b as i8) * 256;
        pcm16.extend_from_slice(&s16.to_le_bytes());
    }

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

    /// The WAV container this module builds must be byte-identical to
    /// `dscfs`'s own `pcm8_to_wav16` for the same input -- both exist so
    /// `disc-app` never shells out to `dscfs`, but they must still agree.
    #[test]
    fn wav_header_is_well_formed_and_scale_up_is_exact() {
        let samples = [0x00_u8, 0x01, 0xFF, 0x80, 0x7F];
        let wav = spl_to_wav16(&samples, 8000);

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
        // 0x00 -> 0, 0x01 -> 256, 0xFF (-1) -> -256, 0x80 (-128) -> -32768,
        // 0x7F (127) -> 32512 -- exact *256, no clipping or rounding.
        let want: [i16; 5] = [0, 256, -256, -32768, 32512];
        for (i, &w) in want.iter().enumerate() {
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

    /// A cue with nothing loaded must not panic.
    #[test]
    fn playing_an_unloaded_cue_is_a_silent_no_op() {
        let sfx = Sfx::default();
        for cue in [
            Cue::Serve,
            Cue::Block,
            Cue::TileDestroyed,
            Cue::Impact,
            Cue::Death,
            Cue::Win,
            Cue::Round,
            Cue::DefendedHit,
            Cue::Fall,
        ] {
            sfx.play(cue); // must not panic
        }
    }
}
