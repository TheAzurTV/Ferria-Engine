//! GPU-рендер через wgpu: 3D-кубы, линии сетки/осей, оверлей выделения и 2D-квады.

use eframe::egui_wgpu;
use std::sync::{Arc, Mutex};

pub const MAX_VERTS: usize = 20000;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex3D {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct VertexLine {
    pub pos: [f32; 3],
    pub color: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex2D {
    pub pos: [f32; 2],
    pub color: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Uniforms {
    pub view_proj: [[f32; 4]; 4],
    pub light_dir: [f32; 3],
    pub unlit: f32,
}

impl Default for Uniforms {
    fn default() -> Self {
        Self {
            view_proj: [[0.0; 4]; 4],
            light_dir: [0.45, 0.85, 0.3],
            unlit: 0.0,
        }
    }
}

#[derive(Default)]
pub struct RenderData {
    pub uniforms: Uniforms,
    pub vertices_3d: Vec<Vertex3D>,
    pub vertices_lines: Vec<VertexLine>,
    pub vertices_overlay: Vec<VertexLine>,
    pub vertices_2d: Vec<Vertex2D>,
}

#[derive(Default, Clone, Copy)]
struct DrawCounts {
    v3d: u32,
    vlines: u32,
    voverlay: u32,
    v2d: u32,
}

struct GpuResources {
    pipeline_3d: wgpu::RenderPipeline,
    pipeline_lines: wgpu::RenderPipeline,
    pipeline_2d: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    uniform_bind_group: wgpu::BindGroup,
    vb_3d: wgpu::Buffer,
    vb_lines: wgpu::Buffer,
    vb_overlay: wgpu::Buffer,
    vb_2d: wgpu::Buffer,
    counts: DrawCounts,
}

impl GpuResources {
    fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("uniform_layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniform_buffer"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let uniform_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("uniform_bind_group"),
            layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pipeline_layout"),
            bind_group_layouts: &[&uniform_layout],
            push_constant_ranges: &[],
        });

        let shader_3d = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shader_3d"),
            source: wgpu::ShaderSource::Wgsl(SHADER_3D.into()),
        });
        let shader_lines = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shader_lines"),
            source: wgpu::ShaderSource::Wgsl(SHADER_LINES.into()),
        });
        let shader_2d = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shader_2d"),
            source: wgpu::ShaderSource::Wgsl(SHADER_2D.into()),
        });

        let make_pipeline = |shader: &wgpu::ShaderModule,
                             layout: &wgpu::PipelineLayout,
                             topology: wgpu::PrimitiveTopology,
                             blend: wgpu::BlendState,
                             stride: u64,
                             attrs: &[wgpu::VertexAttribute]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("ferria_pipeline"),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some("vs_main"),
                    buffers: &[wgpu::VertexBufferLayout {
                        array_stride: stride,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: attrs,
                    }],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target_format,
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    unclipped_depth: false,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    conservative: false,
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };

        let attrs_3d = [
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 12, shader_location: 1 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 24, shader_location: 2 },
        ];
        let attrs_line = [
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 12, shader_location: 1 },
        ];
        let attrs_2d = [
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 0, shader_location: 0 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 8, shader_location: 1 },
        ];

        let pipeline_3d = make_pipeline(
            &shader_3d, &pipeline_layout, wgpu::PrimitiveTopology::TriangleList,
            wgpu::BlendState::REPLACE, std::mem::size_of::<Vertex3D>() as u64, &attrs_3d,
        );
        let pipeline_lines = make_pipeline(
            &shader_lines, &pipeline_layout, wgpu::PrimitiveTopology::LineList,
            wgpu::BlendState::REPLACE, std::mem::size_of::<VertexLine>() as u64, &attrs_line,
        );
        let pipeline_2d = make_pipeline(
            &shader_2d, &pipeline_layout, wgpu::PrimitiveTopology::TriangleList,
            wgpu::BlendState::ALPHA_BLENDING, std::mem::size_of::<Vertex2D>() as u64, &attrs_2d,
        );

        let make_vb = |size: u64| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vb"),
            size,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let vb_3d = make_vb((MAX_VERTS * std::mem::size_of::<Vertex3D>()) as u64);
        let vb_lines = make_vb((MAX_VERTS * std::mem::size_of::<VertexLine>()) as u64);
        let vb_overlay = make_vb((MAX_VERTS * std::mem::size_of::<VertexLine>()) as u64);
        let vb_2d = make_vb((MAX_VERTS * std::mem::size_of::<Vertex2D>()) as u64);

        Self {
            pipeline_3d, pipeline_lines, pipeline_2d,
            uniform_buffer, uniform_bind_group,
            vb_3d, vb_lines, vb_overlay, vb_2d,
            counts: DrawCounts::default(),
        }
    }
}

pub struct FerriaCallback {
    pub data: Arc<Mutex<RenderData>>,
    pub target_format: wgpu::TextureFormat,
}

