//! All 86 frames of the opening's animations. The expected hashes come from
//! the Python reference decoder (`nsq_hashes.txt`) and from the original on
//! Hatari (`tests/fixtures/screens_opening.ndjson`), never from this crate.

use disc_assets::{DiskImage, nsq};
use sha2::{Digest, Sha256};

const IMAGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/disch/DSC");
const PYTHON: &str = include_str!("nsq_hashes.txt");
const RECORDED: &str = include_str!("../../../tests/fixtures/screens_opening.ndjson");

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn hex(palette: &nsq::Palette) -> String {
    palette.iter().map(|w| format!("{w:04x}")).collect()
}

/// A string field of one of the fixture's records.
fn field<'a>(record: &'a str, name: &str) -> &'a str {
    let key = format!("\"{name}\":\"");
    let from = record.find(&key).expect("the field") + key.len();
    let rest = &record[from..];
    &rest[..rest.find('"').expect("its end")]
}

fn recorded(tag: &str) -> &'static str {
    RECORDED
        .lines()
        .find(|r| field(r, "tag") == tag)
        .unwrap_or_else(|| panic!("{tag} was not recorded"))
}

#[test]
fn every_frame_matches_both_references() {
    let image = DiskImage::open(IMAGE).expect("the tracked image parses");
    let mut python = PYTHON.lines().filter(|l| !l.starts_with('#'));
    let mut checked = 0;
    for (file, name) in [("LORI.NSQ", "logo"), ("50.NSQ", "title")] {
        let frames = nsq::decode(&image.file(file).unwrap()).unwrap();
        let mut shown = String::new();
        for (n, frame) in frames.iter().enumerate() {
            let tag = format!("{name}{n:02}");
            let line: Vec<&str> = python.next().expect("a line").split(' ').collect();
            let screen = sha256(&frame.screen);
            let palette = frame.palette.as_ref().map_or("-".into(), hex);
            assert_eq!(line, [&tag, &screen, &palette], "{tag}: Python");
            assert_eq!(screen, field(recorded(&tag), "screen"), "{tag}: Hatari");
            // A frame without a record keeps the colours before it. The logo is
            // shown with these; the title with sixteen words of LAUNCHER.HA,
            // which disc-app checks.
            if let Some(own) = &frame.palette {
                shown = hex(own);
            }
            if name == "logo" {
                assert_eq!(shown, field(recorded(&tag), "palette"), "{tag}");
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 86);
    assert_eq!(python.next(), None);
}
