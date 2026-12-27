//! The whole-frame gate (faithful-arena-rendering, tasks 6.1 and 6.2): every
//! match frame recorded from the original is composed again from the state the
//! original held and must have the same colour index at each of the 320 x 200
//! pixels.
//!
//! | fixture | what is compared | excluded, and why |
//! |---|---|---|
//! | `frames.ndjson`, `end_frames.ndjson` | 320 x 200 and the sixteen colours of every line | nothing |
//! | `effect_frames.ndjson`, `overlap_frames.ndjson` | the same | nothing |
//! | `body_frames.ndjson`, `exchanged_frames.ndjson` | the same | nothing |
//! | `tile_frames.ndjson`, `players.ndjson` | the same | nothing; drawing calls patched out of these seeds draw nothing here either |
//! | `tile_restore.ndjson` ([`crate::tiles`]) | the whole restore buffer | colours: the buffer is not displayed |
//! | `hud_frames.ndjson` ([`crate::status`]) | lines 0 to 39, pixels and colours | lines 40 to 199: the fixture records the status display alone |
//!
//! Each of these has a `*_st` twin, the same recipe under the oracle's ST
//! timing, compared the same way but for the first line of a raster band
//! (`SPLITS`).
//!
//! The colours are the program's own writes to the palette registers, as the
//! oracle records them (`oracle/README.md`).
//!
//! The reference pictures are not committed. With them under `tmp/`, where
//! the capture scripts leave them, a failure says how many pixels differ.

use disc_assets::DiskImage;
use disc_core::bonus::Held;
use disc_core::career::GameType;
use disc_core::effects::{
    Ghost, Hook, IMPACT_SHOWN, Impact, NEAR_HIT_SHOWN, NearHit, TileFlash, Wall,
};
use disc_core::match_setup::Mode;
use disc_core::{DiscSlot, GameState, PlayerId, Tile};

use super::*;
use crate::frame::HEIGHT;
use crate::frame::fixtures::{Record, records_of, sha256};
use crate::gfx::Art;
use crate::players::tests::{Cells, unhex};
use crate::project::Projection;
use crate::status::names;
use crate::tiles::tests::state_of;

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("../../../../tests/fixtures/", $name))
    };
}

const FRAMES: &str = fixture!("frames.ndjson");
const END_FRAMES: &str = fixture!("end_frames.ndjson");
const EFFECTS: &str = fixture!("effect_frames.ndjson");
const OVERLAPS: &str = fixture!("overlap_frames.ndjson");
const BODIES: &str = fixture!("body_frames.ndjson");
const EXCHANGED: &str = fixture!("exchanged_frames.ndjson");
const TILE_FRAMES: &str = fixture!("tile_frames.ndjson");
const PLAYERS: &str = fixture!("players.ndjson");

// The same recipes under the oracle's ST timing (scripts/st_capture.py).
const FRAMES_ST: &str = fixture!("frames_st.ndjson");
const END_FRAMES_ST: &str = fixture!("end_frames_st.ndjson");
const EFFECTS_ST: &str = fixture!("effect_frames_st.ndjson");
const OVERLAPS_ST: &str = fixture!("overlap_frames_st.ndjson");
const BODIES_ST: &str = fixture!("body_frames_st.ndjson");
const EXCHANGED_ST: &str = fixture!("exchanged_frames_st.ndjson");
const TILE_FRAMES_ST: &str = fixture!("tile_frames_st.ndjson");
const PLAYERS_ST: &str = fixture!("players_st.ndjson");

const OBJECTS: usize = 0x6E00;
const DISCS: usize = 0x6E3E;
const TRAILS: usize = 0x704E;
const MARKS: usize = 0x722E;
const FAR_BANK: usize = 0x7596;
const NEAR_HITS: usize = 0x770E;
const FLASHES: usize = 0x769E;
/// The tables the records' pointers lead into.
const ICON_MASKS: usize = 0x1D51C;
const BARRIER_DITHER: usize = 0xEE6;
const BARRIER_LIST: usize = 0x4F94;
const NEAR_LIST: usize = 0x5EFC;
const NEAR_OFFSETS: usize = 0xA472;
const WALL_OFFSETS: usize = 0x9F3A;
const FLASH_LISTS: usize = 0x5088;
const SIZE_TABLES: usize = 0x4A46;

