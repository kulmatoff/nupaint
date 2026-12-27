# NuPaint mod packs

Open **Mods → Open Mods Folder**. Make a folder for your pack and put a UTF-8 `mod.json` inside it. Choose **Mods → Reload Packs**, then enable the pack by name. **Pack Details** lists installed items and validation errors. Run with `-- --no-mods` to skip activating packs.

[NuPaint Essentials](starter/mod.json) is a working example. Start with this smaller pack.

```json
{
  "api": 2,
  "id": "night_sky",
  "name": "Night Sky",
  "brushes": [
    { "name": "Ring", "mask": "sat(2 - abs(radius - 0.72) * 20)", "spacing": 110 }
  ],
  "particles": [
    { "name": "Orbit", "x": "0.4*cos(2*pi*(age+seed))", "y": "0.4*sin(2*pi*(age+seed))", "opacity": "sin(pi*age)", "defaults": { "amount": 45, "radius": 5, "velocity": 180 } }
  ],
  "shaders": [
    { "name": "Blue shift", "r": "r*(1-p)", "b": "b + r*p" }
  ]
}
```

Use a unique ASCII identifier for `id`. Each category is optional. Names are limited to 40 characters. A manifest can contain up to 64 items and 256 KiB. Each item is limited to 8 KiB. NuPaint reads formulas as data. It does not load GDScript, native libraries or the old API 1 entry points.

## Brushes

Select the tip in the brush menu. The required `mask` formula produces opacity from 0 to 1 on a 128 × 128 tip. The circular footprint uses centered coordinates `x` and `y` from −1 to 1, `radius` from the center and `angle` in radians. Positive Y points down. Set `spacing` from 1 to 400 percent of the brush diameter. The default is 10.

## Particles

Choose **Tools → Particle Layer** and select the effect. Required formulas `x` and `y` describe offsets from the emitter in units of velocity times lifetime. The renderer adds wind and gravity. Optional formulas include `size` as a radius multiplier, `opacity` from 0 to 1 and `tint` from start color to end color.

Available inputs are `age` (normalized lifetime), `time` (seconds after playback settings), `index` (normalized particle index), `seed` and `phase` (stable random fractions), and `depth` (0.45 to 1). Defaults can specify `amount`, `seed`, `speed`, `offset`, `lifetime`, `x` and `y` (emitter percentages), `velocity`, `wind`, `gravity`, `radius`, `trail`, `softness`, `opacity`, `start_color` and `end_color`. Use six hex digits for colors.

## Shaders

Open **Layer shader settings → Custom shader**. Pick a formula, set Mix and the P, Q and S controls, then position the pass in **Order**. Each layer or group has one custom shader slot. Only inputs used by a formula appear. Name them with an optional `"labels": {"p":"Amplitude","q":"Frequency","s":"Speed"}` object. Labels accept up to 16 characters. The controls can be keyframed. Use a parent group for another live pass.

Optional `u` and `v` formulas choose a source pixel using normalized canvas coordinates `x`, `y`, time in seconds `time`, and normalized controls `p`, `q`, `s`. Sampling clamps to the nearest edge. Optional `r`, `g`, `b`, `a` formulas read the sampled channels, also normalized, and calculate independent outputs. Missing channels retain the sample. Define at least one output or sample coordinate.

Projects embed custom shader and particle definitions. Disabling a pack removes it from new selections. Existing layers retain their saved definition. Brush marks are ordinary pixels.

## Formula reference

Use decimal numbers, parentheses, `pi`, unary minus, and `+ - * /`. Functions are `sin`, `cos`, `abs`, `sqrt`, `floor`, `fract`, `sat` (clamp to 0–1), `min(a,b)`, `max(a,b)`, `step(edge,value)` and `noise(x,y)`. Angles use radians. Near-zero divisors return zero. Each expression permits up to 512 bytes, 64 compiled instructions and 16 nesting levels.
