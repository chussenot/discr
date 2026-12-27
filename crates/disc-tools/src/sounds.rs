//! `--sounds LOG`: the simulation's [`Event::Sound`]s against the sample
//! starts the original made in the same run, frame by frame.
//!
//! The log is `scripts/sound_log.py`'s: one record each time the original
//! reached a start site, started or dropped. It must be unthinned (`--full`)
//! for the frames replayed. Each record is matched with a cue of the same
//! frame; the order within a frame is not compared, because the log cannot
//! order two dropped starts.

use std::path::Path;

use disc_core::{Cue, Event, PlayerId};
use serde::Deserialize;

#[derive(Deserialize)]
struct Record {
    run: String,
    frame: u32,
    site: String,
    priority: u8,
    #[serde(default)]
    sample: Option<String>,
}

/// The cue a start site stands for.
fn cue_at(site: &str) -> Result<Cue, String> {
    Ok(match site {
        "a8ae" | "a98c" => Cue::Throw,
        "a6e8" => Cue::Rebound,
        "a0de" | "a3d8" => Cue::TileHit,
        "a0a4" | "a372" => Cue::TileDestroyed,
        "1115e" | "c996" => Cue::Struck,
        "9baa" | "9c1c" => Cue::Barrier,
        "11086" | "c8d4" => Cue::Parry,
        "105c2" | "10664" | "10722" | "10b2c" | "10bea" | "10f92" => Cue::Fall(PlayerId::One),
        "bebe" | "bf5e" | "c01a" | "c42a" | "c4de" | "c7e0" => Cue::Fall(PlayerId::Two),
        "f190" => Cue::KnockedOut,
        "f144" => Cue::Victory(PlayerId::One),
        "abf0" => Cue::Victory(PlayerId::Two),
        "9792" => Cue::TimeUp,
        other => return Err(format!("unknown start site ${other}")),
    })
}

/// The log of one run, and what the replay has reported so far.
pub struct Sounds {
    log: Vec<Record>,
    heard: Vec<(u32, Cue)>,
    /// Frames replayed: `first..=last`.
    frames: Option<(u32, u32)>,
}

