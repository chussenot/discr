#!/bin/sh
# Take the original game's files out of git, on request.
#
# The repository tracks the 1990 game's own files (owner decision, 2026-12-27:
# they stay). This script is for the day they must leave, for example before
# the repository is made public:
#
#   assets/disch/      the hard-disk adaptation; the game reads assets/disch/DSC
#   assets/original/   the floppy's files
#   Disc (1990)(Loriciel)[cr Exo-7].st     the floppy image
#
# With no option it only lists what it would do and changes nothing.
#
#   --apply      stop tracking those files and ignore them from now on. The
#                copies on disk stay, so the game and the tests keep working
#                here. Nothing is committed: the change is left staged.
#   --purge      with --apply: also delete the copies on disk.
#   --with-tos   also treat emutos-512k-1.4/ (the EmuTOS ROM) this way. EmuTOS
#                is free software (GPL) and is not the game's, so by default it
#                stays.
#
# What this does NOT do: it does not commit, push, or rewrite history. The
# files remain in every earlier commit until history is rewritten, which is a
# separate, irreversible step that needs a forced push.
set -eu

cd "$(dirname "$0")/.."

apply=0
purge=0
with_tos=0
for arg in "$@"; do
    case "$arg" in
        --apply) apply=1 ;;
        --purge) purge=1 ;;
        --with-tos) with_tos=1 ;;
        -h|--help) sed -n '2,25p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "strip_originals: unknown option $arg" >&2; exit 2 ;;
    esac
done
if [ "$purge" = 1 ] && [ "$apply" = 0 ]; then
    echo "strip_originals: --purge needs --apply" >&2
    exit 2
fi

DISK="Disc (1990)(Loriciel)[cr Exo-7].st"
list=$(mktemp)
trap 'rm -f "$list"' EXIT

git ls-files -z -- assets/disch assets/original "$DISK" > "$list"
if [ "$with_tos" = 1 ]; then
    git ls-files -z -- emutos-512k-1.4 >> "$list"
fi

count=$(tr -cd '\0' < "$list" | wc -c | tr -d ' ')
if [ "$count" = 0 ]; then
    echo "strip_originals: none of the original's files is tracked; nothing to do."
    exit 0
fi

echo "Tracked files of the original ($count):"
tr '\0' '\n' < "$list" | sed 's/^/  /'

if [ "$apply" = 0 ]; then
    echo
    echo "Nothing changed. Run again with --apply to stop tracking them"
    echo "(mise run strip-originals -- --apply). See --help."
    exit 0
fi

if [ "$purge" = 1 ]; then
    xargs -0 git rm -q -f -- < "$list"
else
    xargs -0 git rm -q --cached -- < "$list"
fi

# Keep them out from now on. *.st and *.img are already ignored.
ignore() {
    grep -qxF "$1" .gitignore || printf '%s\n' "$1" >> .gitignore
}
grep -qxF "# The original game's files (scripts/strip_originals.sh)" .gitignore ||
    printf '\n%s\n' "# The original game's files (scripts/strip_originals.sh)" >> .gitignore
ignore "assets/disch/"
ignore "assets/original/"
if [ "$with_tos" = 1 ]; then
    ignore "emutos-512k-1.4/"
fi
git add .gitignore

echo
if [ "$purge" = 1 ]; then
    echo "Removed from git and from disk; .gitignore updated. The change is staged."
else
    echo "No longer tracked; the copies on disk are kept; .gitignore updated."
    echo "The change is staged."
fi
cat <<'EOF'

Still to do by hand:
  * commit:  git commit -m "chore: stop tracking the original game's files"
  * a clone made after that commit has no game data: the game then needs
    DISCR_DSC=<path to DSC>, and the tests and gates that read
    assets/disch/DSC fail until the file is put back at that path.
  * the files are still in the history of every earlier commit.
EOF
