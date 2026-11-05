// L'aperçu d'Ultimine : les contours des blocs concernés, dessinés dans la frame. Injecté comme
// `horizon_client_render::gfx::native_render::ultimine_preview`, le client y publie la silhouette.
use super::{WorldDrawn, wgpu};
use std::sync::Mutex;

/// Un segment entre deux coins de blocs.
pub type Segment = ([i32; 3], [i32; 3]);

static SEGMENTS: Mutex<Vec<Segment>> = Mutex::new(Vec::new());
static RENDERER: Mutex<Option<Renderer>> = Mutex::new(None);

const SHADER: &str = r#"
struct Uniforms {
    view_proj: mat4x4<f32>,
    size: vec2<f32>,
    depth_size: vec2<f32>,
};
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var depth: texture_depth_2d;

const NEAR_W: f32 = 0.001;
// Moitié de la largeur du trait, en pixels.
const HALF_WIDTH: f32 = 1.0;
// La marge du test de profondeur : relative, donc proportionnelle à la distance.
const DEPTH_MARGIN: f32 = 1.003;

@vertex
fn vs(
    @builtin(vertex_index) index: u32,
    @location(0) a: vec3<f32>,
    @location(1) b: vec3<f32>,
) -> @builtin(position) vec4<f32> {
    var ca = u.view_proj * vec4<f32>(a, 1.0);
    var cb = u.view_proj * vec4<f32>(b, 1.0);
    if ca.w < NEAR_W && cb.w < NEAR_W {
        return vec4<f32>(2.0, 2.0, 0.0, 1.0);
    }
    if ca.w < NEAR_W {
        ca = mix(ca, cb, (NEAR_W - ca.w) / (cb.w - ca.w));
    }
    if cb.w < NEAR_W {
        cb = mix(cb, ca, (NEAR_W - cb.w) / (ca.w - cb.w));
    }
    let half_size = u.size * 0.5;
    let along = (cb.xy / cb.w - ca.xy / ca.w) * half_size;
    let length_px = length(along);
    var dir = vec2<f32>(1.0, 0.0);
    if length_px > 0.0001 {
        dir = along / length_px;
    }
    let normal = vec2<f32>(-dir.y, dir.x);
    var ends = array<f32, 6>(0.0, 1.0, 1.0, 0.0, 1.0, 0.0);
    var sides = array<f32, 6>(-1.0, -1.0, 1.0, -1.0, 1.0, 1.0);
    let clip = mix(ca, cb, ends[index]);
    let offset = normal * sides[index] * HALF_WIDTH / half_size * clip.w;
    return vec4<f32>(clip.xy + offset, clip.z, clip.w);
}

@fragment
fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(p.xy * u.depth_size / u.size);
    // La profondeur est inversée : plus grand veut dire plus proche.
    if p.z * DEPTH_MARGIN < textureLoad(depth, at, 0) {
        discard;
    }
    return vec4<f32>(1.0, 1.0, 1.0, 0.9);
}
"#;

const UNIFORM_SIZE: u64 = 80;
const INSTANCE_SIZE: u64 = 24;

struct Renderer {
    /// Après une perte du GPU, le jeu crée un autre device : rien de celui-ci ne resservirait.
    device: wgpu::Device,
    format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniforms: wgpu::Buffer,
    instances: wgpu::Buffer,
    capacity: u64,
}

impl Renderer {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Ultimine preview"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Ultimine preview"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Ultimine preview"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let attributes = [
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 0,
                shader_location: 0,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 12,
                shader_location: 1,
            },
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Ultimine preview"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: INSTANCE_SIZE,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Ultimine preview uniforms"),
            size: UNIFORM_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let capacity = 1024;
        Renderer {
            device: device.clone(),
            format,
            pipeline,
            layout,
            uniforms,
            instances: Self::instance_buffer(device, capacity),
            capacity,
        }
    }

    fn instance_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Ultimine preview segments"),
            size: capacity * INSTANCE_SIZE,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Remplace la silhouette dessinée. Vide, rien n'est dessiné.
pub fn publish(segments: Vec<Segment>) {
    *lock(&SEGMENTS) = segments;
}

pub fn has_edges() -> bool {
    !lock(&SEGMENTS).is_empty()
}

pub fn draw(world: &mut WorldDrawn<'_>) {
    let segments = lock(&SEGMENTS).clone();
    if segments.is_empty() {
        return;
    }
    let mut guard = lock(&RENDERER);
    let usable = |r: &Renderer| r.format == world.color_format && r.device == *world.device;
    if !guard.as_ref().is_some_and(usable) {
        *guard = Some(Renderer::new(world.device, world.color_format));
    }
    let Some(renderer) = guard.as_mut() else {
        return;
    };
    let count = segments.len() as u64;
    if count > renderer.capacity {
        renderer.capacity = count.next_power_of_two();
        renderer.instances = Renderer::instance_buffer(world.device, renderer.capacity);
    }

    let relative = |corner: [i32; 3]| {
        [
            (f64::from(corner[0]) - world.camera.x) as f32,
            (f64::from(corner[1]) - world.camera.y) as f32,
            (f64::from(corner[2]) - world.camera.z) as f32,
        ]
    };
    let mut instances = Vec::with_capacity(segments.len() * INSTANCE_SIZE as usize);
    for (a, b) in &segments {
        for value in relative(*a).into_iter().chain(relative(*b)) {
            instances.extend_from_slice(&value.to_ne_bytes());
        }
    }
    world.queue.write_buffer(&renderer.instances, 0, &instances);

    let mut uniforms = Vec::with_capacity(UNIFORM_SIZE as usize);
    let sizes = [
        world.size[0] as f32,
        world.size[1] as f32,
        world.depth_size[0] as f32,
        world.depth_size[1] as f32,
    ];
    for value in world.view_proj.to_cols_array().into_iter().chain(sizes) {
        uniforms.extend_from_slice(&value.to_ne_bytes());
    }
    world.queue.write_buffer(&renderer.uniforms, 0, &uniforms);

    let group = world.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Ultimine preview"),
        layout: &renderer.layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: renderer.uniforms.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(world.depth),
            },
        ],
    });
    let mut pass = world.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Ultimine preview"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: world.color_view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    pass.set_pipeline(&renderer.pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.set_vertex_buffer(0, renderer.instances.slice(..count * INSTANCE_SIZE));
    pass.draw(0..6, 0..count as u32);
}
