#!/usr/bin/env bash
# Bundle the Linux x86-64 Godot executable and release extension for local testing.
set -euo pipefail
cd "$(dirname "$0")"
engine=$(command -v "${GODOT:-godot}")
cargo build --release --manifest-path rust/Cargo.toml
mkdir -p dist
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
export XDG_DATA_HOME="$stage/data" XDG_CONFIG_HOME="$stage/config" XDG_CACHE_HOME="$stage/cache"
name=NuPaint-linux-x86_64
root="$stage/$name"
app="$root/app"
mkdir -p "$app" "$root/mods"
cp -R godot/{fonts,modding,scenes,project.godot,minimal.tres,icon.svg,icon.svg.import,nupaint.gdextension.uid} "$app/"
cp -R mods/{README.md,starter} "$root/mods/"
cp rust/target/release/libnupaint.so "$app/"
sed '/^windows\|^macos/d;s|res://../rust/target/[^/]*/|res://|' godot/nupaint.gdextension >"$app/nupaint.gdextension"
cp "$engine" "$root/Godot"
cat >"$root/NuPaint" <<'LAUNCH'
#!/bin/sh
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
exec "$here/Godot" --path "$here/app" "$@"
LAUNCH
chmod +x "$root/NuPaint"
cat >"$stage/licenses.gd" <<'SCRIPT'
extends SceneTree
func _initialize():
    var out=FileAccess.open(ProjectSettings.globalize_path("res://").path_join("../Godot-LICENSE.txt"),FileAccess.WRITE)
    out.store_line(Engine.get_license_text())
    for item in Engine.get_copyright_info():
        out.store_line(item.name)
        for part in item.parts:
            out.store_line(str(part.copyright)+" "+str(part.license))
    var licenses=Engine.get_license_info()
    for key in licenses:
        out.store_line(key+"\n"+licenses[key])
    out.close()
    quit()
SCRIPT
"$root/NuPaint" --headless --import >"$stage/import.log" 2>&1 || { cat "$stage/import.log"; exit 1; }
if grep -E 'SCRIPT ERROR|Failed to load|panicked' "$stage/import.log"; then exit 1; fi
"$root/NuPaint" --headless --script "$stage/licenses.gd"
test -s "$root/Godot-LICENSE.txt"
rm -rf "$app/.godot/editor" "$app/.godot/shader_cache"
"$root/NuPaint" --headless --quit-after 8 2>&1 | tee "$stage/run.log"
if grep -E 'ERROR:|panicked' "$stage/run.log"; then exit 1; fi
tar -C "$stage" -czf "$stage/$name.tar.gz" "$name"
mv "$stage/$name.tar.gz" dist/
