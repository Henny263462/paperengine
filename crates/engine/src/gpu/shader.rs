//! Shader renderer: user/builtin WGSL or Shadertoy-style GLSL.

use std::sync::Arc;

use anyhow::anyhow;
use paperengine_core::builtin;
use winit::window::Window;

use super::{Globals, Gpu, Kind, NativeView};

const FULLSCREEN_VS: &str = r#"
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}
"#;

/// Validate shader source with naga first so user errors become messages
/// instead of wgpu panics.
fn validate(source: &ShaderCode) -> anyhow::Result<()> {
    use wgpu::naga;
    let module = match source {
        ShaderCode::Wgsl(src) => naga::front::wgsl::parse_str(src).map_err(|e| anyhow!("WGSL: {}", e.emit_to_string(src)))?,
        ShaderCode::Glsl(src) => {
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

pub enum ShaderCode {
    Wgsl(String),
    Glsl(String),
}

impl ShaderCode {
    /// Builtin preset or user file (`.wgsl` → WGSL with globals prepended,
    /// `.glsl`/`.frag` → Shadertoy wrapper).
    pub fn from_user(source: &str, glsl: bool) -> ShaderCode {
        if glsl {
            ShaderCode::Glsl(builtin::shadertoy_to_glsl(source))
        } else if source.contains("struct Globals") {
            ShaderCode::Wgsl(source.to_string())
        } else {
            ShaderCode::Wgsl(builtin::wgsl_with_globals(source))
        }
    }
}

impl NativeView {
    pub fn new_shader(gpu: &Gpu, window: Arc<Window>, code: ShaderCode) -> anyhow::Result<NativeView> {
        validate(&code)?;
        let (surface, config) = Self::make_surface(gpu, window)?;
        let dev = &gpu.device;
        let vs = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fullscreen-vs"),
            source: wgpu::ShaderSource::Wgsl(FULLSCREEN_VS.into()),
        });
        let fs = match &code {
            ShaderCode::Wgsl(src) => dev.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("wallpaper-fs"),
                source: wgpu::ShaderSource::Wgsl(src.clone().into()),
            }),
            ShaderCode::Glsl(src) => dev.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("wallpaper-fs-glsl"),
                source: wgpu::ShaderSource::Glsl {
                    shader: src.clone().into(),
                    stage: wgpu::naga::ShaderStage::Fragment,
                    defines: &[],
                },
            }),
        };
        let uniforms = dev.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let bind_group = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
        });
        let entry = if matches!(code, ShaderCode::Glsl(_)) { "main" } else { "fs_main" };
        let pipeline = Self::pipeline(gpu, &layout, &vs, &fs, entry, config.format);
        Ok(NativeView { surface, config, pipeline, bind_group, kind: Kind::Shader { uniforms }, animated: true })
    }

}
