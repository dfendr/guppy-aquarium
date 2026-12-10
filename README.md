# boids

3D boids aquarium: a fish school in a bounded tank, hunted by sharks,
rendered with an Obra Dinn style dither. Bevy 0.20, Rust.

Left alone, the camera drifts into a slow orbit after a few seconds —
a screensaver mood: deep indigo water, muted tropical fish, rising
bubbles.

## Controls

| Action | Keyboard / mouse | Gamepad |
| --- | --- | --- |
| Orbit camera | Left-drag | Right stick |
| Zoom | Mouse wheel | Triggers |
| Feed | Right-click or F | A (South) |
| Follow a fish | Click it | — |
| Release follow | Esc or water click | — |

Right-click drops a pellet where the cursor meets the water surface;
nearby fish break school to eat it. Sharks chase the nearest fish and
the school scatters around them.

## Dev menu

The egui window tunes the sim live: flock size, speeds, perception,
the three flocking weights, time scale, orbit distance and camera
follow, water current (strength and direction), and the dither look
(levels, dither amount, palette presets).

## Run

```sh
cargo run
```

## Layout

- `src/sim.rs` — flocking, tank bounds, orbit camera, shark AI, obstacle avoidance
- `src/meshes.rs` — flat-shaded low-poly fish and shark meshes
- `src/scenery.rs` — sine-relief seabed, rock pillars, rings, wrecks, coral, kelp, boulders
- `src/food.rs` — pellet dropping, sinking, TTL
- `src/bubbles.rs` — ambient rising bubbles
- `src/dither.rs` — post process plugin (Bayer dither + color ramp)
- `assets/shaders/dither.wesl` — the dither shader
- `build.rs` — stages the dither shader next to the built binary
- `src/menu.rs` — dev menu