"""Build a desktop release using the host platform's Godot export templates."""
import os
import platform
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent
ENGINE = os.getenv("GODOT", "godot")
SYSTEM = platform.system()
PRESET, LIB, EXE, ARCH = {
    "Linux": ("Linux", "libnupaint.so", "NuPaint", "x86_64"),
    "Windows": ("Windows Desktop", "nupaint.dll", "NuPaint.exe", "x86_64"),
    "Darwin": ("macOS", "libnupaint.dylib", "NuPaint.app", "universal"),
}[SYSTEM]


def run(*args):
    subprocess.run(args, check=True)


def stage(app):
    src = ROOT / "godot"
    app.mkdir()
    for folder in ["fonts", "modding", "scenes"]:
        shutil.copytree(src / folder, app / folder)
    for file in ["project.godot", "minimal.tres", "icon.svg", "icon.svg.import",
                 "nupaint.gdextension.uid"]:
        shutil.copy2(src / file, app)
    cargo = ["cargo", "+stable", "build", "--locked", "--release",
             "--manifest-path", ROOT / "rust/Cargo.toml"]
    target = ROOT / "rust/target"
    if SYSTEM == "Darwin":
        libs = []
        for cpu in ["aarch64", "x86_64"]:
            triple = cpu + "-apple-darwin"
            run("rustup", "target", "add", "--toolchain", "stable", triple)
            run(*cargo, "--target", triple)
            libs.append(target / triple / "release" / LIB)
        run("lipo", "-create", *libs, "-output", app / LIB)
        run("codesign", "--force", "--sign", "-", app / LIB)
    else:
        run(*cargo)
        shutil.copy2(target / "release" / LIB, app)
    key = {"Darwin": "macos", "Windows": "windows", "Linux": "linux"}[SYSTEM]
    config = (src / "nupaint.gdextension").read_text().split("[libraries]")[0]
    (app / "nupaint.gdextension").write_text(config + f'[libraries]\n{key} = "res://{LIB}"\n')
    (app / "export_presets.cfg").write_text(f'''[preset.0]
name="Desktop"
platform="{PRESET}"
runnable=true
export_filter="all_resources"
include_filter=""
exclude_filter=""
export_path=""

[preset.0.options]
application/bundle_identifier="com.kulmatoff.nupaint"
application/identifier="com.kulmatoff.nupaint"
application/modify_resources=false
codesign/codesign=1
binary_format/architecture="{ARCH}"
''')
    run(ENGINE, "--headless", "--path", app, "--import")


def build():
    os.chdir(ROOT)
    dist = ROOT / "dist"
    dist.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        app = Path(tmp) / "app"
        stage(app)
        out = Path(tmp) / "NuPaint"
        out.mkdir()
        shutil.copytree(ROOT / "mods/starter", out / "mods/starter")
        shutil.copy2(ROOT / "mods/README.md", out / "mods")
        run(ENGINE, "--headless", "--path", app, "--export-release", "Desktop", out / EXE)
        binary = out / EXE
        if SYSTEM == "Darwin":
            binary = next((binary / "Contents/MacOS").glob("NuPaint*"))
        result = subprocess.run([binary, "--headless", "--quit-after", "10"],
                                capture_output=True, timeout=90, check=True)
        log = result.stdout + result.stderr
        print(log.decode(errors="replace"))
        if b"ERROR:" in log or b"panicked" in log:
            raise RuntimeError("Export failed its startup check")
        name = dist / f"NuPaint-{PRESET.split()[0]}-{ARCH}"
        if SYSTEM == "Darwin":
            run("ditto", "-c", "-k", "--keepParent", out, name.with_suffix(".zip"))
        else:
            shutil.make_archive(str(name), "gztar" if SYSTEM == "Linux" else "zip",
                                root_dir=tmp, base_dir=out.name)


if __name__ == "__main__":
    build()
