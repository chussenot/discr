//! The opening music: `LAUNCHER.HA`'s player, from the data on the disk image
//! ([`MusicData`]; `openspec/changes/archive/2026-12-27-original-audio/design.md`, "Findings
//! (task 5.2)"). Integers only; nothing here touches the audio device.
//!
//! # Two timers
//!
//! The **mixer** (`$25c2`, Timer A, 4800 Hz) steps four voices through signed
//! samples, two output samples an interrupt, and writes each sum to the sound
//! chip's three volume registers through the table at `$1cfc`. The
//! **sequencer** (`$1ac0`, Timer B) counts ticks, starts and ends notes and
//! reads the song. [`Player::mix`] and [`Player::tick`] are those two
//! interrupts; [`Player::next_pair`] puts them on one time line.
//!
//! What is not ported: the echo (its delay and volume stay 0 in this song) and
//! the mixer modes other than the song's, 11.

use disc_assets::MusicData;
use disc_assets::music::Instrument;

use super::mixer::{OUTPUT_HZ, VolumeTable};

/// Output samples a second: Timer A at 4800 Hz, two samples an interrupt.
pub const RATE: u32 = 9600;
/// MFP clock cycles between two mixer interrupts: prescaler 4, data 128.
pub const MIXER_PERIOD: u64 = 4 * 128;
/// Where the first sequencer tick lies on the time line, in MFP cycles from
/// the start of the mixer's timer. The recording sets it: both timers are
/// restarted by the first tick, the mixer's first
/// (`tests/fixtures/music_ticks.provenance.md`).
const PHASE: u64 = 2016;
/// Sequencer ticks a bar: the song is read only at a bar's start (`$1ad2`).
const BAR: u16 = 192;
/// Sequencer ticks of one pass of the song.
pub const PASS_TICKS: u32 = 48 * BAR as u32;
/// Voices of mixer mode 11 (`$2f7a`).
const VOICES: usize = 4;
/// The mixer mode the song asks for.
const MODE: u8 = 11;
/// No note on a channel's voice (`$ff80`).
const NO_NOTE: u16 = 0xff80;
/// Timer B's prescalers (`$137a`), from data 1 of its control register.
const PRESCALERS: [u32; 7] = [4, 10, 16, 50, 64, 100, 200];

/// MFP cycles between two sequencer ticks at `tempo` (`$1932`, `$12ac`).
fn tick_period(tempo: u16) -> u64 {
    let hz = (u32::from(tempo) * 48 / 60).max(1);
    let cycles = 2_457_600 / hz;
    let prescaler = PRESCALERS
        .into_iter()
        .find(|p| cycles / p <= 256)
        .unwrap_or(200);
    u64::from(prescaler * (cycles / prescaler))
}

/// The 32 volume tables `$1c4c` builds: table 0 is silence, table `i` scales a
/// sample by twice factor `i`.
fn volume_tables(factors: &[u32; 31]) -> Vec<[i8; 256]> {
    let mut tables = vec![[0; 256]];
    for &factor in factors {
        tables.push(std::array::from_fn(|byte| {
            let value = i32::from(byte as u8 as i8);
            let product = (2 * value.unsigned_abs()).wrapping_mul(factor);
            let signed = if value < 0 {
                product.wrapping_neg()
            } else {
                product
            };
            (signed.wrapping_add(0x8000) >> 16) as u8 as i8
        }));
    }
    tables
}

/// A voice's record at `$2f94`-`$317a` and its mixer record at `$24fc`.
#[derive(Clone, Copy, Default, PartialEq)]
struct Voice {
    busy: bool,
    note: u8,
    /// The channel that started it, from 1.
    channel: u8,
    /// Note and quarter, in sixteenths of a semitone.
    pitch: u16,
    /// The zone's note, in the same unit.
    root: u16,
    velocity_volume: u8,
    /// The position at which the sample is over.
    end: u16,
    /// Position and step, 16.16.
    position: u32,
    step: u32,
    /// The sample's offset in the tune file.
    sample: u32,
    /// The volume table.
    table: usize,
}

