//! What the original does to a sample and which sample it lets sound, as
//! plain functions over bytes and 50 Hz ticks. Nothing here touches the audio
//! device.
//!
//! # The streamer (`$83d2`)
//!
//! Timer A reads one byte per interrupt. A zero byte stops the timer and frees
//! the voice; any other byte, taken **unsigned**, indexes eight bytes at
//! `$8410` holding register/value pairs for the sound chip's three volume
//! registers (8, 9, 10). Tone and noise are off, so those three volumes are the
//! whole output.
//!
//! # The volume curve
//!
//! The one part not taken from the game: the chip's output level for each of
//! its 16 volumes ([`CURVE`]). The three voices are summed linearly (the
//! design's decision; on real hardware the mix is not exactly linear).
//! Compared with a Hatari capture, `tests/fixtures/sound_capture.provenance.md`.

/// Rate of the WAV handed to the mixer, so that it does no resampling itself.
pub const OUTPUT_HZ: u32 = 44_100;

/// MFP clock in Hz.
const MFP_HZ: u64 = 2_457_600;
/// Timer A: prescaler 4, data 124. One value every `DIVIDER / MFP_HZ` seconds.
const DIVIDER: u64 = 4 * 124;
/// Simulation ticks per second.
const TICK_HZ: u64 = 50;

/// ST address of the streamer's table, 256 entries of 8 bytes.
pub const TABLE_ADDRESS: usize = 0x8410;

/// Output level of one voice for each 4-bit volume. Source: Hatari 2.6.1,
/// `src/sound.c`, `ymout1c5bit` ("as measured on a real ST"), read at the
/// indices `YmVolume4to5` gives for volumes 0 to 15.
pub const CURVE: [u32; 16] = [
    0, 369, 735, 1039, 1467, 2072, 2927, 4135, 5841, 8250, 11654, 16462, 23253, 32845, 46395, 65535,
];

/// The level of the three voices together for each sample byte.
#[derive(Debug)]
pub struct VolumeTable([u32; 256]);

impl VolumeTable {
    /// Read the table from the program's memory image (`$8410`). `None` if the
    /// image is too short or an entry does not name registers 8, 9 and 10.
    pub fn from_memory(memory: &[u8]) -> Option<Self> {
        Self::from_entries(memory.get(TABLE_ADDRESS..TABLE_ADDRESS + 256 * 8)?)
    }

    /// The same table from its 256 entries of 8 bytes, wherever they are: the
    /// launcher's music has its own at `$1cfc`.
    pub fn from_entries(table: &[u8]) -> Option<Self> {
        if table.len() != 256 * 8 {
            return None;
        }
        let mut levels = [0; 256];
        for (level, entry) in levels.iter_mut().zip(table.as_chunks::<8>().0) {
            if [entry[0], entry[2], entry[4]] != [8, 9, 10] {
                return None;
            }
            *level = [entry[1], entry[3], entry[5]]
                .iter()
                .map(|&v| CURVE[usize::from(v & 0x0f)])
                .sum();
        }
        Some(VolumeTable(levels))
    }

    /// The three voices' summed level for `byte`.
    pub fn level(&self, byte: u8) -> u32 {
        self.0[usize::from(byte)]
    }

    /// `byte`'s level as a signed 16-bit value: the level of a zero sample is
    /// the middle, and the whole range is halved to fit.
    pub(super) fn pcm(&self, byte: u8) -> i16 {
        let diff = i64::from(self.level(byte)) - i64::from(self.level(0));
        i16::try_from(diff / 2).unwrap_or(if diff < 0 { i16::MIN } else { i16::MAX })
    }
}

/// The values the streamer plays from a sample file: everything before the
/// first zero byte.
pub fn body(file: &[u8]) -> &[u8] {
    let end = file.iter().position(|&b| b == 0).unwrap_or(file.len());
    &file[..end]
}

/// `body` through the table, held at [`OUTPUT_HZ`] at the original's rate of
/// 2457600 / 4 / 124 values per second.
pub fn convert(body: &[u8], table: &VolumeTable) -> Vec<i16> {
    let step = DIVIDER * u64::from(OUTPUT_HZ);
    let len = (body.len() as u64 * step).div_ceil(MFP_HZ);
    (0..len)
        .map(|n| {
            #[allow(clippy::cast_possible_truncation)]
            let i = (n * MFP_HZ / step) as usize;
            table.pcm(body[i])
        })
        .collect()
}

/// The one voice: `$6c5b` (busy) and `$6c5c` (priority).
///
/// Call [`Slot::tick`] once per simulation tick, before that tick's starts.
#[derive(Clone, Copy, Debug, Default)]
pub struct Slot {
    /// Time left, in units of `1 / (MFP_HZ * TICK_HZ)` seconds.
    remaining: u64,
    priority: u8,
}

impl Slot {
    /// Ask to start a sample of `values` values. It replaces the current one
    /// if its priority is at least as high (`cmpi.b #p,$6c5c` / `bgt`), and is
    /// dropped, not queued, otherwise. Returns whether it starts.
    pub fn start(&mut self, priority: u8, values: usize) -> bool {
        if self.busy() && priority < self.priority {
            return false;
        }
        self.remaining = values as u64 * DIVIDER * TICK_HZ;
        self.priority = priority;
        true
    }

