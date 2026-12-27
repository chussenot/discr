use disc_assets::DiskImage;
use disc_core::bonus::Held;
use disc_core::{GameState, PlayerId};

use super::*;
use crate::backdrop::Backdrop;
use crate::frame::compare;
use crate::frame::fixtures::{Record, records, records_of, sha256};

const FIXTURE: &str = include_str!("../../../../tests/fixtures/hud_frames.ndjson");
/// Lines 0-39, the band the display is drawn in.
const AREA: usize = 40 * WIDTH;

fn image() -> DiskImage {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/disch/DSC");
    DiskImage::open(path).expect("the tracked disk image")
}

fn art() -> StatusArt {
    StatusArt::load(&image().resident_image().unwrap()).unwrap()
}

/// The backdrop of the fixtures' opponent, EAGLE.
fn backdrop() -> Backdrop {
    let image = image();
    let memory = image.resident_image().unwrap();
    Backdrop::load(&image, &memory, 15).unwrap()
}

fn numbers<T: std::str::FromStr>(record: &Record, key: &str) -> [T; 2]
where
    T::Err: std::fmt::Debug,
{
    record.pair(key).map(|e| e.parse().expect("a number"))
}

fn hex<const N: usize>(text: &str) -> [u8; N] {
    std::array::from_fn(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).expect("hex"))
}

/// The values a record of the fixture holds, as read from the original.
fn values(record: &Record) -> Values {
    // The ST's words, two's complement.
    let signed = |key| numbers::<u16>(record, key).map(u16::cast_signed);
    Values {
        names: record.pair("names").map(hex),
        score: numbers(record, "score"),
        clock: hex(record.field("clock")),
        energy: signed("energy"),
        discs: signed("discs"),
        bonus: numbers(record, "bonus"),
    }
}

fn of_kind(kind: &str) -> Vec<Record> {
    let all = records_of(FIXTURE);
    all.into_iter()
        .filter(|r| r.field("kind") == kind)
        .collect()
}

/// Each routine of the original run alone over colour 15, so what it sets and
/// what it clears both show.
#[test]
fn every_routine_draws_what_the_original_s_does() {
    let art = art();
    let data = art.0.as_ref().unwrap();
    let records = of_kind("call");
    assert_eq!(records.len(), 68);
    for r in records {
        let v = values(&r);
        let mut frame = Frame::new();
        frame.pixels.fill(15);
        match r.field("part") {
            "labels" => data.labels(&mut frame),
            "names" => data.names(&mut frame, v.names),
            "scores" => data.scores(&mut frame, v.score),
            "timer" => data.timer(&mut frame, v.clock),
            "meters" => data.meters(&mut frame, v.energy),
            "discs" => data.discs(&mut frame, v.discs),
            "bonus" => data.bonuses(&mut frame, v.bonus),
            part => panic!("unknown part {part}"),
        }
        assert_eq!(
            sha256(&frame.pixels[..AREA]),
            r.field("sha256"),
            "{}",
            r.name
        );
        assert!(frame.pixels[AREA..].iter().all(|&p| p == 15), "{}", r.name);
    }
}

/// The finished picture, over the backdrop, in states the original played
/// into: discs changing hands, strikes, a knock out, points, the clock
/// carrying, bonuses picked up and poked.
#[test]
fn the_display_area_equals_the_original_s_in_every_recorded_state() {
    let (art, backdrop) = (art(), backdrop());
    let records = of_kind("frame");
    assert_eq!(records.len(), 37);
    for r in records {
        let mut frame = backdrop.frame();
        art.draw(&mut frame, &values(&r));
        assert_eq!(
            sha256(&frame.pixels[..AREA]),
            r.field("sha256"),
            "{}",
            r.name
        );
    }
}

/// The records show what the requirement says they show.
#[test]
fn the_recorded_states_cover_life_loss_the_discs_and_every_bonus() {
    let all: Vec<Values> = of_kind("frame").iter().map(values).collect();
    for side in 0..2 {
        for code in 1..=5 {
            assert!(all.iter().any(|v| v.bonus[side] == code));
        }
    }
    for energy in [5, 2, 0] {
        assert!(all.iter().any(|v| v.energy[0] == energy));
    }
    for discs in [[0, 4], [1, 3], [2, 2], [3, 1]] {
        assert!(all.iter().any(|v| v.discs == discs));
    }
}