impl Voice {
    /// `$1c00`: the voice plays and its position is past its sample's end.
    fn run_out(&self) -> bool {
        self.busy && (self.position >> 16) as u16 >= self.end
    }
}

/// A channel record (`$2f94`, `$36` bytes).
#[derive(Clone, Default)]
struct Channel {
    active: bool,
    /// The instrument's number, 0 for none; bit 7 loops its samples.
    instrument: u8,
    volume: u8,
    semitones: i8,
    quarters: u8,
    /// Its voices and the note each holds.
    voices: Vec<(usize, u16)>,
    track: usize,
    /// The next event of the track.
    at: usize,
}

/// A note the sequencer started on a tick.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Start {
    pub tick: u16,
    /// From 1.
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub voice: u8,
}

/// The player, from its start.
#[derive(Clone)]
pub struct Player<'a> {
    data: &'a MusicData,
    tables: Vec<[i8; 256]>,
    voices: [Voice; VOICES],
    channels: Vec<Channel>,
    variables: [u8; 16],
    /// Where the song is read on, at the next bar.
    song: usize,
    /// Ticks to the next bar (`$2f92`).
    bar: u16,
    /// Channels and notes not yet ended (`$2f80`).
    pending: u16,
    /// The tick in the pattern (`$2f90`).
    clock: u16,
    /// MFP cycles between ticks, and the time of the next.
    period: u64,
    next_tick: u64,
    /// Mixer interrupts so far.
    pairs: u64,
    /// The notes the last tick started.
    #[cfg(test)]
    pub started: Vec<Start>,
}

impl<'a> Player<'a> {
    /// The player as `$1766` leaves it. An error if the data asks for what is
    /// not ported.
    pub fn new(data: &'a MusicData) -> Result<Self, String> {
        check(data)?;
        Ok(Self {
            data,
            tables: volume_tables(&data.factors),
            // Until a note, a voice reads zeros (`$1392`).
            voices: [Voice {
                sample: u32::MAX / 2,
                ..Voice::default()
            }; VOICES],
            channels: Vec::new(),
            variables: data.variables,
            song: 0,
            bar: 1,
            pending: 0,
            clock: 0,
            // `$2d86`: the launcher passes the tempo it has at `$2f30`, which
            // the song then sets to the same.
            period: tick_period(96),
            next_tick: PHASE,
            pairs: 0,
            #[cfg(test)]
            started: Vec::new(),
        })
    }

    /// The next two output bytes, after the sequencer ticks due before them.
    pub fn next_pair(&mut self) -> [u8; 2] {
        let now = (self.pairs + 1) * MIXER_PERIOD;
        while self.next_tick < now {
            self.tick();
            self.next_tick += self.period;
        }
        self.mix()
    }

    /// One mixer interrupt (`$25c2`): two output bytes.
    pub fn mix(&mut self) -> [u8; 2] {
        self.pairs += 1;
        let mut sums = [0_i32; 2];
        for voice in &mut self.voices {
            let first = voice.position.wrapping_add(voice.step);
            let second = voice.step.wrapping_add(first);
            voice.position = second;
            for (sum, position) in sums.iter_mut().zip([first, second]) {
                // The index is the integer part as a signed word.
                let at = i64::from(voice.sample) + i64::from((position >> 16) as u16 as i16);
                let byte = usize::try_from(at)
                    .ok()
                    .and_then(|at| self.data.tune.get(at))
                    .copied()
                    .unwrap_or(0);
                *sum += i32::from(self.tables[voice.table][usize::from(byte)]);
            }
        }
        // `$1ca6`: the clip table.
        let divisor = i32::from(self.data.clip_divisor);
        sums.map(|sum| (sum * 256 / divisor).clamp(-128, 127) as u8)
    }

    /// One sequencer interrupt (`$1ac0`).
    pub fn tick(&mut self) {
        self.sequence();
        self.end_samples();
    }