    /// One tick of playing time passes.
    pub fn tick(&mut self) {
        self.remaining = self.remaining.saturating_sub(MFP_HZ);
    }

    /// A sample is still playing.
    pub fn busy(self) -> bool {
        self.remaining > 0
    }

    /// Stop whatever plays.
    pub fn clear(&mut self) {
        *self = Slot::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use disc_assets::DiskImage;

    fn image() -> DiskImage {
        DiskImage::open(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/disch/DSC"
        ))
        .expect("the tracked image parses")
    }

    fn table() -> VolumeTable {
        let memory = image().resident_image().expect("the image loads");
        VolumeTable::from_memory(&memory).expect("the table is there")
    }

    /// The expected volumes are the bytes of the original's table as read from
    /// match memory (`seeds/match_challenge.seed`, `$8410 + 8 * byte`).
    #[test]
    fn table_levels_are_the_originals() {
        let table = table();
        for (byte, volumes) in [
            (0x00_u8, [12, 11, 9]),
            (0x01, [12, 11, 9]),
            (0x10, [13, 6, 4]),
            (0x40, [10, 9, 6]),
            (0x7f, [0, 0, 0]),
            (0x80, [14, 13, 12]),
            (0xc0, [13, 13, 9]),
            (0xff, [13, 9, 8]),
        ] {
            let want: u32 = volumes.iter().map(|&v: &usize| CURVE[v]).sum();
            assert_eq!(table.level(byte), want, "byte {byte:#04x}");
        }
    }

    #[test]
    fn a_table_without_the_register_numbers_is_refused() {
        assert!(VolumeTable::from_memory(&[0; 0x10000]).is_none());
        assert!(VolumeTable::from_memory(&[0; 16]).is_none());
    }

    #[test]
    fn the_terminating_zero_is_not_played() {
        assert_eq!(body(&[1, 2, 0]), [1, 2]);
        let gong = image().file("GONG.SPL").expect("reads");
        assert_eq!(body(&gong).len(), gong.len() - 1);
        assert_eq!(body(&gong).len(), 14_650, "spec: the gong's output steps");
    }

    /// 6467 values last 1.31 s; the 14650 of the gong are each held in turn.
    #[test]
    fn samples_play_at_the_originals_rate() {
        let table = table();
        let image = image();
        let destroy = image.file("DESDALLE.SPL").expect("reads");
        assert_eq!(body(&destroy).len(), 6467);
        let out = convert(body(&destroy), &table);
        assert_eq!(out.len(), 57_559); // 6467 * 496 * 44100 / 2457600, up
        assert_eq!((out.len() * 100 + 22_050) / 44_100, 131);

        // Sample and hold: each value lasts 8 or 9 output samples.
        let out = convert(&[0x80, 0x7f, 0x80], &table);
        assert_eq!(out.len(), 27);
        let loud = table.pcm(0x80);
        let quiet = table.pcm(0x7f);
        assert!(loud > 0 && quiet < 0);
        assert_eq!(out[..9], [loud; 9]);
        assert_eq!(out[9..18], [quiet; 9]);
        assert_eq!(out[18..], [loud; 9]);
    }

    /// Frames each sample lasts in the original:
    /// `tests/fixtures/sound_starts.provenance.md`, "ended - frame". A start
    /// falls somewhere inside its frame, so the voice may be seen free one
    /// tick either side of that.
    #[test]
    fn a_sample_ends_after_the_measured_frames() {
        let image = image();
        for (file, frames) in [
            ("IMPACT.SPL", 22),
            ("DESDALLE.SPL", 65),
            ("VITRE15K.SPL", 30),
            ("MORT.SPL", 97),
            ("CHUTE.SPL", 67),
            ("TOUCHDEF.SPL", 40),
            ("PARADE.SPL", 19),
            ("GONG.SPL", 147),
            ("VICTOIRE.SPL", 52),
        ] {
            let data = image.file(file).expect("reads");
            let mut slot = Slot::default();
            assert!(slot.start(1, body(&data).len()));
            for _ in 1..frames {
                slot.tick();
            }
            assert!(slot.busy(), "{file} ends too soon");
            slot.tick();
            slot.tick();
            assert!(!slot.busy(), "{file} ends too late");
        }
    }

    #[test]
    fn an_equal_or_higher_priority_replaces() {
        let mut slot = Slot::default();
        assert!(slot.start(1, 5000));
        assert!(slot.start(1, 5000), "equal");
        assert!(slot.start(3, 100), "higher");
        // The replacement's length, just over one tick, is what counts now.
        slot.tick();
        assert!(slot.busy());
        slot.tick();
        assert!(!slot.busy());
    }

    #[test]
    fn a_lower_priority_is_dropped_until_the_sample_ends() {
        let mut slot = Slot::default();
        assert!(slot.start(5, 100));
        assert!(!slot.start(4, 5000));
        assert!(!slot.start(1, 5000));
        // A dropped start changes nothing: the slot frees after 100 values.
        slot.tick();
        assert!(!slot.start(1, 5000));
        slot.tick();
        assert!(slot.start(1, 5000), "the priority expires with the sample");
    }

    #[test]
    fn clearing_frees_the_voice() {
        let mut slot = Slot::default();
        assert!(slot.start(6, 5000));
        slot.clear();
        assert!(slot.start(1, 1));
    }
}
