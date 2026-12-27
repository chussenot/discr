//! `dscfs` -- inspect and extract the Loriciel custom filesystem embedded in
//! `DSC` (the flattened original floppy image carried by the PP hard-disk
//! adaptation, and the original floppy itself).
//!
//! Bead `discr-rxx.4`. Format reference: `docs/loriciel-formats.md` §3
//! (directory layout), §4 (embedded file formats) and §6 (in-repo
//! verification, including the DISC.ALL/PROGRAM.HA aliasing correction).
//!
//! The directory format and its parser are in `disc_assets::dir`. `extract`
//! and `samples` write each file's **true contents** ([`DiskImage::file`]):
//! flag-1 files from their true position, depacked when stored as `Ice!`.
//! `ls` and `verify` describe the directory's declared positions.
//!
//! `DISC.ALL`'s span legally contains `PROGRAM.HA`'s; `verify` reports the
//! overlap as information, not as a failure.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use disc_assets::{DirEntry, DiskImage, parse_directory};

/// The three offsets/sizes `docs/loriciel-formats.md` §6 verified in this
/// repository against the primary bytes. `verify` re-asserts them on every
/// run so a future change to the parser or to the checked-in image is caught
/// immediately rather than silently drifting from the documented reference.
const ANCHORS: [(&str, usize, u32); 3] = [
    ("LAUNCHER.HA", 0x1400, 8394),
    ("DISC.ALL", 0x3600, 316786),
    ("50.NSQ", 0x50C00, 69428),
];

/// Filename stem (sans `.SPL`) to disc-core event name, `docs/loriciel-formats.md`
/// §4 plus the bead's mapping. `DIC13` and `VITRE15K` have no confirmed event
/// yet and are documented here as unknown rather than guessed.
const EVENT_MAP: &[(&str, &str)] = &[
    ("CHUTE", "fall"),
    ("DESDALLE", "tile_destroyed"),
    ("MORT", "death"),
    ("PARADE", "block"),
    ("VICTOIRE", "win"),
    ("GONG", "round_gong"),
    ("IMPACT", "disc_impact"),
    ("TOUCHDEF", "hit_defended"),
    ("LAUNCH", "serve"),
    ("DIC13", "unknown (undocumented)"),
    ("VITRE15K", "unknown (undocumented)"),
];

#[derive(Parser)]
#[command(
    name = "dscfs",
    about = "Inspect and extract the Loriciel custom filesystem embedded in DSC."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List the directory: name, flag, track/sector, offset, sectors, bytes.
    Ls {
        /// The DSC image (or any file carrying this filesystem at 0x200).
        image: PathBuf,
    },
    /// Extract one or more named entries, or every entry with --all.
    Extract {
        /// The DSC image to read from.
        image: PathBuf,
        /// Extract every directory entry, ignoring NAMES.
        #[arg(long)]
        all: bool,
        /// Directory to write extracted files into (created if missing).
        outdir: PathBuf,
        /// Entry names to extract, e.g. LAUNCHER.HA DISC.ALL. Ignored with --all.
        names: Vec<String>,
    },
    /// Bounds-check every record, print the span map (overlaps included as
    /// informative output -- DISC.ALL's aliasing of PROGRAM.HA is expected,
    /// see docs/loriciel-formats.md §6), and assert the three §6 anchors.
    Verify {
        /// The DSC image to check.
        image: PathBuf,
    },
    /// Decode every *.SPL entry (headerless signed 8-bit mono PCM) to a
    /// 16-bit WAV file.
    ///
    /// The default --rate is the original's replay rate, 2457600 / 4 / 124
    /// (openspec/changes/archive/2026-12-27-original-audio). The original's volume table is not
    /// applied: the WAV holds the plain signed values.
    Samples {
        /// The DSC image to read samples from.
        image: PathBuf,
        /// Directory to write .wav files into (created if missing).
        outdir: PathBuf,
        /// Playback sample rate baked into the WAV header, in Hz.
        #[arg(long, default_value_t = 4955)]
        rate: u32,
    },
}

fn read_image(image: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(image).map_err(|e| format!("{}: {e}", image.display()))
}

fn cmd_ls(image: &Path) -> Result<bool, String> {
    let data = read_image(image)?;
    let entries = parse_directory(&data).map_err(|e| e.to_string())?;

    println!(
        "{:<14} {:>4} {:>5} {:>6} {:>10} {:>7} {:>8}",
        "NAME", "FLAG", "TRACK", "SECTOR", "OFFSET", "SECTORS", "BYTES"
    );
    for e in &entries {
        println!(
            "{:<14} {:>4} {:>5} {:>6} 0x{:08x} {:>7} {:>8}",
            e.name,
            e.flag,
            e.start_track,
            e.start_sector,
            e.declared_offset(),
            e.sector_count,
            e.byte_size
        );
    }
    println!("\n{} entries", entries.len());
    Ok(true)
}

fn open_image(image: &Path) -> Result<DiskImage, String> {
    DiskImage::open(image).map_err(|e| e.to_string())
}

