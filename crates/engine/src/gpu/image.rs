//! Image renderer: a texture drawn with a fit mode.

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use paperengine_core::config::FitMode;
use winit::window::Window;

use super::{Gpu, Kind, NativeView};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ImageUniforms {
    /// uv = (screen_uv - offset) * scale
    scale: [f32; 2],
    offset: [f32; 2],
}

const IMAGE_WGSL: &str = r#"
struct Img { scale: vec2<f32>, offset: vec2<f32> };
@group(0) @binding(0) var<uniform> u: Img;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
struct Out { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> Out {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    var o: Out;
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    o.uv = vec2<f32>(x, y);
    return o;
}
@fragment
fn fs_main(in: Out) -> @location(0) vec4<f32> {
    let uv = (in.uv - u.offset) * u.scale;
    if (uv.x < 0.0 || uv.y < 0.0 || uv.x > 1.0 || uv.y > 1.0) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
    return vec4<f32>(textureSample(tex, samp, uv).rgb, 1.0);
}
"#;

impl NativeView {
    pub fn new_image(gpu: &Gpu, window: Arc<Window>, img: image::RgbaImage, fit: FitMode) -> anyhow::Result<NativeView> {
        let (surface, config) = Self::make_surface(gpu, window)?;
        let dev = &gpu.device;
        let max = dev.limits().max_texture_dimension_2d;
        let img = if img.width() > max || img.height() > max {
            let s = max as f32 / img.width().max(img.height()) as f32;
            image::imageops::resize(&img, (img.width() as f32 * s) as u32, (img.height() as f32 * s) as u32, image::imageops::FilterType::Triangle)
        } else {
            img
        };
        let (w, h) = img.dimensions();
        let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let texture = dev.create_texture(&wgpu::TextureDescriptor {
            label: Some("image"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &img,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * w), rows_per_image: Some(h) },
            size,
        );
        let view = texture.create_view(&Default::default());
        let sampler = dev.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniforms = dev.create_buffer(&wgpu::BufferDescriptor {
            label: Some("img-uniforms"),
            size: std::mem::size_of::<ImageUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("image"),
            source: wgpu::ShaderSource::Wgsl(IMAGE_WGSL.into()),
        });
        let layout = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let bind_group = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        let pipeline = Self::pipeline(gpu, &layout, &module, &module, "fs_main", config.format);
        let mut v = NativeView { surface, config, pipeline, bind_group, kind: Kind::Image { texture_size: (w, h), fit, uniforms }, animated: false };
        v.update_image_uniforms(gpu);
        Ok(v)
    }

    pub(super) fn update_image_uniforms(&mut self, gpu: &Gpu) {
        let Kind::Image { texture_size, fit, uniforms } = &self.kind else { return };
        let (sw, sh) = (self.config.width as f32, self.config.height as f32);
        let (tw, th) = (texture_size.0 as f32, texture_size.1 as f32);
        // Size of the image on screen in screen-uv units.
        let (dw, dh) = match fit {
            FitMode::Stretch => (1.0, 1.0),
            FitMode::Fill => {
                let s = (sw / tw).max(sh / th);
                (tw * s / sw, th * s / sh)
            }
            FitMode::Fit => {
                let s = (sw / tw).min(sh / th);
                (tw * s / sw, th * s / sh)
            }
            FitMode::Center => (tw / sw, th / sh),
        };
        let u = ImageUniforms { scale: [1.0 / dw, 1.0 / dh], offset: [(1.0 - dw) / 2.0, (1.0 - dh) / 2.0] };
        gpu.queue.write_buffer(uniforms, 0, bytemuck::bytes_of(&u));
    }

}
