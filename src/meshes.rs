//! Low-poly fish and shark meshes as flat-shaded triangle soups.
//! Both face +Z, matching the swim orientation in sim::move_birds.

use bevy::{
    asset::RenderAssetUsages,
    math::Vec3,
    mesh::PrimitiveTopology,
    prelude::*,
};

/// Expand a triangle list into duplicated vertices with flat face normals.
/// Low-poly facets read as stylised scales and fins.
/// Shared by fauna and flora mesh builders.
pub(crate) fn triangle_soup(
    meshes: &mut Assets<Mesh>,
    triangles: &[[[f32; 3]; 3]],
) -> Handle<Mesh> {
    let mut positions = Vec::with_capacity(triangles.len() * 3);
    let mut normals = Vec::with_capacity(triangles.len() * 3);
    for [a, b, c] in triangles {
        // Face normal from the first two edges.
        let n = (Vec3::from(*b) - Vec3::from(*a))
            .cross(Vec3::from(*c) - Vec3::from(*a))
            .normalize_or_zero();
        for v in [*a, *b, *c] {
            positions.push(v);
            normals.push([n.x, n.y, n.z]);
        }
    }
    meshes.add(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals),
    )
}

// --- Fish: slim diamond body, forked tail, small dorsal crest ---

const FISH_NOSE: [f32; 3] = [0.0, 0.02, 0.9];
const FISH_TOP: [f32; 3] = [0.0, 0.26, 0.05];
const FISH_RIGHT: [f32; 3] = [0.15, 0.0, 0.05];
const FISH_BOTTOM: [f32; 3] = [0.0, -0.2, 0.05];
const FISH_LEFT: [f32; 3] = [-0.15, 0.0, 0.05];
const FISH_TAIL_TOP: [f32; 3] = [0.0, 0.09, -0.45];
const FISH_TAIL_RIGHT: [f32; 3] = [0.05, 0.0, -0.45];
const FISH_TAIL_BOTTOM: [f32; 3] = [0.0, -0.08, -0.45];
const FISH_TAIL_LEFT: [f32; 3] = [-0.05, 0.0, -0.45];
const FISH_FIN_TOP: [f32; 3] = [0.0, 0.34, -0.95];
const FISH_FIN_BOTTOM: [f32; 3] = [0.0, -0.3, -0.95];
const FISH_DORSAL_FRONT: [f32; 3] = [0.0, 0.24, 0.1];
const FISH_DORSAL_BACK: [f32; 3] = [0.0, 0.18, -0.2];
const FISH_DORSAL_TIP: [f32; 3] = [0.0, 0.42, -0.05];

const FISH_TRIANGLES: [[[f32; 3]; 3]; 15] = [
    // Nose cap into the mid-body diamond; wound against the side quads.
    [FISH_NOSE, FISH_RIGHT, FISH_TOP],
    [FISH_NOSE, FISH_BOTTOM, FISH_RIGHT],
    [FISH_NOSE, FISH_LEFT, FISH_BOTTOM],
    [FISH_NOSE, FISH_TOP, FISH_LEFT],
    // Mid diamond to the tail base: four side quads.
    [FISH_TOP, FISH_RIGHT, FISH_TAIL_RIGHT],
    [FISH_TOP, FISH_TAIL_RIGHT, FISH_TAIL_TOP],
    [FISH_RIGHT, FISH_BOTTOM, FISH_TAIL_BOTTOM],
    [FISH_RIGHT, FISH_TAIL_BOTTOM, FISH_TAIL_RIGHT],
    [FISH_BOTTOM, FISH_LEFT, FISH_TAIL_LEFT],
    [FISH_BOTTOM, FISH_TAIL_LEFT, FISH_TAIL_BOTTOM],
    [FISH_LEFT, FISH_TOP, FISH_TAIL_TOP],
    [FISH_LEFT, FISH_TAIL_TOP, FISH_TAIL_LEFT],
    // Forked caudal fin.
    [FISH_TAIL_TOP, FISH_FIN_TOP, FISH_FIN_BOTTOM],
    [FISH_TAIL_TOP, FISH_FIN_BOTTOM, FISH_TAIL_BOTTOM],
    // Dorsal crest.
    [FISH_DORSAL_FRONT, FISH_DORSAL_TIP, FISH_DORSAL_BACK],
];

// --- Shark: heavy body, tall dorsal, heterocercal tail ---