impl Sounds {
    /// The records of `run` in `path`.
    pub fn load(path: &Path, run: &str) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut log = Vec::new();
        for line in text.lines() {
            let record: Record = serde_json::from_str(line).map_err(|e| e.to_string())?;
            if record.run == run {
                cue_at(&record.site)?;
                log.push(record);
            }
        }
        Ok(Self {
            log,
            heard: Vec::new(),
            frames: None,
        })
    }

    /// The events of the tick that produced trace row `frame`.
    pub fn tick(&mut self, frame: u32, events: &[Event]) {
        let first = self.frames.map_or(frame, |(first, _)| first);
        self.frames = Some((first, frame));
        self.heard.extend(events.iter().filter_map(|e| match e {
            Event::Sound(cue) => Some((frame, *cue)),
            _ => None,
        }));
    }

    /// Print the comparison. True if every start of the replayed frames was
    /// reported, nothing else was, and each cue has the site's priority and
    /// sample.
    pub fn report(&self) -> Result<bool, String> {
        let (first, last) = self.frames.unwrap_or((1, 0));
        let mut extra: Vec<Option<(u32, Cue)>> = self.heard.iter().copied().map(Some).collect();
        let (mut matched, mut total, mut later) = (0, 0, 0);
        let mut problems = Vec::new();
        for record in &self.log {
            if record.frame < first || record.frame > last {
                later += 1;
                continue;
            }
            total += 1;
            let cue = cue_at(&record.site)?;
            let found = extra.iter_mut().find(|h| **h == Some((record.frame, cue)));
            let Some(found) = found else {
                problems.push(format!(
                    "frame {}: ${} not reported ({cue:?})",
                    record.frame, record.site
                ));
                continue;
            };
            *found = None;
            let sample = record.sample.as_deref();
            if record.priority != cue.priority() || sample.is_some_and(|s| s != cue.sample()) {
                problems.push(format!(
                    "frame {}: ${} is {} p{}, the cue {cue:?} says {} p{}",
                    record.frame,
                    record.site,
                    sample.unwrap_or("(dropped)"),
                    record.priority,
                    cue.sample(),
                    cue.priority()
                ));
            } else {
                matched += 1;
            }
        }
        for (frame, cue) in extra.iter().flatten() {
            problems.push(format!("frame {frame}: {cue:?} reported, no start there"));
        }
        println!(
            "\nsounds: {matched} of {total} starts match (frame, sample, priority) in rows \
             {first}..={last}; {later} record(s) outside them"
        );
        for p in &problems {
            println!("  {p}");
        }
        Ok(problems.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use crate::{Cli, run};

    fn path(name: &str) -> String {
        format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
    }

    /// `original-audio` 4.1: recorded runs replayed, every sample start of the
    /// original reported on its frame with its sample and priority, and
    /// nothing else (`tests/fixtures/sound_events.provenance.md`, which says
    /// which mechanic each run covers).
    #[test]
    fn the_recorded_runs_sound_where_the_original_does() {
        let log = path("sound_events.ndjson");
        for (run_name, trace, computed) in [
            ("idle", "match_idle", true),
            ("rand6", "sound_rand6", true),
            ("hold_up", "sound_hold_up", true),
            ("patch_p1_dies", "sound_patch_p1_dies", true),
            ("patch_clock", "sound_patch_clock", true),
            ("patch_two_down", "sound_patch_two_down", false),
            ("patch_two10", "sound_patch_two10", false),
            ("patch_two15", "sound_patch_two15", false),
        ] {
            let trace = path(&format!("{trace}.ndjson"));
            let mut args = vec!["tracecheck", &trace, "--sounds", &log];
            args.extend(["--sounds-run", run_name]);
            if computed {
                args.push("--computed-opponent");
            }
            assert_eq!(run(&Cli::parse_from(args)), Ok(true), "{run_name}");
        }
    }

    /// The same runs under ST timing (bd discr-1e1.1.2.21), each still holding
    /// the start sites it is kept for.
    #[test]
    fn the_recorded_runs_of_st_timing_sound_where_the_original_does() {
        let log = path("sound_events_st.ndjson");
        let records: Vec<serde_json::Value> = std::fs::read_to_string(&log)
            .expect("the log")
            .lines()
            .map(|l| serde_json::from_str(l).expect("a record"))
            .collect();
        for (run_name, trace, computed, sites) in [
            (
                "idle",
                "match_idle_st",
                true,
                ["a98c", "a6e8", "f190"].as_slice(),
            ),
            ("rand6", "sound_rand6_st", true, &["105c2"]),
            ("hold_up", "sound_hold_up_st", true, &["10b2c", "abf0"]),
            ("patch_p1_dies", "sound_patch_p1_dies_st", true, &["f190"]),
            ("patch_clock", "sound_patch_clock_st", true, &["9792"]),
            (
                "patch_two_down",
                "sound_patch_two_down_st",
                false,
                &["c4de", "f144"],
            ),
            ("patch_two10", "sound_patch_two10_st", false, &["c8d4"]),
            ("patch_two15", "sound_patch_two15_st", false, &["bebe"]),
        ] {
            for site in sites {
                assert!(
                    records
                        .iter()
                        .any(|r| r["run"] == run_name && r["site"] == *site),
                    "{run_name}: no start at ${site}"
                );
            }
            let trace = path(&format!("{trace}.ndjson"));
            let mut args = vec!["tracecheck", &trace, "--sounds", &log];
            args.extend(["--sounds-run", run_name]);
            if computed {
                args.push("--computed-opponent");
            }
            assert_eq!(run(&Cli::parse_from(args)), Ok(true), "{run_name}");
        }
    }

    /// The ST log of every programme reaches every start site the legacy one
    /// does.
    #[test]
    fn the_st_sound_log_reaches_the_legacy_sites() {
        let sites = |name: &str| -> std::collections::BTreeSet<String> {
            std::fs::read_to_string(path(name))
                .expect("the log")
                .lines()
                .map(|l| {
                    let r: serde_json::Value = serde_json::from_str(l).expect("a record");
                    r["site"].as_str().expect("a site").to_owned()
                })
                .collect()
        };
        let legacy = sites("sound_starts.ndjson");
        let st = sites("sound_starts_st.ndjson");
        assert_eq!(legacy.difference(&st).next(), None);
    }
}
