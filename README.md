# boids

3D boids flying through the clouds, rendered with an Obra Dinn style dither.
Bevy 0.20, Rust.

## Controls

| Action | Keyboard / mouse | Gamepad |
| --- | --- | --- |
| Steer | Mouse (click to grab pointer) or A/D | Left stick |
| Speed up | W | Right trigger |
| Slow down | S | Left trigger |
| Predator mode | Tab | A (South) |
| Glide mode | G | Y (North) |
| Flap (glide mode) | Hold Space | Hold B (East) |
| Release pointer | Esc | — |

In predator mode the flock flees you. Tab back and you rejoin it.
In glide mode you fall: hold the flap key to beat your wings, and
moving fast enough slows the sink to a glide.

## Dev menu

The egui window on the right tunes the sim live: flock size, speeds,
perception, the three flocking weights, time scale, wind (strength
and direction), the cloud seed (reseed rolls a fresh procedural sky),
and the dither look (levels, dither amount, palette presets).

## Run

```sh
cargo run
```

## Layout

- `src/sim.rs` — flocking, player control, glide physics, chase camera
- `src/dither.rs` — post process plugin (Bayer dither + color ramp)
- `assets/shaders/dither.wesl` — the dither shader
- `src/menu.rs` — dev menu
- `src/clouds.rs` — seeded generative cloud field, wind drift
- `src/sky.rs` — procedural gradient sky sphere