fn word(bytes: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([bytes[at], bytes[at + 1]])
}

fn long(bytes: &[u8], at: usize) -> usize {
    usize::from(word(bytes, at)) << 16 | usize::from(word(bytes, at + 2))
}

/// Bytes of the original's memory, read at its addresses.
struct Window {
    lo: usize,
    bytes: Vec<u8>,
}

impl Window {
    fn covers(&self, from: usize, to: usize) -> bool {
        from >= self.lo && to <= self.lo + self.bytes.len()
    }

    fn at(&self, address: usize) -> &[u8] {
        &self.bytes[address - self.lo..]
    }

    fn byte(&self, address: usize) -> u8 {
        self.at(address)[0]
    }

    fn word(&self, address: usize) -> usize {
        usize::from(word(self.at(address), 0))
    }

    fn long(&self, address: usize) -> usize {
        long(self.at(address), 0)
    }
}

/// Whether the record has `key`.
fn has(line: &str, key: &str) -> bool {
    line.contains(&format!("\"{key}\":"))
}

/// The items of the list of `key`, brackets and quotes dropped.
fn flat<'a>(line: &'a str, key: &str) -> Vec<&'a str> {
    let at = line.find(&format!("\"{key}\":[")).expect("a list") + key.len() + 3;
    let mut depth = 0;
    let end = line[at..]
        .find(|c| {
            depth += i32::from(c == '[') - i32::from(c == ']');
            depth == 0
        })
        .expect("closed");
    line[at..at + end]
        .split(['[', ']', ','])
        .map(|item| item.trim_matches('"'))
        .filter(|item| !item.is_empty())
        .collect()
}

fn number(text: &str) -> i32 {
    text.parse().expect("a number")
}

struct Setup {
    backdrop: Backdrop,
    pictures: Art,
    memory: Vec<u8>,
    cells: Cells,
}

fn setup() -> Setup {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/disch/DSC");
    let image = DiskImage::open(path).expect("the tracked disk image");
    let memory = image.resident_image().unwrap();
    Setup {
        // Every fixture's seed plays EAGLE, opponent 15.
        backdrop: Backdrop::load(&image, &memory, 15).unwrap(),
        pictures: Art::decode(&image).unwrap(),
        cells: Cells::new(&memory),
        memory,
    }
}

/// A disc record's first `$1e` bytes.
fn disc(bytes: &[u8]) -> DiscSlot {
    DiscSlot {
        world_x: word(bytes, 0) as i16,
        world_y: word(bytes, 2) as i16,
        world_z: word(bytes, 4) as i16,
        active: bytes[0x10],
        aim: if bytes[0x11] != 0 {
            PlayerId::One
        } else {
            PlayerId::Two
        },
        ..DiscSlot::default()
    }
}

/// The depth band of the table `disc+$1a` points to, as a depth.
fn size_depth(bytes: &[u8]) -> i16 {
    ((long(bytes, 0x1A).saturating_sub(SIZE_TABLES) / 0xC0) * 20) as i16
}

/// A point of the court that projects to `(sx, sy)`, for a record that holds
/// only the screen position: every such point draws the same.
fn unproject(to: &Projection, sx: u16, sy: u16) -> (i16, i16, i16) {
    (0..=80)
        .flat_map(|d| (0..=160).flat_map(move |x| (0..=140).map(move |h| (x, h, d))))
        .find(|&(x, h, d)| {
            to.project(x, h, d)
                .is_some_and(|(px, py)| (px as u16, py as u16) == (sx, sy))
        })
        .unwrap_or_else(|| panic!("nothing projects to {sx}, {sy}"))
}

