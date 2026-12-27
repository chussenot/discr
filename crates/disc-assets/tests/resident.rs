//! The program's segments and the resident image. Expected values come from
//! the program file's own header and from the RAM of a running match, never
//! from this crate.
//!
//! The RAM tests need `seeds/match_challenge.seed` (ST memory from address 0,
//! never committed); `DISCR_SEED` names it elsewhere. Without it they pass
//! after writing `SKIPPED` to stderr.

use std::io::Write;
use std::ops::Range;

use disc_assets::{ASSET_ADDRESSES, DiskImage, RESIDENT_SIZE, asset_address, parse_program};
use sha2::{Digest, Sha256};

const IMAGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/disch/DSC");
const SEED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../seeds/match_challenge.seed"
);

/// The segments of `PROGRAM.HA`: address and length.
const CODE: (u32, u32) = (0x8000, 0xD6FC);
const ZERO: (u32, u32) = (0x156FC, 0x6AC20);
const DATA: (u32, u32) = (0x800, 0x62AC);

fn image() -> DiskImage {
    DiskImage::open(IMAGE).expect("the tracked image parses")
}

fn range((address, len): (u32, u32)) -> Range<usize> {
    address as usize..(address + len) as usize
}

/// Write past the test harness's capture, so a passing run still says it.
fn report(message: &str) {
    writeln!(std::io::stderr(), "{message}").expect("stderr");
}

fn seed() -> Option<Vec<u8>> {
    let path = std::env::var("DISCR_SEED").unwrap_or_else(|_| SEED.into());
    match std::fs::read(&path) {
        Ok(ram) => {
            assert_eq!(ram.len(), RESIDENT_SIZE, "{path} is not 1 MB of RAM");
            Some(ram)
        }
        Err(e) => {
            report(&format!("SKIPPED: seed RAM comparison, {path}: {e}"));
            None
        }
    }
}

/// Offsets in `range` where the two memories differ.
fn differences(a: &[u8], b: &[u8], range: Range<usize>) -> Vec<usize> {
    range.filter(|&i| a[i] != b[i]).collect()
}

#[test]
fn the_program_has_three_segments_and_nothing_after_them() {
    let program = image().file("PROGRAM.HA").unwrap();
    // `parse_program` fails unless the list ends exactly at the file's end.
    let segments = parse_program(&program).unwrap();
    let layout: Vec<_> = segments
        .iter()
        .map(|s| (s.address, s.len, s.data.is_some()))
        .collect();
    assert_eq!(
        layout,
        [
            (CODE.0, CODE.1, true),
            (ZERO.0, ZERO.1, false),
            (DATA.0, DATA.1, true)
        ]
    );
    let mut longer = program.clone();
    longer.push(0);
    assert!(parse_program(&longer).is_err());
    assert!(parse_program(&program[..program.len() - 1]).is_err());
}

#[test]
fn the_resident_image_holds_segments_assets_and_zeros() {
    let image = image();
    let program = image.file("PROGRAM.HA").unwrap();
    let memory = image.resident_image().unwrap();
    assert_eq!(memory.len(), RESIDENT_SIZE);

    let mut expected = vec![0; RESIDENT_SIZE];
    for s in parse_program(&program).unwrap() {
        if let Some(data) = s.data {
            expected[range((s.address, s.len))].copy_from_slice(data);
        }
    }
    let mut used: Vec<Range<usize>> = Vec::new();
    for (name, address) in ASSET_ADDRESSES {
        let data = image.file(name).unwrap();
        let at = range((address, data.len() as u32));
        for other in &used {
            assert!(
                at.end <= other.start || other.end <= at.start,
                "{name} overlaps another asset"
            );
        }
        for code in [range(CODE), range(DATA)] {
            assert!(
                at.end <= code.start || code.end <= at.start,
                "{name} overlaps program data"
            );
        }
        expected[at.clone()].copy_from_slice(&data);
        used.push(at);
    }
    assert!(memory == expected);
}

/// Animation cell -> frame block -> pixels, for one cell of player 1 and three
/// of the opponent. Cell and frame block addresses as found in seed RAM.
#[test]
fn animation_cells_lead_to_frame_blocks_and_pixels() {
    let memory = image().resident_image().unwrap();
    let long = |at: usize| u32::from_be_bytes(memory[at..at + 4].try_into().unwrap());
    for (cell, block, sheet) in [
        (0x2A8A, 0x1794, "PLAYER01.DAT"),
        (0x4522, 0x322C, "ENEMY01.DAT"),
        (0x4764, 0x3A40, "ENEMY01.DAT"),
        (0x4992, 0x42EE, "ENEMY01.DAT"),
    ] {
        assert_eq!(long(cell), block, "cell ${cell:X}");
        let pixels = long(block as usize);
        let start = asset_address(sheet).unwrap();
        let end = start + image().file(sheet).unwrap().len() as u32;
        assert!(
            (start..end).contains(&pixels),
            "cell ${cell:X}: pixels at ${pixels:X} are outside {sheet}"
        );
    }
}

