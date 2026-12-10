# guppy-aquarium

3D boids aquarium in Bevy: fish schools, shark hunters, screensaver
mood — deep indigo water, muted tropical hues, drifting motes and
bubbles, idle camera drift.

![The tank](shots/scene.png)
![The control panel](shots/menu.png)

## Run

```sh
cargo run
```

## Controls

| Action | Input |
| --- | --- |
| Orbit / zoom | Left-drag / wheel |
| Feed | Right-click or F |
| Follow a fish | Click it |
| Release follow | Esc |
| Toggle menu | M |

## Layout

- `src/sim.rs` — flocking, tank bounds, orbit camera, shark AI
- `src/meshes.rs` — low-poly fish and shark meshes
- `src/scenery.rs` — seabed, pillars, coral, kelp, water volume
- `src/bubbles.rs`, `src/motes.rs` — ambient particles; motes ride the current
- `src/food.rs` — pellets
- `src/dither.rs`, `assets/shaders/dither.wesl` — dither post process
- `src/menu.rs` — control panel

The menu's Look section switches between smooth and Obra Dinn /
Paper / Game Boy dither presets.