/// The discs and the two trail records of each.
fn discs(state: &mut GameState, r: &Record, line: &str, objects: &Window, to: &Projection) {
    // The records of the last two passes, where the fixture has them: the
    // trails are then disc-core's own, checked against the original's.
    let passes =
        has(line, "discs_1").then(|| ["discs_2", "discs_1"].map(|key| unhex(r.field(key))));
    for slot in 0..8 {
        let record = DISCS + 0x42 * slot;
        state.discs[slot] = disc(objects.at(record));
        if let Some(passes) = &passes {
            for pass in passes {
                let bytes = &pass[0x1E * slot..];
                state.effects.size_depth[slot] = size_depth(bytes);
                state.effects.trail_pass(slot, &disc(bytes));
            }
        }
        state.effects.size_depth[slot] = size_depth(objects.at(record));
        // A free slot's records are stale, and it is not drawn, unless this
        // iteration's draw freed it (`$12582`).
        let drawn = has(line, "order") && flat(line, "order").contains(&&*format!("d{slot}"));
        if !state.discs[slot].occupied() && !drawn {
            state.effects.trail[slot] = [None; 2];
            continue;
        }
        #[allow(clippy::needless_range_loop)] // `age` addresses memory too.
        for age in 0..2 {
            let trail = TRAILS + 0x3C * slot + 0x1E * age;
            let live = objects.byte(trail + 4) & 0x80 != 0;
            let at = (objects.word(trail) as u16, objects.word(trail + 2) as u16);
            let owner = if objects.byte(trail + 8) != 0 {
                PlayerId::One
            } else {
                PlayerId::Two
            };
            let table = || objects.long(trail + 0xA) - SIZE_TABLES - 0x40 * (age + 1);
            if passes.is_none() {
                state.effects.trail[slot][age] = live.then(|| {
                    let (x, height, depth) = unproject(to, at.0, at.1);
                    Ghost {
                        x,
                        height,
                        depth,
                        owner,
                        size_depth: (table() / 0xC0 * 20) as i16,
                    }
                });
                continue;
            }
            let ghost = state.effects.trail[slot][age];
            assert_eq!(ghost.is_some(), live, "{} trail {slot}/{age}", r.name);
            let Some(ghost) = ghost else { continue };
            let (x, y) = to.project(ghost.x, ghost.height, ghost.depth).unwrap();
            assert_eq!((x as u16, y as u16), at, "{} trail {slot}/{age}", r.name);
            assert_eq!(ghost.owner, owner, "{} trail {slot}/{age}", r.name);
            let size = ghost.size_depth as usize / 20 * 0xC0;
            assert_eq!(table(), size, "{} trail {slot}/{age}", r.name);
        }
    }
}

/// The wall marks of `$722e`. A record holds their world points too; without
/// them any point that projects to the slot's screen position draws the same.
fn marks(state: &mut GameState, r: &Record, line: &str, objects: &Window, to: &Projection) {
    let busy = (0..6).filter(|i| objects.byte(MARKS + 0x28 * i + 0xA) != 0);
    let recorded = has(line, "marks").then(|| flat(line, "marks"));
    let rows = recorded.as_ref().map(|f| f.as_chunks::<10>().0);
    if let Some(rows) = rows {
        assert_eq!(busy.clone().count(), rows.len(), "{}: marks", r.name);
    }
    for (n, slot) in busy.enumerate() {
        let at = MARKS + 0x28 * slot;
        let (sx, sy) = (objects.word(at) as u16, objects.word(at + 2) as u16);
        let layer = objects.word(at + 4) as u16 as i16;
        // The list the slot plays names the wall.
        let entry = objects.long(at + 0x10);
        let (wall, list) = [
            (Wall::Side, 0x4F00),
            (Wall::Far, 0x4EB6),
            (Wall::Near, 0x4F4A),
        ]
        .into_iter()
        .find(|&(_, list)| (list..=list + 5 * 14).contains(&entry))
        .expect("a mark's list");
        let (k, count) = ((entry - list) / 14, objects.word(at + 0x14));
        let age = match (objects.byte(at + 0xA), k) {
            (0xFF, 0) => 0,
            // Past the list's end the count is whatever follows it.
            (0xFF, 5) => 13,
            (0xFF, _) => 3 * k + 1 - count,
            (2, _) => usize::from(IMPACT_SHOWN) - 1,
            _ => IMPACT_SHOWN.into(),
        };
        let (x, height, depth) = match rows {
            Some(rows) => {
                let p = |i: usize| number(rows[n][i]) as i16;
                (p(1), p(2), p(3))
            }
            None => unproject(to, sx, sy),
        };
        let (px, py) = to.project(x, height, depth).unwrap();
        assert_eq!((px as u16, py as u16), (sx, sy), "{} mark", r.name);
        state.effects.impacts[slot] = Some(Impact {
            wall,
            x,
            height,
            depth,
            layer,
            age: age as u8,
        });
    }
}