/// bd discr-zg4. The floppy's loader reads `PROGRAM.HA` raw to `$40000` and
/// moves its segments home from there (`program_load_hatari.ndjson`, Hatari).
/// What lay there is the file read here, but for the eight bytes the recording
/// names, where the hard disk copy is patched.
#[test]
fn the_floppy_loads_this_program_raw() {
    const LOADED: &str = include_str!("../../../tests/fixtures/program_load_hatari.ndjson");
    let field = |name: &str| {
        let key = format!("\"{name}\":");
        &LOADED[LOADED.find(&key).expect("the field") + key.len()..]
    };
    let image = image();
    // Not an Ice! container: the stored bytes are the file.
    let mut program = image.stored("PROGRAM.HA").unwrap().to_vec();
    assert_eq!(program, image.file("PROGRAM.HA").unwrap());
    assert!(field("size").starts_with(&format!("{},", program.len())));

    let patches = field("differs_from_dsc").trim_end().trim_end_matches('}');
    let numbers: Vec<usize> = patches
        .split(['[', ']', ','])
        .filter(|n| !n.is_empty())
        .map(|n| n.parse().unwrap())
        .collect();
    let mut addresses = Vec::new();
    for &[offset, byte] in numbers.as_chunks::<2>().0 {
        assert_ne!(usize::from(program[offset]), byte);
        program[offset] = u8::try_from(byte).unwrap();
        // The code segment's data follows 0x1C bytes of header.
        addresses.push(offset - 0x1C + CODE.0 as usize);
    }
    assert_eq!(
        addresses,
        [
            0x8164, 0x8165, 0x83AA, 0x83AB, 0x83AC, 0x83AD, 0x1556E, 0x1556F
        ]
    );
    let hash: String = Sha256::digest(&program)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert!(field("sha256").starts_with(&format!("\"{hash}\"")));
}

#[test]
fn every_asset_is_where_a_running_match_holds_it() {
    let Some(ram) = seed() else { return };
    let image = image();
    for (name, address) in ASSET_ADDRESSES {
        let data = image.file(name).unwrap();
        let start = address as usize;
        assert!(
            ram[start..start + data.len()] == data[..],
            "{name} at ${address:X} differs from seed RAM"
        );
    }
}

/// Eight bytes of the code segment differ. They are not the game's writes: the
/// seed comes from the floppy, whose `PROGRAM.HA` differs there from the hard
/// disk copy read here (`the_floppy_loads_this_program_raw`).
#[test]
fn the_code_segment_matches_a_running_match() {
    let Some(ram) = seed() else { return };
    let memory = image().resident_image().unwrap();
    assert_eq!(
        differences(&memory, &ram, range(CODE)),
        [
            0x8164, 0x8165, 0x83AA, 0x83AB, 0x83AC, 0x83AD, 0x1556E, 0x1556F
        ]
    );
}

/// The data segment differs only where the match setup code (`$cd54`) has
/// copied player 1's hit boxes over the opponent's.
#[test]
fn the_data_segment_matches_a_running_match_after_its_hit_box_copy() {
    let Some(ram) = seed() else { return };
    let mut memory = image().resident_image().unwrap();
    let loaded = differences(&memory, &ram, range(DATA)).len();

    // $cd54: A0 = $161e, A1 = $3032; move.l ($c,A0),($c,A1) and ($10,..);
    // both + $16 while A1 <= $42ee.
    let mut from = 0x161E;
    for to in (0x3032..=0x42EE).step_by(0x16) {
        memory.copy_within(from + 0xC..from + 0x14, to + 0xC);
        from += 0x16;
    }
    assert_eq!(differences(&memory, &ram, range(DATA)), []);
    assert_eq!(loaded, 835);
}

/// The zero-filled area is the game's work memory, so it is not compared for
/// equality: report how much of it, outside the assets, a match has used.
#[test]
fn report_the_zero_filled_area() {
    let Some(ram) = seed() else { return };
    let memory = image().resident_image().unwrap();
    let image = image();
    let mut asset = vec![false; RESIDENT_SIZE];
    for (name, address) in ASSET_ADDRESSES {
        let len = image.file(name).unwrap().len();
        asset[address as usize..address as usize + len].fill(true);
    }
    let outside: Vec<usize> = range(ZERO).filter(|&i| !asset[i]).collect();
    let used = outside.iter().filter(|&&i| memory[i] != ram[i]).count();
    report(&format!(
        "zero-filled area: {used} of {} bytes outside the assets are non-zero in seed RAM",
        outside.len()
    ));
}