    /// A tick up to the sample ends: the song and the channels' events.
    fn sequence(&mut self) {
        #[cfg(test)]
        self.started.clear();
        loop {
            self.bar = self.bar.wrapping_sub(1);
            if self.bar != 0 {
                break;
            }
            self.bar = BAR;
            if self.pending != 0 || !self.read_song() {
                break;
            }
        }
        self.clock = self.clock.wrapping_add(1);
        for c in 0..self.channels.len() {
            self.play_channel(c);
        }
    }

    /// Read the song to its next pattern and start that. False at its end.
    fn read_song(&mut self) -> bool {
        let song = &self.data.song;
        let mut at = self.song;
        loop {
            match song.get(at).copied().unwrap_or(0) {
                0x00 => return false,
                0x80 => at = 0,
                0xff => {
                    let tempo = u16::from_be_bytes([song[at + 1], song[at + 2]]);
                    self.period = tick_period(tempo);
                    at += 3;
                }
                // The mixer mode: restarts Timer A.
                0xfe => at += 2,
                command @ 0x81.. => {
                    let n = usize::from(command & 0x7f) - 1;
                    if let Some(variable) = self.variables.get_mut(n) {
                        *variable = song[at + 1];
                    }
                    at += 2;
                }
                pattern => {
                    self.song = at + 1;
                    self.start_pattern(usize::from(pattern) - 1);
                    return true;
                }
            }
        }
    }

    /// `$165a`.
    fn start_pattern(&mut self, pattern: usize) {
        self.clock = u16::MAX;
        self.bar = BAR + 1;
        let data = self.data;
        let pattern = &data.patterns[pattern];
        self.channels.resize(pattern.len(), Channel::default());
        for (channel, p) in self.channels.iter_mut().zip(pattern) {
            if p.voices & 0x8000 == 0 || p.instrument == 0x80 {
                continue;
            }
            channel.instrument = p.instrument;
            if p.instrument != 0 {
                let n = usize::from(p.instrument & 0x7f) - 1;
                let number = self.variables.get(n).copied().unwrap_or(0);
                channel.instrument = number & 0x7f | p.instrument & 0x80;
            }
            if let Some(instrument) = instrument(data, channel.instrument) {
                channel.volume = p.volume.wrapping_add(instrument.volume).wrapping_sub(0x3e);
            }
            channel.voices = (0..VOICES)
                .filter(|v| p.voices >> v & 1 != 0)
                .take(4)
                .map(|v| (v, NO_NOTE))
                .collect();
            channel.active = true;
            self.pending = self.pending.wrapping_add(1);
            channel.semitones = (p.shift as i8) >> 2;
            channel.quarters = (p.shift & 3) << 2;
            channel.track = usize::from(p.track) - 1;
            channel.at = 0;
        }
    }

    /// The events of channel `c` due at this tick (`$1b44`).
    fn play_channel(&mut self, c: usize) {
        let channel = &mut self.channels[c];
        if !channel.active {
            return;
        }
        loop {
            let channel = &mut self.channels[c];
            let Some(&event) = self.data.tracks[channel.track].get(channel.at) else {
                channel.active = false;
                self.pending = self.pending.wrapping_sub(1);
                return;
            };
            if event.tick != self.clock {
                return;
            }
            channel.at += 1;
            let note = u16::from(event.note);
            if event.velocity != 0 {
                // A free voice of the channel's, or its last.
                let n = channel
                    .voices
                    .iter()
                    .position(|&(v, _)| !self.voices[v].busy)
                    .unwrap_or(channel.voices.len().saturating_sub(1));
                if let Some(slot) = channel.voices.get_mut(n) {
                    slot.1 = note;
                    let v = slot.0;
                    self.note_on(v, c, event.note, event.velocity);
                    self.pending = self.pending.wrapping_add(1);
                }
            } else {
                if let Some(slot) = channel.voices.iter_mut().find(|(_, held)| *held == note) {
                    slot.1 = NO_NOTE;
                    let voice = &mut self.voices[slot.0];
                    if voice.note == event.note && usize::from(voice.channel) == c + 1 {
                        silence(voice);
                    }
                }
                self.pending = self.pending.wrapping_sub(1);
            }
        }
    }