/// The near wall's flashes (`$770e`) and the far tiles' (`$769e`), and the
/// tiles destroyed on this iteration. `before` is the far bank as the
/// iteration began.
fn flashes(state: &mut GameState, r: &Record, s: &Setup, tiles: &Window, before: &[u8]) {
    // `$a484` is patched out of the seeds of the tile and player frames, so
    // their slots never move on and show nothing.
    let near = !has(r.line(), "banks_before") && !no_effects(r.line());
    for (slot, hit) in state
        .effects
        .near_hits
        .iter_mut()
        .enumerate()
        .filter(|_| near)
    {
        let base = NEAR_HITS + 0x14 * slot;
        let live = tiles.byte(base + 0x12);
        if live == 0 {
            continue;
        }
        let offset = tiles.word(base);
        let cell = (1..=8u8)
            .find(|&c| usize::from(word(&s.memory, NEAR_OFFSETS + 2 * usize::from(c))) == offset)
            .expect("a cell's offset");
        let tile_type = match tiles.long(base + 2) {
            0x14D74 => 1,
            0x14E1A => 2,
            other => panic!("{}: no near routine ${other:X}", r.name),
        };
        let age = match live {
            0xFF => ((tiles.long(base + 6) - NEAR_LIST) / 4 - 1) as u8,
            2 => NEAR_HIT_SHOWN - 1,
            _ => NEAR_HIT_SHOWN,
        };
        *hit = Some(NearHit {
            cell,
            tile_type,
            age,
        });
    }

    let tile = |bank: &[u8], cell: usize| Tile {
        tile_type: word(bank, 8 * cell),
        hp: word(bank, 8 * cell + 2) as i16,
    };
    let now = tiles.at(FAR_BANK);
    for (cell, broken) in state.effects.broken.iter_mut().enumerate().skip(1) {
        let was = tile(before, cell);
        if was.walkable() && !tile(now, cell).walkable() {
            *broken = Some(was);
        }
    }
    for (slot, flash) in state.effects.tile_flashes.iter_mut().enumerate() {
        let base = FLASHES + 0x10 * slot;
        let live = tiles.byte(base + 0xC);
        if live == 0 {
            continue;
        }
        let cell = (1..=8u8)
            .find(|&c| {
                usize::from(word(&s.memory, WALL_OFFSETS + 4 * usize::from(c) + 2))
                    == tiles.word(base + 0xE)
            })
            .expect("a cell's offset");
        // `$9f0a`: the list of the tile's type, its next entry at `+$08`.
        let next = tiles.long(base + 8);
        let (tile_type, entry) = (1..=2u16)
            .map(|t| (t, long(&s.memory, FLASH_LISTS + 4 * usize::from(t))))
            .find_map(|(t, list)| {
                (1..=4)
                    .contains(&((next - list) / 4))
                    .then_some((t, (next - list) / 4))
            })
            .expect("a flash list");
        let age = match live {
            0xFF => entry as u8 - 1,
            2 => 4,
            _ => 5,
        };
        *flash = Some(TileFlash {
            cell,
            before: tile(before, cell.into()),
            after: Tile {
                tile_type,
                ..tile(now, cell.into())
            },
            age,
        });
    }
}

/// A record of `players.ndjson` whose seed draws no disc, barrier or effect.
fn no_effects(line: &str) -> bool {
    has(line, "rects") && !has(line, "objects")
}

