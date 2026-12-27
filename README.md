# NuPaint

NuPaint is designed to be a non-confusing software. Suits image-editing, painting, drawing, and animation. Has a 'pixel-art' view for pixel-art.

![NuPaint animation demo](Animation.gif)

Demonstration of animation, shaders, gradient, gif import, particles and text. All made in NuPaint

## Run locally

Install Godot 4.7 and a current stable Rust toolchain. Run these commands from the repository root.

```sh
cargo build --manifest-path rust/Cargo.toml
godot --headless --path godot --import
godot --path godot
```

Install FFmpeg and ffprobe for animated media import, export, and media tests. Save new projects as `.nupaint`.

- [Create a mod pack](mods/README.md) or enable **Mods → NuPaint Essentials** to try the bundled examples.
- [Rust components](rust/src/README.md) and [Godot scenes](godot/scenes/README.md)

Run `./test.sh` in Bash to build and run the Rust and headless Godot tests. Set `GODOT` to the executable path if it isn't on your PATH.

On Linux x86-64, run `./build-linux.sh` with the Godot executable on your PATH or set `GODOT` to its path. Extract the archive in `dist/` and run `NuPaint`. The bundle includes Godot and the optimized Rust library. FFmpeg and ffprobe are separate installs.