/// The eight reference frames of the renderer, whole band, against the local
/// pictures.
#[test]
fn the_display_area_of_the_reference_frames_equals_the_original_s() {
    let (art, backdrop) = (art(), backdrop());
    let names = names(GameType::Challenge, [0, 0], 15);
    for r in records() {
        let Some(original) = r.reference() else {
            continue;
        };
        let state = r.field("state");
        let base = r.number("state_lo") as usize;
        let word = |at: usize| u16::from_be_bytes(hex(&state[2 * (at - base)..]));
        let pair = |a, b| [word(a), word(b)];
        let v = Values {
            names,
            score: pair(0x6D12, 0x6D92),
            clock: hex(&state[2 * (0x6C7C - base)..]),
            energy: pair(0x6D16, 0x6D94).map(u16::cast_signed),
            discs: pair(0x6D0C, 0x6D8C).map(u16::cast_signed),
            bonus: pair(0x6D1C, 0x6D9A),
        };
        let mut drawn = backdrop.frame();
        drawn.palette = r.palette();
        art.draw(&mut drawn, &v);
        let mut expected = original;
        expected.pixels[AREA..].copy_from_slice(&drawn.pixels[AREA..]);
        assert_eq!(compare(&drawn, &expected), None, "{}", r.name);
    }
}

#[test]
fn the_names_are_those_of_the_records() {
    // The recorded match: the first character against EAGLE.
    let recorded = values(&of_kind("frame")[0]).names;
    assert_eq!(names(GameType::Challenge, [0, 0], 15), recorded);
    // Every name `$9a1a` was given: eight characters, then the roster from
    // EAGLE down, then the training opponent.
    let given: Vec<Name> = of_kind("call")
        .iter()
        .filter(|r| r.field("part") == "names")
        .map(|r| values(r).names[0])
        .collect();
    let ours: Vec<Name> = (0..8)
        .map(|seat| names(GameType::Challenge, [seat, 0], 1)[0])
        .chain(
            (1..=15)
                .rev()
                .map(|n| names(GameType::Challenge, [0, 0], n)[1]),
        )
        .chain([names(GameType::Training, [0, 0], 16)[1]])
        .collect();
    assert_eq!(ours, given);
    assert_eq!(
        names(GameType::TwoPlayers, [2, 4], 15),
        [*b"ZAPPY   ", *b"MAX     "]
    );
}

#[test]
fn the_values_come_from_the_match_s_state() {
    let mut state = GameState::default();
    state.match_record.score = [0x0102, 0x0006];
    state.match_record.clock = [0, 4, 5, 8];
    for (p, (energy, cap)) in state.players.iter_mut().zip([(5, 1), (15, 3)]) {
        (p.energy, p.disc_cap, p.discs_out) = (energy, cap, 1);
    }
    state.bonus.held[PlayerId::Two.index()] = Held {
        code: 4,
        uses: 0,
        frames: 100,
    };
    let v = Values::of(&state, [*b"MACDO   ", *b"EAGLE   "]);
    assert_eq!((v.score, v.clock), ([0x0102, 0x0006], [0, 4, 5, 8]));
    assert_eq!((v.energy, v.discs, v.bonus), ([5, 15], [1, 3], [0, 4]));
}

/// A side that has lost every disc and a match with none at all stay on the
/// screen, whatever the counters say.
#[test]
fn counts_out_of_range_stay_on_the_screen() {
    let art = art();
    for discs in [[0, 0], [-3, 1], [i16::MAX, i16::MAX]] {
        let mut frame = Frame::new();
        art.draw(
            &mut frame,
            &Values {
                names: [*b"\xff  zz   "; 2],
                score: [0xffff; 2],
                clock: [0xff; 4],
                energy: [-1, 99],
                discs,
                bonus: [6, u16::MAX],
            },
        );
    }
}