    /// `$1992`: voice `v` takes `note` of channel `c`.
    fn note_on(&mut self, v: usize, c: usize, note: u8, velocity: u8) {
        #[cfg(test)]
        self.started.push(Start {
            tick: self.clock,
            channel: c as u8 + 1,
            note,
            velocity,
            voice: v as u8,
        });
        let channel = &self.channels[c];
        let voice = &mut self.voices[v];
        voice.busy = true;
        voice.note = note;
        voice.channel = c as u8 + 1;
        let curve = self.data.velocities[usize::from(velocity / 2) % 64];
        voice.velocity_volume = curve.wrapping_add(channel.volume);
        let shifted = u16::from(note).wrapping_add_signed(i16::from(channel.semitones));
        voice.pitch = (shifted << 4).wrapping_add(u16::from(channel.quarters));
        let Some(instrument) = instrument(self.data, channel.instrument) else {
            silence_output(voice);
            return;
        };
        // The last zone that starts at or below the note.
        let zone = instrument.zones[1..]
            .iter()
            .take_while(|z| shifted as u8 >= z.low)
            .last()
            .unwrap_or(&instrument.zones[0]);
        let sample = self.data.samples[usize::from(zone.sample) - 1];
        voice.root = u16::from(zone.root) << 4;
        voice.sample = sample.offset;
        voice.table = usize::try_from(voice.velocity_volume as i8).map_or(0, |v| v.min(31));
        voice.position = 0;
        voice.step = step(self.data, voice.pitch.wrapping_sub(voice.root) as i16);
        // A sample counts as over `100 * step` positions before its end.
        let margin = (voice.step.wrapping_mul(100) >> 16) as u16;
        voice.end = sample.len.wrapping_sub(margin);
    }

    /// `$1bea`: end or restart the samples that have run out.
    fn end_samples(&mut self) {
        for voice in &mut self.voices {
            if !voice.run_out() {
                continue;
            }
            voice.position = 0;
            let loops = self
                .channels
                .get(usize::from(voice.channel).wrapping_sub(1))
                .is_some_and(|c| c.instrument & 0x80 != 0);
            if !loops {
                silence(voice);
            }
        }
    }

    /// The three volume registers (8, 9, 10) for an output byte.
    #[cfg(test)]
    pub fn registers(&self, byte: u8) -> [u8; 3] {
        let entry = &self.data.output[8 * usize::from(byte)..];
        [entry[1], entry[3], entry[5]]
    }
}

/// The table and the step of a voice off (`$19e0`, `$1a66`).
fn silence_output(voice: &mut Voice) {
    voice.table = 0;
    voice.step = 0;
}

/// `$1a56`.
fn silence(voice: &mut Voice) {
    voice.busy = false;
    silence_output(voice);
}

/// Instrument `byte`'s record, bit 7 apart.
fn instrument(data: &MusicData, byte: u8) -> Option<&Instrument> {
    data.instruments
        .get(usize::from(byte & 0x7f).checked_sub(1)?)
}

/// The step `$12de` puts `pitch` sixteenths of a semitone from the sample's
/// note. Outside the table, four octaves each way, the voice stands still.
fn step(data: &MusicData, pitch: i16) -> u32 {
    let semitone = i32::from(pitch >> 4) + 48;
    let Some(&base) = usize::try_from(semitone)
        .ok()
        .and_then(|s| data.semitones.get(s))
    else {
        return 0;
    };
    let fraction = usize::from(pitch as u16 & 0xf);
    if fraction == 0 {
        return base >> 4;
    }
    let part = (u64::from(base) * u64::from(data.fractions[fraction - 1]) + 0x8000) >> 16;
    (((part as u32).wrapping_add(8) >> 4).wrapping_add(base)) >> 4
}

