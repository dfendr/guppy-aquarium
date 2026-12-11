# guppy-aquarium

3D boids aquarium in Bevy: fish schools, shark hunters, jellyfish,
krill clouds, mantas and one whale, under god rays and a rippling
light ceiling. Screensaver mood with idle camera drift.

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
- `src/flora.rs` — L-system branching coral and anemone colonies
- `src/jellyfish.rs` — pulsing bells with Kuramoto-synced glow
- `src/plankton.rs` — krill clouds riding wandering anchors
- `src/fauna.rs` — manta rays and the whale leviathan
- `src/atmosphere.rs` — god rays and the rippling light ceiling
- `src/bubbles.rs`, `src/motes.rs` — ambient particles; motes ride the current
- `src/food.rs` — pellets
- `src/dither.rs`, `assets/shaders/dither.wesl` — dither post process
  plus a saturation/vignette grade in every mode
- `src/menu.rs` — control panel

## Algorithms

The life runs on the classic artificial-life algorithms:

- **Boids** (Reynolds 1987) — separation / alignment / cohesion for
  the fish schools, with obstacle steering and predator flee.
- **L-systems** (Lindenmayer 1968) — the coral colonies are parallel
  string rewriting read by a 3D turtle.
- **Kuramoto model** — jellyfish bells are coupled phase oscillators;
  waves of bioluminescence travel across the swarm.
- **Lissajous cruise paths** — mantas and the whale migrate on slow
  multi-axis sine paths; krill hold near wandering anchors and bolt
  from sharks.

The menu's Look section switches between smooth and Obra Dinn /
Paper / Game Boy dither presets.