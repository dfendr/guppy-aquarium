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
| Toggle menu | M | — |

Right-click drops a pellet where the cursor meets the water surface;
nearby fish break school to eat it. Sharks chase the nearest fish and
the school scatters around them.

## Control menu

M toggles a dark glass panel of collapsible sections: School (flock
size, speeds, perception, the three flocking weights, colour match,
time scale), Camera (orbit distance, follow stiffness), Water (current
strength and direction), and Look (dither levels, amount, palette
presets). Drag the panel anywhere; it stays out of the way when
closed, with a faint "M · menu" hint in the corner.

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