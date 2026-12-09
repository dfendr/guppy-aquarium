//! Screen space dither post process. Renders after the main 3D pass and
//! rewrites every pixel through the Bayer dither + ramp from dither.wesl.

use bevy::{
    core_pipeline::{schedule::Core3d, Core3dSystems, FullscreenShader},
    prelude::*,
    render::{
        extract_component::{
            ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin,
            UniformComponentPlugin,
        },
        render_resource::{
            binding_types::{sampler, texture_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        view::ViewTarget,
        Render, RenderApp, RenderStartup, RenderSystems,
    },
};

const SHADER_ASSET_PATH: &str = "shaders/dither.wesl";

/// Obra Dinn ramp: warm parchment highlights over deep umber shadow.
pub const OBRA_RAMP_LOW: Vec4 = Vec4::new(0.06, 0.04, 0.03, 1.0);
pub const OBRA_RAMP_HIGH: Vec4 = Vec4::new(0.95, 0.85, 0.62, 1.0);

pub struct DitherPlugin;

impl Plugin for DitherPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            ExtractComponentPlugin::<DitherSettings>::default(),
            UniformComponentPlugin::<DitherSettings>::default(),
        ));

        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };

        render_app
            .add_systems(RenderStartup, init_dither_pipeline)
            .add_systems(
                Render,
                prepare_bind_groups.in_set(RenderSystems::PrepareBindGroups),
            )
            .add_systems(Core3d, dither_pass.in_set(Core3dSystems::PostProcess));
    }
}

/// Settings live on the camera in the main world, extracted to the render
/// world each frame and uploaded as a shader uniform.
#[derive(Component, Clone, Copy, ExtractComponent, ShaderType)]
#[extract_app(RenderApp)]
pub struct DitherSettings {
    pub enabled: f32,
    pub levels: f32,
    pub dither_amount: f32,
    pub screen_size: Vec2,
    pub ramp_low: Vec4,
    pub ramp_high: Vec4,
}

impl Default for DitherSettings {
    fn default() -> Self {
        Self {
            enabled: 1.0,
            levels: 3.0,
            dither_amount: 1.0,
            screen_size: Vec2::ZERO,
            ramp_low: OBRA_RAMP_LOW,
            ramp_high: OBRA_RAMP_HIGH,
        }
    }
}

/// Keeps screen_size fresh so the Bayer pattern stays one texel per pixel.
pub fn sync_screen_size(mut cameras: Query<&mut DitherSettings>, window: Single<&Window>) {
    let size = Vec2::new(
        window.physical_width() as f32,
        window.physical_height() as f32,
    );
    for mut settings in &mut cameras {
        settings.screen_size = size;
    }
}

// --- Render world ---

#[derive(Component)]
struct BindGroups {
    a: (TextureViewId, BindGroup),
    b: (TextureViewId, BindGroup),
}

#[derive(Resource)]
struct DitherPipeline {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    pipeline_id: CachedRenderPipelineId,
}

fn init_dither_pipeline(
    mut commands: Commands,
    render_device: Res<RenderDevice>,
    asset_server: Res<AssetServer>,
    fullscreen_shader: Res<FullscreenShader>,
    pipeline_cache: Res<PipelineCache>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "dither_bind_group_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                uniform_buffer::<DitherSettings>(true),
            ),
        ),
    );
    let sampler = render_device.create_sampler(&SamplerDescriptor::default());
    let shader = asset_server.load(SHADER_ASSET_PATH);
    let vertex_state = fullscreen_shader.to_vertex_state();

    let pipeline_id = pipeline_cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("dither_pipeline".into()),
        layout: vec![layout.clone()],
        vertex: vertex_state,
        fragment: Some(FragmentState {
            shader,
            targets: vec![Some(ColorTargetState {
                format: TextureFormat::Rgba8UnormSrgb,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        ..default()
    });

    commands.insert_resource(DitherPipeline {
        layout,
        sampler,
        pipeline_id,
    });
}

/// The view target ping pongs between two textures; cache a bind group for
/// each and pick the right one at draw time.
fn prepare_bind_groups(
    mut commands: Commands,
    mut views: Query<(Entity, &ViewTarget, Option<&mut BindGroups>)>,
    pipeline: Option<Res<DitherPipeline>>,
    pipeline_cache: Res<PipelineCache>,
    settings_uniforms: Res<ComponentUniforms<DitherSettings>>,
    render_device: Res<RenderDevice>,
) {
    let Some(pipeline) = pipeline else {
        return;
    };
    let Some(settings_binding) = settings_uniforms.uniforms().binding() else {
        return;
    };

    let create_bind_group = |texture: &TextureView| {
        (
            texture.id(),
            render_device.create_bind_group(
                "dither_bind_group",
                &pipeline_cache.get_bind_group_layout(&pipeline.layout),
                &BindGroupEntries::sequential((
                    texture,
                    &pipeline.sampler,
                    settings_binding.clone(),
                )),
            ),
        )
    };

    for (entity, view_target, mut maybe_bind_groups) in &mut views {
        let main = view_target.main_texture_view();
        let other = view_target.main_texture_other_view();

        if let Some(bind_groups) = &mut maybe_bind_groups {
            if bind_groups.a.0 != main.id() {
                bind_groups.a = create_bind_group(main);
            }
            if bind_groups.b.0 != other.id() {
                bind_groups.b = create_bind_group(other);
            }
        } else {
            commands.entity(entity).insert(BindGroups {
                a: create_bind_group(main),
                b: create_bind_group(other),
            });
        }
    }
}

fn dither_pass(
    view: ViewQuery<(
        &ViewTarget,
        &DynamicUniformIndex<DitherSettings>,
        &BindGroups,
    )>,
    pipeline: Option<Res<DitherPipeline>>,
    pipeline_cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let Some(pipeline) = pipeline else {
        return;
    };

    let (view_target, settings_index, bind_groups) = view.into_inner();

    let Some(render_pipeline) = pipeline_cache.get_render_pipeline(pipeline.pipeline_id) else {
        return;
    };

    // Swap the main texture so we read the 3D pass output and write our own.
    let post_process = view_target.post_process_write();

    let (_, bind_group) = if bind_groups.a.0 == post_process.source.id() {
        &bind_groups.a
    } else {
        &bind_groups.b
    };

    let mut render_pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("dither_pass"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: post_process.destination,
            depth_slice: None,
            resolve_target: None,
            ops: Operations::default(),
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });

    render_pass.set_pipeline(render_pipeline);
    render_pass.set_bind_group(0, bind_group, &[settings_index.index()]);
    render_pass.draw(0..3, 0..1);
}