impl egui_wgpu::CallbackTrait for FerriaCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if callback_resources.get::<GpuResources>().is_none() {
            callback_resources.insert(GpuResources::new(device, self.target_format));
        }
        let res = callback_resources.get_mut::<GpuResources>().unwrap();
        let data = self.data.lock().unwrap();

        queue.write_buffer(&res.uniform_buffer, 0, bytemuck::bytes_of(&data.uniforms));

        let n3d = data.vertices_3d.len().min(MAX_VERTS);
        if n3d > 0 {
            queue.write_buffer(&res.vb_3d, 0, bytemuck::cast_slice(&data.vertices_3d[..n3d]));
        }
        let nl = data.vertices_lines.len().min(MAX_VERTS);
        if nl > 0 {
            queue.write_buffer(&res.vb_lines, 0, bytemuck::cast_slice(&data.vertices_lines[..nl]));
        }
        let nover = data.vertices_overlay.len().min(MAX_VERTS);
        if nover > 0 {
            queue.write_buffer(&res.vb_overlay, 0, bytemuck::cast_slice(&data.vertices_overlay[..nover]));
        }
        let n2d = data.vertices_2d.len().min(MAX_VERTS);
        if n2d > 0 {
            queue.write_buffer(&res.vb_2d, 0, bytemuck::cast_slice(&data.vertices_2d[..n2d]));
        }

        res.counts = DrawCounts {
            v3d: n3d as u32,
            vlines: nl as u32,
            voverlay: nover as u32,
            v2d: n2d as u32,
        };
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &egui_wgpu::CallbackResources,
    ) {
        let Some(res) = callback_resources.get::<GpuResources>() else { return; };
        let c = res.counts;

        // 1. Сетка/оси/гизмо (позади всего)
        if c.vlines > 0 {
            render_pass.set_pipeline(&res.pipeline_lines);
            render_pass.set_bind_group(0, &res.uniform_bind_group, &[]);
            render_pass.set_vertex_buffer(0, res.vb_lines.slice(..));
            render_pass.draw(0..c.vlines, 0..1);
        }
        // 2. Твёрдые 3D-грани
        if c.v3d > 0 {
            render_pass.set_pipeline(&res.pipeline_3d);
            render_pass.set_bind_group(0, &res.uniform_bind_group, &[]);
            render_pass.set_vertex_buffer(0, res.vb_3d.slice(..));
            render_pass.draw(0..c.v3d, 0..1);
        }
        // 3. 2D-спрайты
        if c.v2d > 0 {
            render_pass.set_pipeline(&res.pipeline_2d);
            render_pass.set_bind_group(0, &res.uniform_bind_group, &[]);
            render_pass.set_vertex_buffer(0, res.vb_2d.slice(..));
            render_pass.draw(0..c.v2d, 0..1);
        }
        // 4. Оверлей: выделение, каркас, 2D-гизмо
        if c.voverlay > 0 {
            render_pass.set_pipeline(&res.pipeline_lines);
            render_pass.set_bind_group(0, &res.uniform_bind_group, &[]);
            render_pass.set_vertex_buffer(0, res.vb_overlay.slice(..));
            render_pass.draw(0..c.voverlay, 0..1);
        }
    }
}

const SHADER_3D: &str = r#"
struct Uniforms { view_proj: mat4x4<f32>, light_dir: vec3<f32>, unlit: f32 };
@group(0) @binding(0) var<uniform> u: Uniforms;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
};
struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) normal: vec3<f32>,
};
@vertex fn vs_main(in: VsIn) -> VsOut {
    var o: VsOut;
    o.clip = u.view_proj * vec4<f32>(in.pos, 1.0);
    o.color = in.color;
    o.normal = in.normal;
    return o;
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if (u.unlit > 0.5) {
        return vec4<f32>(in.color, 1.0);
    }
    let l = normalize(u.light_dir);
    let n = normalize(in.normal);
    let shade = 0.35 + 0.65 * max(dot(n, l), 0.0);
    return vec4<f32>(in.color * shade, 1.0);
}
"#;

const SHADER_LINES: &str = r#"
struct Uniforms { view_proj: mat4x4<f32>, light_dir: vec3<f32>, unlit: f32 };
@group(0) @binding(0) var<uniform> u: Uniforms;
struct VsIn { @location(0) pos: vec3<f32>, @location(1) color: vec3<f32> };
struct VsOut { @builtin(position) clip: vec4<f32>, @location(0) color: vec3<f32> };
@vertex fn vs_main(in: VsIn) -> VsOut {
    var o: VsOut;
    o.clip = u.view_proj * vec4<f32>(in.pos, 1.0);
    o.color = in.color;
    return o;
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> { return vec4<f32>(in.color, 1.0); }
"#;

const SHADER_2D: &str = r#"
struct Uniforms { view_proj: mat4x4<f32>, light_dir: vec3<f32>, unlit: f32 };
@group(0) @binding(0) var<uniform> u: Uniforms;
struct VsIn { @location(0) pos: vec2<f32>, @location(1) color: vec4<f32> };
struct VsOut { @builtin(position) clip: vec4<f32>, @location(0) color: vec4<f32> };
@vertex fn vs_main(in: VsIn) -> VsOut {
    var o: VsOut;
    o.clip = u.view_proj * vec4<f32>(in.pos, 0.0, 1.0);
    o.color = in.color;
    return o;
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> { return in.color; }
"#;
