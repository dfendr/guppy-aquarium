//! Flora grown from rewriting rules: L-system branching coral (a
//! stochastic Lindenmayer grammar read by a 3D turtle) and anemone
//! colonies with radiating tentacles. Both merge into one mesh per
//! colony, so a bed of them stays cheap.

use bevy::{mesh::Indices, prelude::*};
use rand::Rng;

use crate::meshes::triangle_soup;

/// L-system rewrite iterations; two keeps colonies legible.
const ITERATIONS: u32 = 2;
/// Branch angle at each '+'/'-' in radians.
const BRANCH_ANGLE: f32 = 0.55;
/// Trunk segment length in mesh units.
const STEP: f32 = 1.0;
/// Tube sides per segment: hexagonal reads as coral at bed scale.
const SIDES: u32 = 6;
/// Radius taper per generation.
const TAPER: f32 = 0.72;
/// Anemone tentacle strands per colony.
const TENTACLES: usize = 14;

/// Grow one stochastic L-system coral colony as a merged mesh.
pub fn coral_mesh(meshes: &mut Assets<Mesh>, rng: &mut impl Rng) -> Handle<Mesh> {
    // Parallel rewriting: every F branches the same generation step.
    let mut word = String::from("F");
    for _ in 0..ITERATIONS {
        let branch = if rng.random_bool(0.5) { "+" } else { "-" };
        word = word.replace('F', &format!("F[{branch}F]F{branch}F"));
    }

    // 3D turtle: F draws, +/- bend, brackets push and pop the pose.
    let mut tris: Vec<[[f32; 3]; 3]> = Vec::new();
    let mut pos = Vec3::ZERO;
    let mut rot = Quat::IDENTITY;
    // Per-colony trunk thickness: thin fans to thick brains.
    let mut radius = rng.random_range(0.18..0.5);
    let mut stack: Vec<(Vec3, Quat, f32)> = Vec::new();

    for ch in word.chars() {
        match ch {
            'F' => {
                let dir = rot * Vec3::Y;
                let end = pos + dir * STEP;
                push_tube(&mut tris, pos, end, radius, radius * TAPER);
                pos = end;
                radius *= TAPER;
            }
            '+' => rot *= Quat::from_axis_angle(Vec3::Z, BRANCH_ANGLE),
            '-' => rot *= Quat::from_axis_angle(Vec3::Z, -BRANCH_ANGLE),
            '[' => stack.push((pos, rot, radius)),
            ']' => {
                if let Some(p) = stack.pop() {
                    pos = p.0;
                    rot = p.1;
                    radius = p.2;
                }
            }
            _ => {}
        }
    }
    triangle_soup(meshes, &tris)
}

/// Anemone: squashed holdfast dome with a ring of tentacles.
pub fn anemone_mesh(meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
    let mut tris: Vec<[[f32; 3]; 3]> = Vec::new();

    // Holdfast: the sphere's own triangles, squashed low.
    let sphere = Mesh::from(Sphere::default());
    if let (
        Some(bevy::mesh::VertexAttributeValues::Float32x3(sp)),
        Some(Indices::U32(idx)),
    ) = (sphere.attribute(Mesh::ATTRIBUTE_POSITION), sphere.indices())
    {
        for tri in idx.chunks(3) {
            let flat: Vec<[f32; 3]> = tri
                .iter()
                .map(|i| {
                    let v = sp[*i as usize];
                    [v[0], v[1] * 0.45 + 0.1, v[2]]
                })
                .collect();
            tris.push([flat[0], flat[1], flat[2]]);
        }
    }
    // Tentacles radiate up and out from the rim.
    for i in 0..TENTACLES {
        let angle = i as f32 / TENTACLES as f32 * core::f32::consts::TAU;
        let base = Vec3::new(angle.cos() * 0.4, 0.2, angle.sin() * 0.4);
        let tip = base + Vec3::new(angle.cos() * 0.5, 1.1, angle.sin() * 0.5);
        push_tube(&mut tris, base, tip, 0.09, 0.03);
    }
    triangle_soup(meshes, &tris)
}

/// Append a tapered hexagonal tube between two points, flat shaded.
fn push_tube(tris: &mut Vec<[[f32; 3]; 3]>, a: Vec3, b: Vec3, r1: f32, r2: f32) {
    let dir = (b - a).normalize_or_zero();
    if dir.length_squared() < 1e-6 {
        return;
    }
    // Any stable perpendicular basis around the segment.
    let helper = if dir.abs().y > 0.9 { Vec3::X } else { Vec3::Y };
    let right = dir.cross(helper).normalize_or_zero();
    let fwd = dir.cross(right).normalize_or_zero();

    let ring = |center: Vec3, r: f32, k: u32| -> Vec3 {
        let t = k as f32 / SIDES as f32 * core::f32::consts::TAU;
        center + (right * t.cos() + fwd * t.sin()) * r
    };
    for k in 0..SIDES {
        let p1 = ring(a, r1, k);
        let p2 = ring(a, r1, k + 1);
        let p3 = ring(b, r2, k + 1);
        let p4 = ring(b, r2, k);
        // One wall quad as two triangles; winding sets the normal.
        tris.push([p1.to_array(), p2.to_array(), p3.to_array()]);
        tris.push([p1.to_array(), p3.to_array(), p4.to_array()]);
    }
}