fn cmd_extract(image: &Path, all: bool, outdir: &Path, names: &[String]) -> Result<bool, String> {
    if !all && names.is_empty() {
        return Err("extract: no names given -- pass --all or one or more NAMEs".to_string());
    }
    let disk = open_image(image)?;

    let targets: Vec<&str> = if all {
        disk.entries().iter().map(|e| e.name.as_str()).collect()
    } else {
        names.iter().map(String::as_str).collect()
    };

    // Read everything first, so that a bad name writes nothing.
    let files = targets
        .iter()
        .map(|&name| {
            let bytes = disk.file(name).map_err(|e| format!("extract: {e}"))?;
            Ok((name, bytes))
        })
        .collect::<Result<Vec<_>, String>>()?;

    std::fs::create_dir_all(outdir).map_err(|e| format!("{}: {e}", outdir.display()))?;

    for (name, bytes) in &files {
        let path = outdir.join(name);
        std::fs::write(&path, bytes).map_err(|err| format!("{}: {err}", path.display()))?;
        println!("wrote {} ({} bytes)", path.display(), bytes.len());
    }
    println!(
        "\n{} file(s) extracted to {}",
        files.len(),
        outdir.display()
    );
    Ok(true)
}

fn cmd_verify(image: &Path) -> Result<bool, String> {
    let data = read_image(image)?;
    let entries = parse_directory(&data).map_err(|e| e.to_string())?;
    println!(
        "{} directory entries parsed and bounds-checked from {}",
        entries.len(),
        image.display()
    );

    let mut spans: Vec<&DirEntry> = entries.iter().collect();
    spans.sort_by_key(|e| e.declared_offset());

    println!("\nSpan map (sorted by offset):");
    for e in &spans {
        println!(
            "  0x{:06x}..0x{:06x} ({:>7} B)  {}",
            e.declared_offset(),
            e.declared_end(),
            e.byte_size,
            e.name
        );
    }

    // All-pairs overlap check (34 entries, so O(n^2) is trivial). Overlap is
    // legal here -- DISC.ALL is an aliasing master entry that legitimately
    // contains PROGRAM.HA's span -- so this is reported, never failed on.
    let mut overlaps = Vec::new();
    for i in 0..entries.len() {
        for j in (i + 1)..entries.len() {
            let (a, b) = (&entries[i], &entries[j]);
            let (s0, e0) = (a.declared_offset(), a.declared_end());
            let (s1, e1) = (b.declared_offset(), b.declared_end());
            if s0 < e1 && s1 < e0 {
                overlaps.push((a.name.clone(), b.name.clone(), s0.max(s1), e0.min(e1)));
            }
        }
    }
    if overlaps.is_empty() {
        println!("\nNo overlaps.");
    } else {
        println!(
            "\n{} overlap(s) -- informative, not an error: this filesystem allows an \
             aliasing master entry (DISC.ALL) to legally contain other files' spans. \
             See docs/loriciel-formats.md §6.",
            overlaps.len()
        );
        for (a, b, start, end) in &overlaps {
            println!("  {a} and {b} share 0x{start:06x}..0x{end:06x}");
        }
    }

    println!("\nAnchors (docs/loriciel-formats.md §6):");
    let mut ok = true;
    for (name, want_offset, want_size) in ANCHORS {
        ok &= match entries.iter().find(|e| e.name == name) {
            Some(e) if e.declared_offset() == want_offset && e.byte_size == want_size => {
                println!("  OK       {name} @ 0x{want_offset:x} / {want_size} bytes");
                true
            }
            Some(e) => {
                println!(
                    "  MISMATCH {name}: expected 0x{want_offset:x}/{want_size}, \
                     got 0x{:x}/{}",
                    e.declared_offset(),
                    e.byte_size
                );
                false
            }
            None => {
                println!("  MISSING  {name}: not found in directory");
                false
            }
        };
    }

    Ok(ok)
}

/// Encode headerless signed 8-bit mono PCM as a 16-bit-per-sample mono WAV
/// file at `rate` Hz. Each input byte is a signed 8-bit sample, scaled up to
/// 16 bits (`sample * 256`) rather than truncated or reinterpreted, so the
/// waveform shape is preserved exactly.
fn pcm8_to_wav16(samples: &[u8], rate: u32) -> Vec<u8> {
    let mut pcm16 = Vec::with_capacity(samples.len() * 2);
    for &b in samples {
        let s16 = i16::from(b as i8) * 256;
        pcm16.extend_from_slice(&s16.to_le_bytes());
    }

    const BITS_PER_SAMPLE: u16 = 16;
    const CHANNELS: u16 = 1;
    let block_align: u16 = CHANNELS * BITS_PER_SAMPLE / 8;
    let byte_rate: u32 = rate * u32::from(block_align);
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

/// The disc-core event a `.SPL` filename stem maps to, or `"unmapped"` for a
/// sample this tool has never seen before.
fn event_for(stem: &str) -> &'static str {
    EVENT_MAP
        .iter()
        .find(|(k, _)| *k == stem)
        .map_or("unmapped", |(_, v)| v)
}

