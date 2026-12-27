![NuPaint interface](preview.png)

# NuPaint

NuPaint is designed to be a non-confusing software. Suits image-editing, painting, drawing, and animation. Has a 'pixel-art' view for pixel-art.

![NuPaint animation demo](Animation.gif)

Demonstration of animation, shaders, gradient, gif import, particles and text. All made in NuPaint under 10 minutes.

## For pixel artists

- Turn on **View → Optimize for Pixel Art** for crisp pixels at high zoom. Use **Pencil** at 1 px for fine details.
- Enable **Tools → Tiled mode** to spot seams in repeating textures. Choose which edges and corners repeat under **Tools → Tile sides**.
- Turn on **Tools → Symmetry** to mirror strokes. Use **Symmetry settings…** to move or rotate the mirror axis.
- When resizing an animation during export, choose **Nearest • pixel art** to keep edges sharp.

## Mods

Enable **Mods → NuPaint Essentials** to try the bundled brushes, shaders, and particle effects.

To install a pack, choose **Mods → Open Mods Folder** and copy in the folder containing `mod.json`. Select **Mods → Reload Packs**, then click the pack’s name to enable it. You can also [create your own pack](mods/README.md).

## Run locally

Install Godot 4.7 and a current stable Rust toolchain. Run these commands from the repository root.

```sh
cargo build --manifest-path rust/Cargo.toml
godot --headless --path godot --import
godot --path godot
```

Install FFmpeg and ffprobe for animated media import, export, and media tests. Save new projects as `.nupaint`.

- [Rust components](rust/src/README.md) and [Godot scenes](godot/scenes/README.md)

Run `./test.sh` in Bash to build and run the Rust and headless Godot tests. Set `GODOT` to the executable path if it isn't on your PATH.

On Linux x86-64, run `./build-linux.sh` with the Godot executable on your PATH or set `GODOT` to its path. Extract the archive in `dist/` and run `NuPaint`. The optimized build runs without the Godot editor. Install the matching Godot export templates before building. FFmpeg and ffprobe are separate installs.
