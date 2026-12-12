import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> material_tint: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> material_rim_pow: f32;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> material_bottom_y: f32;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var<uniform> material_soft_len: f32;

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    // Rim fade kills the hard cone silhouette.
    let n = normalize(mesh.world_normal);
    let v = normalize(view.world_position.xyz - mesh.world_position.xyz);
    let rim = pow(max(dot(n, v), 0.0), material_rim_pow);
    // Length fade dissolves the base cap into the water.
    let fade = clamp((mesh.world_position.y - material_bottom_y) / material_soft_len, 0.0, 1.0);
    let amount = material_tint.a * rim * fade;
    // Add blending is premultiplied.
    return vec4(material_tint.rgb * amount, amount);
}