/// The pairs of one pass of the song: it loops on this exactly.
const PASS_PAIRS: u64 = PASS_TICKS as u64 * 200 * 161 / MIXER_PERIOD;

/// `samples` output values from the player's start, as signed 16 bit at
/// [`OUTPUT_HZ`]: each output byte through the program's table at `$1cfc`,
/// which goes to levels as the effects' table does, held for 1/[`RATE`] s.
fn render(data: &MusicData, samples: usize) -> Result<Vec<i16>, String> {
    let table = VolumeTable::from_entries(&data.output)
        .ok_or("music: the program has no output table at $1cfc")?;
    let mut player = Player::new(data)?;
    let values: Vec<i16> = std::iter::repeat_with(|| player.next_pair())
        .take(samples.div_ceil(2))
        .flatten()
        .take(samples)
        .map(|byte| table.pcm(byte))
        .collect();
    let len = (values.len() as u64 * u64::from(OUTPUT_HZ)).div_ceil(u64::from(RATE));
    Ok((0..len)
        .map(|n| values[(n * u64::from(RATE) / u64::from(OUTPUT_HZ)) as usize])
        .collect())
}

/// One whole pass, which the front end plays round and round.
pub fn pass(data: &MusicData) -> Result<Vec<i16>, String> {
    render(data, 2 * PASS_PAIRS as usize)
}

/// The first `seconds` of the tune as it loops.
pub fn seconds(data: &MusicData, seconds: u32) -> Result<Vec<i16>, String> {
    render(data, (seconds * RATE) as usize)
}

