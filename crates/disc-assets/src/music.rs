//! The data of the opening music: `LAUNCHER.HA`'s player tables and song, and
//! the tracks and samples of `DISC.ALL`. Addresses are the launcher's, loaded
//! at `$1000` (`openspec/changes/archive/2026-12-27-original-audio/design.md`, "Findings (task
//! 5.2)"). Parsing only: the player is the front end's.

use crate::{DiskImage, Segment, parse_program};

/// The program that holds the player, its tables and the song.
pub const PLAYER_FILE: &str = "LAUNCHER.HA";
/// The tune's tracks and samples.
pub const TUNE_FILE: &str = "DISC.ALL";

/// `$7dd7c`: 31 volume factors, 16.16.
const FACTORS: u32 = 0x7dd7c;
/// `$7ddfc`: instrument pointers.
const INSTRUMENTS: u32 = 0x7ddfc;
/// `$7de58`: pattern pointers.
const PATTERNS: u32 = 0x7de58;
/// `$7de76`: the song `$2d8c` plays.
const SONG: u32 = 0x7de76;
/// `$7de85`: the song's variables.
const VARIABLES: u32 = 0x7de85;
/// `$13a0`: volume for velocity / 2.
const VELOCITIES: u32 = 0x13a0;
/// `$13e0`: playback steps of 96 semitones, 16.16, the middle one unity.
const SEMITONES: u32 = 0x13e0;
/// `$1560`: what a sixteenth of a semitone adds, for 1 to 15.
const FRACTIONS: u32 = 0x1560;
/// `$1cfc`: register/value pairs for each output byte.
const OUTPUT: u32 = 0x1cfc;
/// `$2f2e`: divisor of the clip table, patched into `$1cc6`.
const CLIP_DIVISOR: u32 = 0x2f2e;

/// One key zone of an instrument: notes from `low` up play `sample` (from 1),
/// recorded at note `root`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zone {
    pub low: u8,
    pub sample: u8,
    pub root: u8,
}

/// An instrument record: its zones, then one byte added to the volume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instrument {
    pub zones: Vec<Zone>,
    pub volume: u8,
}

/// One channel of a pattern, six bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Channel {
    /// Bit 15: the channel is used; the low bits: the voices it may take.
    pub voices: u16,
    /// A song variable from 1, which names the instrument.
    pub instrument: u8,
    pub volume: u8,
    /// Bits 7-2: semitones added to each note; bits 1-0: quarters of one.
    pub shift: u8,
    /// The track, from 1.
    pub track: u8,
}

/// One four byte track event. Velocity 0 ends the note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteEvent {
    pub tick: u16,
    pub note: u8,
    pub velocity: u8,
}

/// Where a sample lies in [`MusicData::tune`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    pub offset: u32,
    pub len: u16,
}

/// Everything the player reads.
#[derive(Debug, Clone)]
pub struct MusicData {
    pub factors: [u32; 31],
    pub instruments: Vec<Instrument>,
    /// In the order of their numbers, from 1.
    pub patterns: Vec<Vec<Channel>>,
    /// The command bytes, to the `$80` that loops.
    pub song: Vec<u8>,
    pub variables: [u8; 16],
    pub velocities: [u8; 64],
    pub semitones: [u32; 96],
    pub fractions: [u16; 15],
    /// 256 entries of 8 bytes: three register/value pairs.
    pub output: Vec<u8>,
    pub clip_divisor: u16,
    pub tracks: Vec<Vec<NoteEvent>>,
    pub samples: Vec<Sample>,
    /// The whole of `DISC.ALL`: the mixer reads a sample by 16 bit offsets
    /// from its start, which can leave it.
    pub tune: Vec<u8>,
}

/// Bytes of the program by ST address, out of its segments.
struct Program<'a>(Vec<Segment<'a>>);