fn cmd_samples(image: &Path, outdir: &Path, rate: u32) -> Result<bool, String> {
    let disk = open_image(image)?;
    std::fs::create_dir_all(outdir).map_err(|e| format!("{}: {e}", outdir.display()))?;

    println!("Event mapping (filename stem -> disc-core event):");
    for (stem, event) in EVENT_MAP {
        println!("  {stem:<10} -> {event}");
    }
    println!(
        "\nWAV rate: {rate} Hz (the original replays at about 4955). The original's volume \
         table is not applied.\n"
    );

    let mut count = 0usize;
    for e in disk.entries() {
        if !e.name.to_ascii_uppercase().ends_with(".SPL") {
            continue;
        }
        let stem = &e.name[..e.name.len() - 4];
        let bytes = disk.file(&e.name).map_err(|e| format!("samples: {e}"))?;
        let wav = pcm8_to_wav16(&bytes, rate);
        let path = outdir.join(format!("{stem}.wav"));
        std::fs::write(&path, &wav).map_err(|err| format!("{}: {err}", path.display()))?;

        let duration_s = bytes.len() as f64 / f64::from(rate);
        println!(
            "{:<12} {:<24} {:>7} samples  {duration_s:>6.2}s  -> {}",
            e.name,
            event_for(stem),
            bytes.len(),
            path.display()
        );
        count += 1;
    }
    println!("\n{count} sample(s) decoded to {}", outdir.display());
    Ok(true)
}

fn run(cli: Cli) -> Result<bool, String> {
    match cli.command {
        Command::Ls { image } => cmd_ls(&image),
        Command::Extract {
            image,
            all,
            outdir,
            names,
        } => cmd_extract(&image, all, &outdir, &names),
        Command::Verify { image } => cmd_verify(&image),
        Command::Samples {
            image,
            outdir,
            rate,
        } => cmd_samples(&image, &outdir, rate),
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("dscfs: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    /// `assets/disch/DSC`, read fresh each time (it is a few hundred KB --
    /// not worth `include_bytes!`-ing into the test binary).
    fn dsc_bytes() -> Vec<u8> {
        std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/disch/DSC"
        ))
        .expect("assets/disch/DSC is checked into the repo")
    }

    /// docs/loriciel-formats.md §6's three verified anchors.
    #[test]
    fn anchors_match_the_documented_offsets() {
        let data = dsc_bytes();
        let entries = parse_directory(&data).expect("real directory parses cleanly");
        for (name, want_offset, want_size) in ANCHORS {
            let e = entries
                .iter()
                .find(|e| e.name == name)
                .unwrap_or_else(|| panic!("{name} missing from directory"));
            assert_eq!(e.declared_offset(), want_offset, "{name} offset");
            assert_eq!(e.byte_size, want_size, "{name} byte_size");
        }
    }

    /// `extract --all` writes the true contents: every output file has the
    /// length and SHA-256 the Python decoder gives
    /// (`crates/disc-assets/tests/reference_hashes.provenance.md`).
    #[test]
    fn extract_writes_the_true_contents() {
        let image = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/disch/DSC"
        ));
        let outdir = std::env::temp_dir().join(format!("dscfs-extract-{}", std::process::id()));
        cmd_extract(image, true, &outdir, &[]).expect("extracts");
        let mut checked = 0;
        for line in include_str!("../../../disc-assets/tests/reference_hashes.txt").lines() {
            if line.starts_with('#') {
                continue;
            }
            let mut fields = line.split_whitespace();
            let name = fields.next().expect("name");
            let len: usize = fields.next().expect("length").parse().expect("number");
            let hash = fields.next().expect("sha256");
            let data = std::fs::read(outdir.join(name)).expect(name);
            let got: String = Sha256::digest(&data)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            assert_eq!((data.len(), got.as_str()), (len, hash), "{name}");
            checked += 1;
        }
        std::fs::remove_dir_all(&outdir).expect("cleanup");
        assert_eq!(checked, 34);
    }

    /// §3/§6: `assets/original/` holds the bytes at each of the 34 entries'
    /// **declared** offset, which for flag-1 entries are not the true file.
    #[test]
    fn reextraction_matches_original_byte_for_byte() {
        let data = dsc_bytes();
        let entries = parse_directory(&data).expect("real directory parses cleanly");
        let original_dir = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/original"
        ));

        for e in &entries {
            let extracted = &data[e.declared_offset()..e.declared_end()];
            let original_path = original_dir.join(&e.name);
            let original = std::fs::read(&original_path)
                .unwrap_or_else(|err| panic!("{}: {err}", original_path.display()));
            assert_eq!(
                extracted,
                original.as_slice(),
                "{} differs from assets/original",
                e.name
            );
        }
        assert_eq!(entries.len(), 34, "expected all 34 directory entries");
    }
}