/// The match a record holds, and the names its status display shows.
fn load(s: &Setup, r: &Record, line: &str, sprites: &SpriteAtlas) -> (GameState, [Name; 2]) {
    let mut state = state_of(r, &s.memory);
    let tiles = Window {
        lo: r.number("state_lo") as usize,
        bytes: unhex(r.field("state")),
    };

    // The players. A record without them has none drawn: `$9d9c` is patched
    // out of its seed.
    let players = if has(line, "players") {
        Some(unhex(r.field("players")))
    } else if tiles.covers(0x6CA0, 0x6D90) && !has(line, "banks_before") {
        Some(tiles.at(0x6CA0)[..0xF0].to_vec())
    } else {
        None
    };
    match players {
        Some(bytes) => state.players = [0, 1].map(|who| s.cells.recorded(&bytes, who)),
        None => state.players.iter_mut().for_each(|p| p.end_done = true),
    }

    // The bonus, the discs, their trails and the wall marks.
    let objects = if has(line, "objects") {
        Some(unhex(r.field("objects")))
    } else if has(line, "bonus_6e00") {
        Some(unhex(r.field("bonus_6e00")))
    } else if has(line, "banks_before") {
        None
    } else {
        Some(tiles.at(OBJECTS)[..0x540].to_vec())
    };
    if let Some(bytes) = objects {
        let objects = Window { lo: OBJECTS, bytes };
        state.bonus.tile = objects.byte(0x6E16);
        state.bonus.barrier = objects.byte(0x6E17);
        state.bonus.pos = objects.word(0x6E36) as u16;
        if state.bonus.tile != 0 {
            state.bonus.grown = ((objects.long(0x6E20) - ICON_MASKS) / 0x40) as u8;
        }
        if objects.covers(DISCS, MARKS) {
            if state.bonus.barrier != 0 {
                state.bonus.grown = ((objects.long(0x6E20) - BARRIER_DITHER) / 32) as u8;
                // `$6e18` names the entry the next draw shows.
                let next = (objects.long(0x6E18) - BARRIER_LIST) / 4;
                state.effects.barrier_draws = if next == 0 { 32 } else { next as u32 };
            }
            discs(&mut state, r, line, &objects, &sprites.projection);
            marks(&mut state, r, line, &objects, &sprites.projection);
        }
    }

    if no_effects(line) {
        // `$12438` is patched out as well.
        state.bonus.barrier = 0;
    }

    // What the far bank was when the iteration began.
    let before = if has(line, "banks_prev") {
        unhex(r.field("banks_prev"))
    } else if has(line, "state_draw") {
        unhex(r.field("state_draw"))[FAR_BANK - tiles.lo..].to_vec()
    } else {
        tiles.at(FAR_BANK).to_vec()
    };
    flashes(&mut state, r, s, &tiles, &before);

    // A struck or falling player: the routine and counter as the draw found
    // them; the draw itself is the simulation's.
    if has(line, "bodies") {
        for (who, pair) in flat(line, "bodies").as_chunks::<2>().0.iter().enumerate() {
            let body = &mut state.effects.bodies[who];
            body.hook = match pair[0] {
                "stand" => Hook::Standing,
                "silhouette" => Hook::Silhouette,
                "behind" => Hook::Sinking { behind_floor: true },
                "front" => Hook::Sinking {
                    behind_floor: false,
                },
                other => panic!("no hook {other}"),
            };
            body.counter = number(pair[1]) as i16;
        }
        // A player already gone was not stepped.
        state.effects.draw_bodies(&state.players.clone());
    }

    // The status display.
    let names = if has(line, "status") {
        let at = line.find("\"status\":").expect("status");
        let status = &line[at..];
        let pair = |key| {
            let items = flat(status, key);
            [0, 1].map(|i| number(items[i]))
        };
        let clock = flat_field(status, "clock");
        state.match_record.clock = std::array::from_fn(|i| unhex(&clock[2 * i..2 * i + 2])[0]);
        state.match_record.score = pair("score").map(|v| v as u16);
        for (i, p) in state.players.iter_mut().enumerate() {
            p.energy = pair("energy")[i] as u16 as i16;
            p.disc_cap = pair("discs")[i] as u16 as i16;
            state.bonus.held[i] = Held {
                code: pair("bonus")[i] as u16,
                ..Held::default()
            };
        }
        let names = flat(status, "names");
        [0, 1].map(|i| unhex(names[i]).try_into().expect("eight bytes"))
    } else {
        // `frames.ndjson`: the whole window, the first character against EAGLE.
        let w = |a: usize, b: usize| [a, b].map(|at| tiles.word(at) as u16);
        state.match_record.clock = tiles.at(0x6C7C)[..4].try_into().expect("four");
        state.match_record.score = w(0x6D12, 0x6D92);
        for (i, p) in state.players.iter_mut().enumerate() {
            p.energy = w(0x6D16, 0x6D94)[i] as i16;
            p.disc_cap = w(0x6D0C, 0x6D8C)[i] as i16;
            state.bonus.held[i] = Held {
                code: w(0x6D1C, 0x6D9A)[i],
                ..Held::default()
            };
        }
        names(GameType::Challenge, [0, 0], 15)
    };
    (state, names)
}

