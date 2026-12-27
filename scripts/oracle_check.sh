#!/bin/sh
# Differential suite + determinism double-run.  Uses the cached Hatari
# references if they exist; pass --refresh to re-record them (other arguments,
# such as --strict, go to oracle_diff.py too).  Every differential is run even
# when an earlier one fails; the check fails if any did.
set -e
cd "$(dirname "$0")/.."
mise run oracle

SEED=${SEED:-seeds/diff.seed}
FRAMES=${FRAMES:-400}

if [ ! -f "$SEED" ] || [ ! -f "$SEED.json" ]; then
  echo "oracle-check: the differential seed $SEED is missing (never committed)."
  echo "Make seeds/diff.seed with:"
  echo "    xvfb-run -a python3 scripts/collect.py --scenario scenarios/oracle_diff_seed.yaml"
  echo "and record its sha256 in seeds/MANIFEST.md."
  exit 1
fi

mkdir -p tmp
printf '# no input\nj 0 00 00\n' > tmp/idle.script

echo "== determinism: same seed + script twice must be byte-identical"
for i in 1 2; do
  ./oracle/disc-oracle --timing st --seed "$SEED" --script tmp/idle.script \
      --frames "$FRAMES" --window 0x6a00 0x76c0 --trace "tmp/det$i.ndjson"
done
if cmp -s tmp/det1.ndjson tmp/det2.ndjson; then
  echo "   OK: two runs identical ($(wc -l < tmp/det1.ndjson) frames)"
else
  echo "   FAIL: runs differ"; exit 1
fi

FAILED=
run() {  # <name> <heading> <oracle_diff.py arguments>...
  name=$1
  echo
  echo "== differential validation against Hatari ($2)"
  shift 2
  ./scripts/oracle_diff.py "$@" || FAILED="$FAILED $name"
}

run idle "idle" --frames "$FRAMES" --min-agree 385 "$@"
run sweep "joystick sweep" --frames "$FRAMES" --input sweep --min-agree 360 "$@"
run rightfire "right+fire: disc serve path" \
    --frames "$FRAMES" --input rightfire --min-agree 112 "$@"
# 260 frames, not more: past the end of the round the game touches the FDC and
# the oracle aborts by design (see KNOWN_ISSUES).
run leftright "leftright: reaches states 11, 23" \
    --frames 260 --input leftright --min-agree 250 "$@"

if [ -f seeds/rally_f100.seed ] && [ -f tmp/hatari_ref_rally_f100.json ]; then
  echo
  echo "== relayed seed (rally_f100)"
  ./scripts/seed_verify.sh seeds/rally_f100.seed tmp/hatari_ref_rally_f100.json 30 \
      || FAILED="$FAILED rally_f100"
else
  echo
  echo "(relayed seed absent -- mint with scripts/seed_relay.py to include it)"
fi

echo
if [ -n "$FAILED" ]; then
  echo "oracle-check: FAIL:$FAILED"; exit 1
fi
echo "oracle-check: PASS"
