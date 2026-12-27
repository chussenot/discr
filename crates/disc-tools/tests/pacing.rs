//! The original's pass schedule and PRNG stride, checked on recordings of the
//! original (openspec `main-loop-pacing` group 1). Nothing here runs
//! `disc-core`: these are the facts group 2 and 3 build on.
//!
//! See `reports/main-loop-pacing.md`.

use serde_json::Value;
use std::path::PathBuf;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn read(path: &PathBuf) -> Vec<Value> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn num(v: &Value, key: &str) -> u64 {
    v[key].as_u64().unwrap_or_else(|| panic!("no {key} in {v}"))
}

/// A gap this long between iterations means the loop was left (round or match
/// setup): `$9690` clears `$6ab8`, so the first iteration back runs one pass.
const LOOP_LEFT: usize = 16;

/// `(span in frames, passes)` of every complete loop iteration in a run of
/// consecutive frames. An iteration starts in a row with `outer` set.
fn iterations(rows: &[Value]) -> Vec<(usize, u64)> {
    let starts: Vec<usize> = (0..rows.len())
        .filter(|&i| num(&rows[i], "outer") != 0)
        .collect();
    starts
        .windows(2)
        .map(|w| {
            assert_eq!(num(&rows[w[0]], "outer"), 1, "two iterations in a frame");
            let passes = rows[w[0]..w[1]].iter().map(|r| num(r, "updates")).sum();
            (w[1] - w[0], passes)
        })
        .collect()
}

/// `$96ba`-`$96cc`, `$9716`-`$972e`: an iteration runs as many passes as the
/// one before it took frames.
#[test]
fn passes_equal_the_previous_iterations_span() {
    let mut names: Vec<_> = std::fs::read_dir(fixtures())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "ndjson"))
        .collect();
    names.sort();

    let (mut traces, mut catch_ups) = (0, 0);
    for path in names {
        let rows = read(&path);
        if ["vbl_6ab4", "updates", "outer"]
            .iter()
            .any(|k| rows[0].get(k).is_none())
        {
            continue; // not a per-frame trace
        }
        traces += 1;
        // A thinned trace is checked run by run.
        let next = |v: u64| (v + 1) & 0xffff;
        for run in rows.chunk_by(|a, b| next(num(a, "vbl_6ab4")) == num(b, "vbl_6ab4")) {
            // A match recorded from its set-up under ST timing: the first VBL
            // falls inside the first iteration before it has opened, so the
            // row before it, set-up's, is part of its span.
            let entering = |r: &Value| r["player"][0]["state"] == 0x1c;
            let set_up = (0..run.len().saturating_sub(1)).find(|&i| {
                entering(&run[i])
                    && (i == 0 || !entering(&run[i - 1]))
                    && num(&run[i], "outer") == 0
                    && num(&run[i + 1], "outer") == 1
            });
            let opening = set_up.map(|i| run[..=i].iter().filter(|r| num(r, "outer") != 0).count());
            for (k, w) in iterations(run).windows(2).enumerate() {
                let (span, passes) = (w[0].0 + usize::from(opening == Some(k)), w[1].1);
                let want = if span > LOOP_LEFT { 1 } else { span as u64 };
                assert_eq!(passes, want, "{}: iteration {}", path.display(), k + 1);
                catch_ups += usize::from(span > 1);
            }
        }
    }
    // Seven oracle traces and one Hatari recording had columns when this was
    // written, with 163 iterations that had to catch up.
    assert!(traces >= 8, "{traces} traces");
    assert!(catch_ups >= 163, "{catch_ups} catch-up iterations");
}

/// `$d2cc` adds `$6ab5` to the generator on every draw. It is the low byte of
/// the frame counter the trace row samples, except after a VBL lands inside a
/// call that is still drawing.
#[test]
fn every_draw_reads_the_frames_stride_unless_a_vbl_lands_inside_the_call() {
    let calls = read(&fixtures().join("ai_stride.ndjson"));
    let (mut two_pass, mut crossed, mut late) = (0, 0, 0);
    for c in &calls {
        let vbl = num(c, "vbl");
        assert_eq!(num(c, "vbl_in"), vbl, "call entered in another frame: {c}");
        let inside = num(c, "vbl_out") != vbl;
        crossed += u64::from(inside);
        two_pass += u64::from(num(c, "updates") == 2);
        for d in c["draws"].as_array().unwrap() {
            // [draw site, $6ab4 at the draw, how many in a row]
            let at = d[1].as_u64().unwrap();
            if at != vbl {
                assert!(inside && at == vbl + 1, "stride from elsewhere: {c}");
                late += d[2].as_u64().unwrap();
            }
        }
    }
    assert_eq!(calls.len(), 1934);
    assert_eq!((two_pass, crossed, late), (147, 2, 4));
}

/// A PAL frame on the ST, in CPU cycles (512 per line, 313 lines).
const FRAME_CYCLES: u64 = 160_256;

/// Why `match_idle`'s iterations take two frames: the work of each one, in the
/// oracle's cycles (`scripts/pacing_cost.py`), against the frame. The sound
/// interrupt is part of the bill: most long iterations fit without it.
#[test]
fn an_iteration_takes_two_frames_exactly_when_its_work_overruns_one() {
    let trace = read(&fixtures().join("match_idle.ndjson"));
    let starts: Vec<u64> = trace
        .iter()
        .filter(|r| num(r, "outer") != 0)
        .map(|r| num(r, "frame"))
        .collect();
    let costs = read(&fixtures().join("pacing_cost.ndjson"));

    let (mut checked, mut long, mut fit_without_sound) = (0, 0, 0);
    for c in &costs {
        let Ok(k) = starts.binary_search(&num(c, "row")) else {
            panic!("no iteration at {c}");
        };
        let Some(next) = starts.get(k + 1) else {
            continue;
        };
        let elapsed = num(c, "elapsed");
        let over = elapsed > FRAME_CYCLES;
        assert_eq!(next - starts[k], 1 + u64::from(over), "row {}", starts[k]);
        checked += 1;
        long += u64::from(over);
        fit_without_sound += u64::from(over && elapsed - num(c, "sound_cycles") <= FRAME_CYCLES);
    }
    assert_eq!((checked, long, fit_without_sound), (878, 27, 20));
}
