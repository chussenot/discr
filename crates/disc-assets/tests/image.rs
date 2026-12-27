//! Byte-exact tests against `assets/disch/DSC`. Expected hashes come from the
//! Python reference decoder and from live captures, never from this crate
//! (`reference_hashes.provenance.md`).

use disc_assets::{AssetError, DiskImage, TRUE_OFFSET_DELTA};
use sha2::{Digest, Sha256};

const IMAGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/disch/DSC");

fn image_bytes() -> Vec<u8> {
    std::fs::read(IMAGE).expect("assets/disch/DSC is checked into the repo")
}

fn image() -> DiskImage {
    DiskImage::open(IMAGE).expect("the tracked image parses")
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[test]
fn every_file_matches_its_reference_hash() {
    let image = image();
    let mut seen = Vec::new();
    for line in include_str!("reference_hashes.txt").lines() {
        if line.starts_with('#') {
            continue;
        }
        let mut fields = line.split_whitespace();
        let name = fields.next().expect("name");
        let len: usize = fields.next().expect("length").parse().expect("number");
        let hash = fields.next().expect("sha256");
        let data = image.file(name).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(data.len(), len, "{name} length");
        assert_eq!(sha256(&data), hash, "{name} contents");
        seen.push(name);
    }
    let names: Vec<&str> = image.entries().iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names.len(), 34);
    assert_eq!(seen, names, "the hash file lists every directory entry");
}

/// Live Hatari RAM: three of the "four proof pairs" of
/// `reports/part13-codec.md`, and for DECOR00 what the game's loader leaves at
/// `$156fc` (`tests/fixtures/backdrops.ndjson`, opponent 0). The report's
/// DECOR00 hash was taken at `$3b4`, before `$33e` rearranges its bit planes.
#[test]
fn live_captured_outputs_are_reproduced() {
    let image = image();
    for (name, hash) in [
        (
            "DALLES01.DAT",
            "99a876e8670b5905b522cec7d60b09b6591f323140d7296db5c162b17417d036",
        ),
        (
            "PLAYER01.DAT",
            "b39c713df041849fab6d18ab6cb538dfeeee891b3eafc1dae782017188e2bc2c",
        ),
        (
            "ENEMY01.DAT",
            "e378564055eef800bc62dc1b6e4f40f4d327d75c14accedbfc01300a2bb01799",
        ),
        (
            "DECOR00.DAT",
            "6b3f14df8c24c664e6755da0a3e461745e8e5990e8d5ee4132092d50905fb83a",
        ),
    ] {
        assert_eq!(sha256(&image.file(name).unwrap()), hash, "{name}");
    }
}

#[test]
fn a_flag_0_file_is_at_its_declared_offset() {
    let data = image_bytes();
    let image = image();
    for name in ["LAUNCHER.HA", "DISC.ALL", "50.NSQ", "LORI.NSQ"] {
        let e = image.entries().iter().find(|e| e.name == name).unwrap();
        assert_eq!(e.flag, 0, "{name}");
        let declared = &data[e.declared_offset()..e.declared_end()];
        assert_eq!(image.file(name).unwrap(), declared, "{name}");
    }
}

#[test]
fn a_flag_1_file_is_not_at_its_declared_offset() {
    let data = image_bytes();
    let image = image();
    let e = image
        .entries()
        .iter()
        .find(|e| e.name == "GONG.SPL")
        .unwrap();
    assert_eq!(e.flag, 1);
    let start = e.declared_offset() + TRUE_OFFSET_DELTA;
    let file = image.file("GONG.SPL").unwrap();
    assert_eq!(file, data[start..start + e.byte_size as usize]);
    assert_ne!(file, data[e.declared_offset()..e.declared_end()]);
}

#[test]
fn a_truncated_image_names_the_file() {
    let mut data = image_bytes();
    let e = image();
    let e = e
        .entries()
        .iter()
        .find(|e| e.name == "DALLES01.DAT")
        .unwrap();
    data.truncate(e.declared_offset() + TRUE_OFFSET_DELTA + e.byte_size as usize - 1);
    let err = DiskImage::from_bytes(data)
        .unwrap()
        .file("DALLES01.DAT")
        .unwrap_err();
    assert!(matches!(err, AssetError::CutShort { .. }), "{err:?}");
    assert!(err.to_string().contains("DALLES01.DAT"), "{err}");
}

/// Alter one of the two size fields of a container's header, or the size the
/// directory gives, and check the failure names the file.
#[test]
fn an_altered_container_names_the_file() {
    let good = image_bytes();
    let parsed = image();
    let (index, e) = parsed
        .entries()
        .iter()
        .enumerate()
        .find(|(_, e)| e.name == "BONUS01.DAT")
        .unwrap();
    let header = e.true_offset().unwrap();
    let directory_size = disc_assets::dir::DIR_OFFSET + index * disc_assets::dir::RECORD_SIZE + 22;

    // (position of a big-endian u32, change to it)
    for (at, change) in [
        (header + 4, -1i32),
        (header + 4, 1),
        (header + 8, -2),
        (header + 8, 2),
        (directory_size, -1),
    ] {
        let mut data = good.clone();
        let value = u32::from_be_bytes(data[at..at + 4].try_into().unwrap());
        data[at..at + 4].copy_from_slice(&value.wrapping_add_signed(change).to_be_bytes());
        let err = DiskImage::from_bytes(data)
            .unwrap()
            .file("BONUS01.DAT")
            .map(|d| d.len())
            .expect_err(&format!("change {change} at 0x{at:x} must be reported"));
        assert!(err.to_string().contains("BONUS01.DAT"), "{err}");
    }
}

#[test]
fn what_is_not_a_disk_image_is_refused() {
    assert!(matches!(
        DiskImage::from_bytes(vec![0; 4096]),
        Err(AssetError::NoDirectory)
    ));
    let err = DiskImage::open("/no/such/DSC").unwrap_err();
    assert!(err.to_string().contains("/no/such/DSC"), "{err}");
    let err = image().file("NOPE.DAT").unwrap_err();
    assert!(err.to_string().contains("NOPE.DAT"), "{err}");
}