const SHARK_NOSE: [f32; 3] = [0.0, 0.0, 1.05];
const SHARK_TOP: [f32; 3] = [0.0, 0.3, 0.2];
const SHARK_RIGHT: [f32; 3] = [0.2, 0.0, 0.2];
const SHARK_BOTTOM: [f32; 3] = [0.0, -0.22, 0.2];
const SHARK_LEFT: [f32; 3] = [-0.2, 0.0, 0.2];
const SHARK_TAIL_TOP: [f32; 3] = [0.0, 0.08, -0.7];
const SHARK_TAIL_RIGHT: [f32; 3] = [0.05, 0.0, -0.7];
const SHARK_TAIL_BOTTOM: [f32; 3] = [0.0, -0.06, -0.7];
const SHARK_TAIL_LEFT: [f32; 3] = [-0.05, 0.0, -0.7];
const SHARK_FIN_UPPER: [f32; 3] = [0.0, 0.55, -1.2];
const SHARK_FIN_MID: [f32; 3] = [0.0, 0.02, -0.9];
const SHARK_FIN_LOWER: [f32; 3] = [0.0, -0.25, -1.0];
const SHARK_DORSAL_FRONT: [f32; 3] = [0.0, 0.28, 0.3];
const SHARK_DORSAL_BACK: [f32; 3] = [0.0, 0.24, -0.1];
const SHARK_DORSAL_TIP: [f32; 3] = [0.0, 0.66, 0.15];
const SHARK_PEC_RIGHT_TIP: [f32; 3] = [0.42, -0.14, -0.05];
const SHARK_PEC_RIGHT_BACK: [f32; 3] = [0.14, -0.02, -0.05];
const SHARK_PEC_LEFT_TIP: [f32; 3] = [-0.42, -0.14, -0.05];
const SHARK_PEC_LEFT_BACK: [f32; 3] = [-0.14, -0.02, -0.05];

const SHARK_TRIANGLES: [[[f32; 3]; 3]; 20] = [
    // Nose cap into the mid-body diamond; wound against the side quads.
    [SHARK_NOSE, SHARK_RIGHT, SHARK_TOP],
    [SHARK_NOSE, SHARK_BOTTOM, SHARK_RIGHT],
    [SHARK_NOSE, SHARK_LEFT, SHARK_BOTTOM],
    [SHARK_NOSE, SHARK_TOP, SHARK_LEFT],
    // Mid diamond to the tail base: four side quads.
    [SHARK_TOP, SHARK_RIGHT, SHARK_TAIL_RIGHT],
    [SHARK_TOP, SHARK_TAIL_RIGHT, SHARK_TAIL_TOP],
    [SHARK_RIGHT, SHARK_BOTTOM, SHARK_TAIL_BOTTOM],
    [SHARK_RIGHT, SHARK_TAIL_BOTTOM, SHARK_TAIL_RIGHT],
    [SHARK_BOTTOM, SHARK_LEFT, SHARK_TAIL_LEFT],
    [SHARK_BOTTOM, SHARK_TAIL_LEFT, SHARK_TAIL_BOTTOM],
    [SHARK_LEFT, SHARK_TOP, SHARK_TAIL_TOP],
    [SHARK_LEFT, SHARK_TAIL_TOP, SHARK_TAIL_LEFT],
    // Heterocercal tail: long upper lobe, small lower lobe.
    [SHARK_TAIL_TOP, SHARK_FIN_UPPER, SHARK_FIN_MID],
    [SHARK_TAIL_TOP, SHARK_FIN_MID, SHARK_TAIL_BOTTOM],
    [SHARK_FIN_MID, SHARK_FIN_LOWER, SHARK_TAIL_BOTTOM],
    // Tall dorsal fin.
    [SHARK_DORSAL_FRONT, SHARK_DORSAL_TIP, SHARK_DORSAL_BACK],
    // Pectoral fins swept back and down.
    [SHARK_RIGHT, SHARK_PEC_RIGHT_TIP, SHARK_PEC_RIGHT_BACK],
    [SHARK_LEFT, SHARK_PEC_LEFT_BACK, SHARK_PEC_LEFT_TIP],
    // Snout ridge.
    [SHARK_NOSE, SHARK_TOP, [0.0, 0.12, 0.45]],
    [SHARK_NOSE, [0.0, 0.12, 0.45], SHARK_BOTTOM],
];

pub fn fish_mesh(meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
    triangle_soup(meshes, &FISH_TRIANGLES)
}

pub fn shark_mesh(meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
    triangle_soup(meshes, &SHARK_TRIANGLES)
}