impl Program<'_> {
    fn bytes(&self, address: u32, len: usize) -> Result<&[u8], String> {
        self.0
            .iter()
            .find_map(|s| {
                let at = address.checked_sub(s.address)? as usize;
                s.data?.get(at..at.checked_add(len)?)
            })
            .ok_or_else(|| format!("{PLAYER_FILE}: no {len} bytes at ${address:x}"))
    }

    fn byte(&self, address: u32) -> Result<u8, String> {
        Ok(self.bytes(address, 1)?[0])
    }

    fn word(&self, address: u32) -> Result<u16, String> {
        word(self.bytes(address, 2)?, 0).ok_or_else(|| PLAYER_FILE.into())
    }

    fn long(&self, address: u32) -> Result<u32, String> {
        long(self.bytes(address, 4)?, 0).ok_or_else(|| PLAYER_FILE.into())
    }

    fn instrument(&self, at: u32) -> Result<Instrument, String> {
        let count = u32::from(self.byte(at)?);
        let zones = (0..count)
            .map(|i| {
                let z = self.bytes(at + 1 + 3 * i, 3)?;
                Ok(Zone {
                    low: z[0],
                    sample: z[1],
                    root: z[2],
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        if zones.is_empty() {
            return Err(format!("{PLAYER_FILE}: an instrument without zones"));
        }
        Ok(Instrument {
            zones,
            volume: self.byte(at + 1 + 3 * count)?,
        })
    }

    fn pattern(&self, at: u32) -> Result<Vec<Channel>, String> {
        (0..u32::from(self.word(at)?))
            .map(|i| {
                let c = self.bytes(at + 2 + 6 * i, 6)?;
                Ok(Channel {
                    voices: u16::from_be_bytes([c[0], c[1]]),
                    instrument: c[2],
                    volume: c[3],
                    shift: c[4],
                    track: c[5],
                })
            })
            .collect()
    }
}

fn word(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?))
}

fn long(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

/// The tracks and the sample table of `DISC.ALL` (`$27c4`): a word, where the
/// samples' records are; the tracks' offsets up to there; the records up to
/// the last track.
fn tune(data: &[u8]) -> Option<(Vec<Vec<NoteEvent>>, Vec<Sample>)> {
    let table = usize::from(word(data, 0)?);
    let offsets = (2..table)
        .step_by(4)
        .map(|at| long(data, at).map(|o| o as usize))
        .collect::<Option<Vec<_>>>()?;
    let tracks = offsets
        .iter()
        .map(|&start| {
            let mut events = Vec::new();
            let mut at = start;
            while word(data, at)? != 0xffff {
                events.push(NoteEvent {
                    tick: word(data, at)?,
                    note: *data.get(at + 2)?,
                    velocity: *data.get(at + 3)?,
                });
                at += 4;
            }
            Some(events)
        })
        .collect::<Option<Vec<_>>>()?;
    let samples = (table..*offsets.last()?)
        .step_by(6)
        .map(|at| {
            Some(Sample {
                offset: long(data, at)?,
                len: word(data, at + 4)?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some((tracks, samples))
}

impl MusicData {
    /// Read the player's data from the image.
    pub fn load(image: &DiskImage) -> Result<Self, String> {
        let file = |name: &str| image.file(name).map_err(|e| e.to_string());
        let program = file(PLAYER_FILE)?;
        let program = Program(parse_program(&program).map_err(|e| format!("{PLAYER_FILE}: {e}"))?);

        let mut factors = [0; 31];
        for (i, f) in (0..).zip(&mut factors) {
            *f = program.long(FACTORS + 4 * i)?;
        }
        let mut semitones = [0; 96];
        for (i, s) in (0..).zip(&mut semitones) {
            *s = program.long(SEMITONES + 4 * i)?;
        }
        let mut fractions = [0; 15];
        for (i, f) in (0..).zip(&mut fractions) {
            *f = program.word(FRACTIONS + 2 * i)?;
        }

        // The instrument pointers end where the first instrument begins.
        let first = program.long(INSTRUMENTS)?;
        let count = first.saturating_sub(INSTRUMENTS) / 4;
        let instruments = (0..count)
            .map(|i| program.instrument(program.long(INSTRUMENTS + 4 * i)?))
            .collect::<Result<_, _>>()?;

        // The song to its loop or stop, and the patterns it names.
        let mut song = Vec::new();
        let mut patterns = 0;
        let mut at = SONG;
        loop {
            let command = program.byte(at)?;
            // Command bytes and their arguments.
            let len = match command {
                0x00 | 0x80 => 1,
                0xff => 3,
                0xfe => 2,
                0x81..=0xef => 2,
                1..=0x7f => {
                    patterns = patterns.max(u32::from(command));
                    1
                }
                _ => return Err(format!("{PLAYER_FILE}: song command ${command:02x}")),
            };
            song.extend_from_slice(program.bytes(at, len)?);
            at += len as u32;
            if command == 0x00 || command == 0x80 {
                break;
            }
        }
        let patterns = (0..patterns)
            .map(|i| program.pattern(program.long(PATTERNS + 4 * i)?))
            .collect::<Result<_, _>>()?;

        let data = file(TUNE_FILE)?;
        let (tracks, samples) = tune(&data).ok_or_else(|| format!("{TUNE_FILE}: cut short"))?;

        let fixed = |address, len| program.bytes(address, len).map(<[u8]>::to_vec);
        Ok(Self {
            factors,
            instruments,
            patterns,
            song,
            variables: fixed(VARIABLES, 16)?.try_into().map_err(|_| PLAYER_FILE)?,
            velocities: fixed(VELOCITIES, 64)?.try_into().map_err(|_| PLAYER_FILE)?,
            semitones,
            fractions,
            output: fixed(OUTPUT, 256 * 8)?,
            clip_divisor: program.word(CLIP_DIVISOR)?,
            tracks,
            samples,
            tune: data,
        })
    }
}
