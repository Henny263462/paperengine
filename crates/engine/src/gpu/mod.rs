//! Shared wgpu device and the native renderers (image, shader).

mod image;
mod shader;

use std::sync::Arc;

use anyhow::Context;
use bytemuck::{Pod, Zeroable};
use paperengine_core::config::FitMode;
use winit::window::Window;

pub use shader::ShaderCode;

pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub name: String,
}

impl Gpu {
    pub fn new() -> anyhow::Result<Gpu> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::DX12;
        let instance = wgpu::Instance::new(desc);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            compatible_surface: None,
            ..Default::default()
        }))
        .context("no GPU adapter")?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("paperengine"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
            ..Default::default()
        }))?;
        device.on_uncaptured_error(Arc::new(|e| log::error!("wgpu: {e}")));
        let info = adapter.get_info();
        Ok(Gpu { name: format!("{} ({:?})", info.name, info.backend), instance, adapter, device, queue })
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Globals {
    pub resolution: [f32; 2],
    pub time: f32,
    pub audio_level: f32,
    pub mouse: [f32; 2],
    pub _pad: [f32; 2],
    pub audio: [[f32; 4]; 16],
}

enum Kind {
    Image { texture_size: (u32, u32), fit: FitMode, uniforms: wgpu::Buffer },
    Shader { uniforms: wgpu::Buffer },
}

/// A wgpu surface on one wallpaper window plus what it draws.
pub struct NativeView {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    kind: Kind,
    pub animated: bool,
}

impl NativeView {
    fn make_surface(gpu: &Gpu, window: Arc<Window>) -> anyhow::Result<(wgpu::Surface<'static>, wgpu::SurfaceConfiguration)> {
        let size = window.inner_size();
        let surface = gpu.instance.create_surface(window)?;
        let mut config = surface
            .get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1))
            .context("surface not supported by adapter")?;
        // Plain (non-sRGB) format: shaders and images output display values.
        let caps = surface.get_capabilities(&gpu.adapter);
        if let Some(f) = caps.formats.iter().find(|f| !f.is_srgb()) {
            config.format = *f;
        }
        config.present_mode = wgpu::PresentMode::Fifo;
        config.desired_maximum_frame_latency = 1;
        surface.configure(&gpu.device, &config);
        Ok((surface, config))
    }

    fn pipeline(gpu: &Gpu, layout: &wgpu::BindGroupLayout, vs: &wgpu::ShaderModule, fs: &wgpu::ShaderModule, fs_entry: &str, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
        let dev = &gpu.device;
        let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("wallpaper"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: vs, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: fs,
                entry_point: Some(fs_entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    pub fn resize(&mut self, gpu: &Gpu, w: u32, h: u32) {
        if w == 0 || h == 0 || (w == self.config.width && h == self.config.height) {
            return;
        }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&gpu.device, &self.config);
        self.update_image_uniforms(gpu);
    }

    pub fn render(&mut self, gpu: &Gpu, globals: Option<&Globals>) {
        if let (Kind::Shader { uniforms }, Some(g)) = (&self.kind, globals) {
            gpu.queue.write_buffer(uniforms, 0, bytemuck::bytes_of(g));
        }
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&gpu.device, &self.config);
                return;
            }
            _ => return,
        };
        let view = frame.texture.create_view(&Default::default());
        let mut enc = gpu.device.create_command_encoder(&Default::default());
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
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit([enc.finish()]);
        gpu.queue.present(frame);
    }
}