/// That the data asks for nothing the player does not do, so that playing
/// cannot fail.
fn check(data: &MusicData) -> Result<(), String> {
    let mut at = 0;
    while let Some(&command) = data.song.get(at) {
        at += match command {
            0xfe if data.song.get(at + 1) != Some(&MODE) => {
                return Err("music: a mixer mode other than 11".into());
            }
            0xff => 3,
            0x81.. => 2,
            1..=0x7f => {
                if usize::from(command) > data.patterns.len() {
                    return Err("music: no such pattern".into());
                }
                1
            }
            _ => 1,
        };
    }
    let tracks_named =
        data.patterns.iter().flatten().all(|c| {
            c.voices & 0x8000 == 0 || (1..=data.tracks.len()).contains(&usize::from(c.track))
        });
    let samples_named = data.instruments.iter().all(|i| !i.zones.is_empty())
        && data
            .instruments
            .iter()
            .flat_map(|i| &i.zones)
            .all(|z| (1..=data.samples.len()).contains(&usize::from(z.sample)));
    if !tracks_named || !samples_named || data.clip_divisor == 0 {
        return Err("music: a pattern or instrument points outside the data".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use disc_assets::DiskImage;
    use sha2::{Digest, Sha256};

    const EVENTS: &str = include_str!("../../../../tests/fixtures/music_events.ndjson");
    const TICKS: &str = include_str!("../../../../tests/fixtures/music_ticks.ndjson");

    fn data() -> MusicData {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/disch/DSC");
        MusicData::load(&DiskImage::open(path).expect("the tracked image parses"))
            .expect("the music's data parses")
    }

    fn sha(bytes: &[u8], digits: usize) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()[..digits]
            .to_string()
    }

    /// The register values of `pairs` mixer interrupts, A, B and C each sample.
    fn registers(player: &mut Player<'_>, pairs: usize, out: &mut Vec<u8>) {
        for _ in 0..pairs {
            for byte in player.mix() {
                let r = player.registers(byte);
                out.extend_from_slice(&r);
            }
        }
    }

    /// One sequencer tick of the recording: the mixer interrupts done when it
    /// was done, the hash of the samples since the line
    /// before, and where its changes to the voices landed.
    struct Tick {
        pairs: u64,
        sha: String,
        changes: Vec<(&'static str, usize, u64)>,
    }

    /// The kinds of write, in the letters' order of `scripts/music_hatari.py`,
    /// from `b`.
    const KINDS: [&str; 10] = [
        "table",
        "position",
        "step",
        "sample",
        "off_table",
        "off_step",
        "check",
        "end_position",
        "end_table",
        "end_step",
    ];

    fn recorded_ticks() -> Vec<Tick> {
        TICKS
            .lines()
            .map(|line| {
                let (pairs, sha, text): (u64, String, String) =
                    serde_json::from_str(line).expect("a tick");
                let changes = text
                    .as_bytes()
                    .chunks(4)
                    .map(|c| {
                        let kind = KINDS[usize::from(c[0] - b'b')];
                        let back = std::str::from_utf8(&c[2..]).expect("ascii");
                        let back = u64::from_str_radix(back, 16).expect("hex");
                        (kind, usize::from(c[1] - b'0'), pairs - back)
                    })
                    .collect();
                Tick {
                    pairs,
                    sha,
                    changes,
                }
            })
            .collect()
    }

    /// audio / "Music": every note of the recording, in order, at its tick, on
    /// its voice; the whole first pass and the second as far as it got.
    #[test]
    fn every_recorded_note_is_started_at_its_tick() {
        let recorded: Vec<[u32; 5]> = EVENTS
            .lines()
            .filter_map(|l| l.strip_prefix("{\"note\":["))
            .map(|l| {
                let n: Vec<u32> = l
                    .trim_end_matches("]}")
                    .split(',')
                    .map(|n| n.parse().expect("a number"))
                    .collect();
                // vbl, tick, channel, note, velocity, voice
                [n[1], n[2], n[3], n[4], n[5]]
            })
            .collect();
        let data = data();
        let mut player = Player::new(&data).expect("the data is supported");
        let mut started = Vec::new();
        while started.len() < recorded.len() {
            // The voices' ends need their positions: mix as time goes.
            player.next_pair();
            for s in player.started.drain(..) {
                started.push([
                    u32::from(s.tick),
                    u32::from(s.channel),
                    u32::from(s.note),
                    u32::from(s.velocity),
                    u32::from(s.voice),
                ]);
            }
        }
        assert!(recorded.len() > 360, "the second pass is recorded");
        assert_eq!(started, recorded);
    }

    /// Replay one tick of the recording: the samples from where `player` is to
    /// the tick's count, its writes landing where the recording has them.
    fn replay(player: &mut Player<'_>, tick: &Tick) -> Vec<u8> {
        // What the sequencer makes of the voices this time.
        let mut after = player.clone();
        after.sequence();
        let mut part = Vec::new();
        let mut started = Vec::new();
        // The voices the port finds run out, and those the original silences
        // for it.
        let (mut ended, mut told) = (Vec::new(), Vec::new());
        let mut writes = tick.changes.iter().copied().peekable();
        loop {
            while let Some((kind, v, _)) = writes.next_if(|w| w.2 <= player.pairs) {
                let (new, voice) = (after.voices[v], &mut player.voices[v]);
                match kind {
                    "table" => voice.table = new.table,
                    "position" => {
                        voice.position = 0;
                        started.push(v);
                    }
                    "step" => voice.step = new.step,
                    "sample" => voice.sample = new.sample,
                    "off_table" => voice.table = 0,
                    "off_step" | "end_step" => voice.step = 0,
                    "check" => {
                        if voice.run_out() {
                            voice.busy = false;
                            ended.push(v);
                        }
                    }
                    "end_position" => voice.position = 0,
                    "end_table" => {
                        voice.table = 0;
                        told.push(v);
                    }
                    other => panic!("{other}"),
                }
            }
            if player.pairs == tick.pairs {
                break;
            }
            registers(player, 1, &mut part);
        }
        assert!(writes.next().is_none(), "a write after its tick's end");
        assert_eq!(told, ended, "the samples that had run out");
        // The tick itself; the voices already playing their new note keep the
        // place they have reached.
        let reached: Vec<_> = started
            .iter()
            .map(|&v| (v, player.voices[v].position))
            .collect();
        player.sequence();
        for (v, position) in reached {
            player.voices[v].position = position;
        }
        part
    }

    /// audio / "Music": the three volume registers, sample for sample, as the
    /// original wrote them over the whole first pass and two bars of the
    /// second.
    ///
    /// The port does a tick's work at once. The original does it between
    /// mixer interrupts, which take over half its time, so a voice changes
    /// some pairs after the tick began, and one field at a time. The recording
    /// says after how many interrupts each write landed, and the test puts the
    /// port's write there. What is written, to which voice, and which samples
    /// run out, is the port's own.
    #[test]
    fn the_registers_are_the_recording_s_sample_for_sample() {
        let ticks = recorded_ticks();
        let data = data();
        let mut player = Player::new(&data).expect("the data is supported");
        let (mut samples, mut wrong) = (0, Vec::new());
        for (k, tick) in ticks.iter().enumerate() {
            let part = replay(&mut player, tick);
            samples += part.len() / 3;
            if sha(&part, 8) != tick.sha {
                wrong.push(k);
            }
        }
        println!("{samples} samples over {} ticks", ticks.len());
        assert_eq!(wrong, Vec::<usize>::new(), "ticks whose samples differ");
        assert_eq!(ticks.len(), PASS_TICKS as usize + 2 * usize::from(BAR));
    }

    /// audio / "Music": the tune loops, and the second pass is the first,
    /// byte for byte, so that the front end can play one pass round.
    #[test]
    fn the_second_pass_is_the_first() {
        let data = data();
        let mut player = Player::new(&data).expect("the data is supported");
        let mut pass = || -> Vec<[u8; 2]> { (0..PASS_PAIRS).map(|_| player.next_pair()).collect() };
        let (first, second) = (pass(), pass());
        assert!(first.iter().any(|&p| p != [0, 0]));
        assert!(first == second);
        assert_eq!(
            PASS_PAIRS * MIXER_PERIOD,
            u64::from(PASS_TICKS) * tick_period(96)
        );
    }

    /// The rendered pass is 120.75 s (`music.provenance.md`), and longer
    /// renderings go round it.
    #[test]
    fn a_pass_is_120_75_seconds() {
        let data = data();
        let pass = pass(&data).expect("renders");
        assert_eq!(pass.len() as u64, u64::from(OUTPUT_HZ) * 12075 / 100);
        let longer = seconds(&data, 122).expect("renders");
        assert_eq!(longer[..pass.len()], pass[..]);
        assert_eq!(longer[pass.len()..], pass[..longer.len() - pass.len()]);
    }

    /// The mixer interrupts before the first sequencer interrupt, both timers
    /// having just been started: 32200 / 512, whole ones.
    const BEFORE_FIRST_TICK: i64 = 62;

    /// The port's own time line against the recording's: over a pass, the
    /// original ends each tick after the port applies it, by no more than a
    /// tick's own run time.
    #[test]
    fn the_time_line_is_the_recording_s() {
        let ticks = recorded_ticks();
        let period = tick_period(96);
        assert_eq!(period, 200 * 161);
        let lags = ticks
            .iter()
            .enumerate()
            .take(PASS_TICKS as usize)
            .skip(1)
            .map(|(k, tick)| {
                let ours = (PHASE + k as u64 * period) / MIXER_PERIOD;
                tick.pairs as i64 - BEFORE_FIRST_TICK - ours as i64
            });
        let (min, max) = lags.fold((i64::MAX, i64::MIN), |(a, b), l| (a.min(l), b.max(l)));
        println!("the original ends its tick {min} to {max} pairs after the port's");
        // 24 pairs for the first tick, which starts the timers and a pattern.
        assert!(min >= 0 && max <= 24, "{min} to {max}");
    }
}