/// A string value inside a nested object.
fn flat_field<'a>(text: &'a str, key: &str) -> &'a str {
    let tag = format!("\"{key}\":\"");
    let rest = &text[text.find(&tag).expect("a string") + tag.len()..];
    &rest[..rest.find('"').expect("closing quote")]
}

fn compose(s: &Setup, state: &GameState, sprites: &SpriteAtlas, names: [Name; 2]) -> Frame {
    match_frame(
        state,
        &s.backdrop,
        sprites,
        &s.pictures.tiles,
        (&s.pictures.status, names),
    )
}

/// The records of `fixture` that are frames.
fn frames_of(fixture: &'static str) -> impl Iterator<Item = (Record, &'static str)> {
    records_of(fixture)
        .into_iter()
        .zip(fixture.lines())
        .filter(|(_, line)| line.contains("\"index_sha256\""))
}

/// The original's picture of a record, if a capture script left it in `tmp/`.
fn picture(dir: &str, name: &str) -> Option<Frame> {
    let base = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tmp");
    if let Ok(pixels) = std::fs::read(format!("{base}/{dir}/{name}.idx")) {
        let mut frame = Frame::new();
        frame.pixels.copy_from_slice(&pixels);
        return Some(frame);
    }
    let screen = std::fs::read(format!("{base}/{dir}/{name}.scr")).ok()?;
    Some(Frame::from_screen(
        screen.as_slice().try_into().ok()?,
        [[0; 16]; HEIGHT],
    ))
}

/// The two lines where Timer B changes colours (`$81a6`, `$8350`), counted
/// from the top. Under the ST's timing the handler can be held off by the
/// instruction it interrupts, and the oracle then dates the writes, or the
/// last of them (colour 15), one line later; which pictures that happens to
/// depends on the CPU's load, not on the match.
const SPLITS: [usize; 2] = [40, 125];

/// Whether `frame` is shown with the recorded colours. With `late_split`, a
/// recording under the ST's timing, either band may begin late on its first
/// line; every other line must match as everywhere.
fn colours_match(frame: &Frame, expected: &str, late_split: bool) -> bool {
    // The colours of a band's first line that are still the band above's:
    // none, all, or colour 15.
    let late: &[(usize, usize)] = if late_split {
        &[(0, 0), (0, 16), (15, 16)]
    } else {
        &[(0, 0)]
    };
    late.iter().any(|top| {
        late.iter().any(|bottom| {
            let mut shown = frame.clone();
            for (line, &(from, to)) in SPLITS.into_iter().zip([top, bottom]) {
                let above = shown.palette[line - 1];
                shown.palette[line][from..to].copy_from_slice(&above[from..to]);
            }
            sha256(&shown.palette_bytes()) == expected
        })
    })
}

