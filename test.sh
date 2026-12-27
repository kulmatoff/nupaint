#!/usr/bin/env bash
# Run each scene in a fresh profile. Godot can exit with code zero on an assertion.
set -euo pipefail
cd "$(dirname "$0")"
engine=${GODOT:-godot}
cargo test --manifest-path rust/Cargo.toml
cargo build --manifest-path rust/Cargo.toml
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
export XDG_DATA_HOME="$scratch/data" XDG_CONFIG_HOME="$scratch/config" XDG_CACHE_HOME="$scratch/cache"
"$engine" --headless --path godot --import >"$scratch/import.log" 2>&1 || { cat "$scratch/import.log"; exit 1; }
# The headless editor can fail to start its local TCP servers in an offline container.
grep -A1 'ERROR:' "$scratch/import.log" || true
if grep -E 'SCRIPT ERROR:|Parse Error|Failed to load|panicked' "$scratch/import.log"; then exit 1; fi
failures=0
run_scene() {
    local file=$1 marker=$2 name=$3
    shift 3
    local log="$scratch/$name.log"
    printf '%-32s' "$name"
    if XDG_DATA_HOME="$scratch/$name" "$engine" --headless --path godot --script "res://$file" --quit-after 1500 "$@" >"$log" 2>&1 &&
        grep -Fq "$marker" "$log" && ! grep -Eq 'ERROR:|panicked|Assertion failed' "$log"; then
        echo PASS
    else
        echo FAIL
        cat "$log"
        failures=$((failures+1))
    fi
}
for file in godot/*smoke.gd; do
    case "$file" in
        godot/smoke.gd) marker="CLIPBOARD FOLDERS AND CLIPPING PASS";;
        godot/studio_smoke.gd) marker="STUDIO PASS";;
        *) marker=$(sed -n 's/.*print("\([^"]*[Pp][Aa][Ss][Ss][^"]*\)").*/\1/p' "$file" | tail -1);;
    esac
    [[ -n "$marker" ]] || { echo "Missing completion marker in $file"; exit 1; }
    run_scene "${file##*/}" "$marker" "$(basename "$file" .gd)"
done
run_scene mod_smoke.gd "SAFE MODE PASS" safe_mode -- --no-mods
exit "$failures"
