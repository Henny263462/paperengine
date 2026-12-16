//! Renders still frames of shader wallpapers offscreen, so they get a real
//! thumbnail instead of a placeholder. Runs on its own thread with its own
//! wgpu device; frames are cached as PNG in the cache folder.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, anyhow};
use bytemuck::{Pod, Zeroable};
use paperengine_core::{Wallpaper, WallpaperKind, builtin, paths, util};
use sha2::{Digest, Sha256};

pub const W: u32 = 960;
pub const H: u32 = 540;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    resolution: [f32; 2],
    time: f32,
    audio_level: f32,
    mouse: [f32; 2],
    _pad: [f32; 2],
    audio: [[f32; 4]; 16],
}

const FULLSCREEN_VS: &str = r#"
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}
"#;

pub enum Code {
    Wgsl(String),
    Glsl(String),
}

/// Shader source of a wallpaper, ready to compile, if it is a shader.
pub fn shader_code(w: &Wallpaper) -> Option<Code> {
    if w.kind != WallpaperKind::Shader {
        return None;
    }
    if let Some(b) = builtin::find(&w.entry) {
        if w.root.as_os_str().is_empty() {
            return Some(Code::Wgsl(builtin::wgsl_with_globals(b.source)));
        }
    }
    let path = w.entry_path();
    let src = std::fs::read_to_string(&path).ok()?;
    let ext = util::lower_ext(&path);
    Some(if ext == "glsl" || ext == "frag" {
        Code::Glsl(builtin::shadertoy_to_glsl(&src))
    } else if src.contains("struct Globals") {
        Code::Wgsl(src)
    } else {
        Code::Wgsl(builtin::wgsl_with_globals(&src))
    })
}

/// Where the rendered frame of `code` is cached.
pub fn cache_path(code: &Code) -> PathBuf {
    let mut h = Sha256::new();
    match code {
        Code::Wgsl(s) => h.update(s.as_bytes()),
        Code::Glsl(s) => {
            h.update(b"glsl");
            h.update(s.as_bytes());
        }
    }
    h.update(format!("{W}x{H}-v1").as_bytes());
    let hex: String = h.finalize().iter().take(12).map(|b| format!("{b:02x}")).collect();
    paths::cache_dir().join("previews").join(format!("{hex}.png"))
}

fn validate(code: &Code) -> anyhow::Result<()> {
    use wgpu::naga;
    let module = match code {
        Code::Wgsl(src) => naga::front::wgsl::parse_str(src).map_err(|e| anyhow!("WGSL: {}", e.emit_to_string(src)))?,
        Code::Glsl(src) => {
            let mut fe = naga::front::glsl::Frontend::default();
            fe.parse(&naga::front::glsl::Options::from(naga::ShaderStage::Fragment), src)
                .map_err(|e| anyhow!("GLSL: {}", e.emit_to_string(src)))?
        }
    };
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
        .validate(&module)
        .map_err(|e| anyhow!("Shader ungültig: {}", e.into_inner()))?;
    Ok(())
}

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    vs: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    uniforms: wgpu::Buffer,
    target: wgpu::Texture,
    readback: wgpu::Buffer,
}

impl Renderer {
    pub fn new() -> anyhow::Result<Renderer> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::DX12;
        let instance = wgpu::Instance::new(desc);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            ..Default::default()
        }))
        .context("keine GPU")?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("shader-preview"),
            ..Default::default()
        }))?;
        device.on_uncaptured_error(Arc::new(|e| log::error!("wgpu (Vorschau): {e}")));
        let vs = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fullscreen-vs"),
            source: wgpu::ShaderSource::Wgsl(FULLSCREEN_VS.into()),
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
        });
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("preview-target"),
            size: wgpu::Extent3d { width: W, height: H, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("preview-readback"),
            size: (W * 4 * H) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Ok(Renderer { device, queue, vs, layout, bind_group, uniforms, target, readback })
    }

    /// Renders one frame of `code` and returns it as RGBA, W x H.
    pub fn render(&self, code: &Code) -> anyhow::Result<Vec<u8>> {
        validate(code)?;
        let dev = &self.device;
        let fs = match code {
            Code::Wgsl(src) => dev.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("preview-fs"),
                source: wgpu::ShaderSource::Wgsl(src.clone().into()),
            }),
            Code::Glsl(src) => dev.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("preview-fs-glsl"),
                source: wgpu::ShaderSource::Glsl { shader: src.clone().into(), stage: wgpu::naga::ShaderStage::Fragment, defines: &[] },
            }),
        };
        let entry = if matches!(code, Code::Glsl(_)) { "main" } else { "fs_main" };
        let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&self.layout)],
            immediate_size: 0,
        });
        let pipeline = dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("preview"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &self.vs, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &fs,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        // A pleasant moment: some time in, a gentle fake spectrum.
        let mut audio = [[0.0f32; 4]; 16];
        for (i, a) in audio.iter_mut().flatten().enumerate() {
            let x = i as f32 / 63.0;
            *a = (0.75 * (1.0 - x).powf(1.4) * (0.6 + 0.4 * (x * 19.0).sin().abs())).clamp(0.0, 1.0);
        }
        let g = Globals { resolution: [W as f32, H as f32], time: 14.0, audio_level: 0.45, mouse: [0.62, 0.4], _pad: [0.0; 2], audio };
        self.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&g));
        let view = self.target.create_view(&Default::default());
        let mut enc = dev.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &self.target, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(W * 4), rows_per_image: Some(H) },
            },
            wgpu::Extent3d { width: W, height: H, depth_or_array_layers: 1 },
        );
        self.queue.submit([enc.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        self.readback.map_async(wgpu::MapMode::Read, .., move |r| {
            let _ = tx.send(r);
        });
        let _ = dev.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
        rx.recv().context("Readback")?.map_err(|e| anyhow!("Readback: {e}"))?;
        let data = {
            let view = self.readback.get_mapped_range(..).map_err(|e| anyhow!("Readback: {e:?}"))?;
            let mut v = view.to_vec();
            for px in v.chunks_exact_mut(4) {
                px[3] = 255;
            }
            v
        };
        self.readback.unmap();
        Ok(data)
    }
}