/// Compose every frame of `fixture` and compare it whole, pixels and the
/// colours of every line. `two` marks the
/// series match with exchanged sides. Returns how many there were.
fn gate(fixture: &'static str, dir: &str, two: bool) -> usize {
    let s = setup();
    let (mut count, mut wrong) = (0, Vec::new());
    for (r, line) in frames_of(fixture) {
        // The atlas remembers the last picture: none carries over.
        let sprites = SpriteAtlas::load(&s.pictures);
        let (mut state, names) = load(&s, &r, line, &sprites);
        if two {
            state.match_record.mode = Mode::TwoPlayers;
            state.effects.exchanged = true;
        }
        if has(line, "order") {
            let drawn: Vec<String> = far_to_near(&state)
                .into_iter()
                .map(|item| match item {
                    Item::Disc(slot) => format!("d{slot}"),
                    Item::Player(who) => format!("p{}", who + 1),
                    Item::Barrier => "barrier".into(),
                })
                .collect();
            // The last draw of a retiring disc shows nothing: its slot and
            // trails are already empty here.
            let listed: Vec<&str> = flat(line, "order")
                .into_iter()
                .filter(|item| {
                    item.strip_prefix('d').is_none_or(|slot| {
                        let slot: usize = slot.parse().expect("a slot");
                        state.discs[slot].occupied() || state.effects.trail[slot] != [None; 2]
                    })
                })
                .collect();
            assert_eq!(drawn, listed, "{}: draw order", r.name);
        }
        let frame = compose(&s, &state, &sprites, names);
        // The colours of every line, from the program's own palette writes.
        if !colours_match(&frame, r.field("palette_sha256"), dir.ends_with("_st")) {
            wrong.push(format!("{}: colours", r.name));
        }
        if sha256(&frame.pixels) != r.field("index_sha256") {
            let base = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tmp");
            std::fs::write(format!("{base}/{dir}/{}.mine", r.name), &frame.pixels).ok();
            let differ = picture(dir, r.name).map(|mut original| {
                original.palette = frame.palette;
                crate::frame::compare(&frame, &original)
            });
            wrong.push(format!("{}: {differ:?}", r.name));
        }
        count += 1;
    }
    assert!(wrong.is_empty(), "{} of {count}: {wrong:#?}", wrong.len());
    count
}

