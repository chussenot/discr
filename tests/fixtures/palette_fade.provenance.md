# palette_fade.ndjson

The original's palette fade (`$8250`-`$82f2`), one record per VBL, for six
starting states. Call 0 is the input.

    python3 scripts/fade_probe.py            # or --check

Oracle only, seed `match_challenge.seed` (sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`), with the
two `lea $8240.w,A0` of the routine retargeted to RAM `$0400` and the handler's
tail at `$82f4` replaced by `rts` in a temporary copy (the oracle models no
palette register). Not compared with Hatari.

Shows: one level per gun every third VBL; a fade in only adds (a gun above its
target stays); a flag clears one step after the colours arrive; with both flags
set the fade in runs first and reloads the shared counter.