/// The reference frames, natural play, the seed's own and the idle match's
/// end, where the player who has ended is drawn no more and the winner is up to
/// the last frame: pixels and the colours of every line.
#[test]
fn the_reference_frames_are_the_original_s() {
    let s = setup();
    let mut wrong = Vec::new();
    let mut count = 0;
    for (r, line) in frames_of(FRAMES).chain(frames_of(END_FRAMES)) {
        let sprites = SpriteAtlas::load(&s.pictures);
        let (state, names) = load(&s, &r, line, &sprites);
        wrong.extend(r.check(&compose(&s, &state, &sprites, names)).err());
        count += 1;
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(count, 10);
}

/// Discs, marks, flashes, the bonus icon and the barrier.
#[test]
fn the_effect_frames_are_the_original_s() {
    assert_eq!(gate(EFFECTS, "effects", false), 95);
}

/// Pictures on top of one another.
#[test]
fn the_overlap_frames_are_the_original_s() {
    assert_eq!(gate(OVERLAPS, "effects", false), 41);
}

/// A player struck walking and a faller.
#[test]
fn the_body_frames_are_the_original_s() {
    assert_eq!(gate(BODIES, "bodies", false), 61);
}

/// Two players, sides exchanged, a far tile's flash among them.
#[test]
fn the_exchanged_frames_are_the_original_s() {
    assert_eq!(gate(EXCHANGED, "exchanged", true), 31);
}

/// Tiles hit, flashing, breaking and dissolving.
#[test]
fn the_tile_frames_are_the_original_s() {
    assert_eq!(gate(TILE_FRAMES, "frames", false), 55);
}

/// Both players, standing, walking and throwing.
#[test]
fn the_player_frames_are_the_original_s() {
    assert_eq!(gate(PLAYERS, "players", false), 85);
}

/// The frames again, from recordings under the ST's own schedule of long
/// iterations. `end_frames_st` and the idle frames past VBL 630 are taken at
/// the same place in the match, not the same VBL (scripts/st_capture.py).
#[test]
fn the_st_timing_frames_are_the_original_s() {
    assert_eq!(gate(FRAMES_ST, "frames_st", false), 8);
    assert_eq!(gate(END_FRAMES_ST, "frames_st", false), 2);
    assert_eq!(gate(EFFECTS_ST, "effects_st", false), 92);
    assert_eq!(gate(OVERLAPS_ST, "effects_st", false), 39);
    assert_eq!(gate(BODIES_ST, "bodies_st", false), 61);
    assert_eq!(gate(EXCHANGED_ST, "exchanged_st", true), 31);
    assert_eq!(gate(TILE_FRAMES_ST, "frames_st", false), 55);
    assert_eq!(gate(PLAYERS_ST, "players_st", false), 72);
}

/// The pixels `draw` changes, whatever lies under them.
fn footprint(draw: impl Fn(&mut Frame)) -> Vec<usize> {
    let over = |fill: u8| {
        let mut frame = Frame::new();
        frame.pixels.fill(fill);
        draw(&mut frame);
        (0..frame.pixels.len())
            .filter(move |&i| frame.pixels[i] != fill)
            .collect::<Vec<_>>()
    };
    let mut pixels = [over(0), over(15)].concat();
    pixels.sort_unstable();
    pixels.dedup();
    pixels
}

fn meet(a: &[usize], b: &[usize]) -> bool {
    a.iter().any(|i| b.binary_search(i).is_ok())
}

/// The overlap frames do overlap: a disc both behind and before each player, a
/// player behind the barrier and before it, a disc over a wall mark, the bonus
/// icon under a picture and the near wall's flash over one. The near flash and
/// the marks of layer 0 come after the sorted list in the main loop
/// (`$96d8`-`$96e8`), the other marks and the icon before it.
#[test]
fn the_overlap_frames_put_pictures_on_one_another() {
    const PAIRS: [&str; 10] = [
        "disc under p1",
        "disc over p1",
        "disc under p2",
        "disc over p2",
        "p2 under the barrier",
        "p1 over the barrier",
        "mark under a disc",
        "icon under a picture",
        "near flash over p1",
        "near flash over a disc",
    ];
    let s = setup();
    let mut seen = [0; PAIRS.len()];
    for (r, line) in frames_of(OVERLAPS) {
        let sprites = SpriteAtlas::load(&s.pictures);
        let (state, _) = load(&s, &r, line, &sprites);
        let tiles = &s.pictures.tiles;
        let floor = tiles.floor_mask(&state);
        let to = &sprites.projection;
        let items: Vec<(Item, Vec<usize>)> = far_to_near(&state)
            .into_iter()
            .map(|item| {
                let pixels = footprint(|frame| match item {
                    Item::Disc(slot) => sprites.discs.draw(frame, &state, slot, to, &floor),
                    Item::Player(who) => players::draw(frame, &state, who, &sprites, &floor),
                    Item::Barrier => tiles.draw_barrier(frame, &state),
                });
                (item, pixels)
            })
            .collect();
        let marks = footprint(|f| sprites.effects.draw_marks(f, &state, false, to, &floor));
        let icon = footprint(|f| sprites.effects.draw_icon(f, &state));
        let near = footprint(|f| sprites.effects.draw_near_hits(f, &state));
        // Whether an entry of the list that `under` accepts meets a later one
        // that `over` accepts.
        let under = |a: fn(Item) -> bool, b: fn(Item) -> bool| {
            items.iter().enumerate().any(|(i, (x, px))| {
                a(*x) && items[i + 1..].iter().any(|(y, py)| b(*y) && meet(px, py))
            })
        };
        let disc: fn(Item) -> bool = |i| matches!(i, Item::Disc(_));
        let p1: fn(Item) -> bool = |i| i == Item::Player(0);
        let p2: fn(Item) -> bool = |i| i == Item::Player(1);
        let bar: fn(Item) -> bool = |i| i == Item::Barrier;
        let with = |pixels: &[usize], a: fn(Item) -> bool| {
            items.iter().any(|(x, px)| a(*x) && meet(px, pixels))
        };
        let found = [
            under(disc, p1),
            under(p1, disc),
            under(disc, p2),
            under(p2, disc),
            under(p2, bar),
            under(bar, p1),
            with(&marks, disc),
            with(&icon, |_| true),
            with(&near, p1),
            with(&near, disc),
        ];
        for (n, found) in seen.iter_mut().zip(found) {
            *n += u32::from(found);
        }
    }
    let missing: Vec<_> = PAIRS.iter().zip(seen).filter(|&(_, n)| n == 0).collect();
    assert!(missing.is_empty(), "{missing:?} of {seen:?}");
}
