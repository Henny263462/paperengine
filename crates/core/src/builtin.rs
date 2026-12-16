//! Built-in procedural shader wallpapers (WGSL fragment shaders).
//!
//! Every shader gets this uniform block at group 0 binding 0 and a
//! fullscreen-triangle vertex stage from the engine:
//!
//! ```wgsl
//! struct Globals {
//!     resolution: vec2<f32>, // pixels
//!     time: f32,             // seconds (scaled by speed)
//!     audio_level: f32,      // 0..1 overall loudness
//!     mouse: vec2<f32>,      // 0..1, cursor position on this monitor
//!     _pad: vec2<f32>,
//!     audio: array<vec4<f32>, 16>, // 64 spectrum bands 0..1
//! };
//! @group(0) @binding(0) var<uniform> g: Globals;
//! @fragment fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32>
//! ```
//!
//! The engine prepends the struct, so presets only contain `fs_main` and
//! helpers. A free-standing user `.wgsl` file must do the same; a `.glsl` /
//! `.frag` file is treated as Shadertoy code (`mainImage`).

pub struct BuiltinShader {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// Two colours for the UI thumbnail gradient.
    pub colors: [[u8; 3]; 2],
    pub source: &'static str,
}

pub const GLOBALS_WGSL: &str = r#"
struct Globals {
    resolution: vec2<f32>,
    time: f32,
    audio_level: f32,
    mouse: vec2<f32>,
    _pad: vec2<f32>,
    audio: array<vec4<f32>, 16>,
};
@group(0) @binding(0) var<uniform> g: Globals;

fn band(i: i32) -> f32 {
    let j = clamp(i, 0, 63);
    let v = g.audio[j / 4];
    let k = j % 4;
    if (k == 0) { return v.x; }
    if (k == 1) { return v.y; }
    if (k == 2) { return v.z; }
    return v.w;
}
"#;

pub const PRESETS: &[BuiltinShader] = &[
    BuiltinShader {
        name: "liquid-glass",
        title: "Liquid Glass",
        description: "Weiche, fließende Farbverläufe wie flüssiges Glas. Reagiert auf die Maus.",
        colors: [[90, 120, 255], [255, 120, 200]],
        source: r#"
fn hash(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453); }
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p); let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x),
               mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}
fn fbm(p0: vec2<f32>) -> f32 {
    var p = p0; var v = 0.0; var a = 0.5;
    for (var i = 0; i < 5; i++) { v += a * noise(p); p = p * 2.03 + vec2<f32>(1.7, 9.2); a *= 0.5; }
    return v;
}
@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / g.resolution;
    let aspect = g.resolution.x / g.resolution.y;
    var p = vec2<f32>(uv.x * aspect, uv.y) * 2.2;
    let t = g.time * 0.08;
    let m = (g.mouse - 0.5) * 0.6;
    let q = vec2<f32>(fbm(p + vec2<f32>(t, -t) + m), fbm(p + vec2<f32>(5.2, 1.3) - t));
    let r = vec2<f32>(fbm(p + 3.0 * q + vec2<f32>(1.7, 9.2) + t * 1.3), fbm(p + 3.0 * q + vec2<f32>(8.3, 2.8) - t));
    let f = fbm(p + 2.5 * r);
    var col = mix(vec3<f32>(0.10, 0.12, 0.35), vec3<f32>(0.35, 0.45, 1.0), clamp(f * 1.6, 0.0, 1.0));
    col = mix(col, vec3<f32>(1.0, 0.45, 0.75), clamp(length(q) * 0.9 - 0.2, 0.0, 1.0));
    col = mix(col, vec3<f32>(0.95, 0.97, 1.0), clamp(r.x * r.x * 0.9, 0.0, 1.0) * 0.6);
    // specular glass sheen
    let sheen = pow(clamp(1.0 - abs(f - 0.55) * 6.0, 0.0, 1.0), 6.0);
    col += vec3<f32>(sheen * 0.35);
    col *= 1.0 + g.audio_level * 0.35;
    let vig = smoothstep(1.3, 0.3, length(uv - 0.5));
    return vec4<f32>(col * (0.75 + 0.25 * vig), 1.0);
}
"#,
    },
    BuiltinShader {
        name: "aurora",
        title: "Aurora",
        description: "Polarlichter über einem Sternenhimmel.",
        colors: [[20, 200, 140], [60, 40, 160]],
        source: r#"
fn hash(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(12.9898, 78.233))) * 43758.5453); }
@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / g.resolution;
    let y = 1.0 - uv.y;
    var col = mix(vec3<f32>(0.01, 0.02, 0.06), vec3<f32>(0.03, 0.05, 0.15), y);
    // stars
    let grid = floor(pos.xy / 3.0);
    let s = hash(grid);
    if (s > 0.9965) { col += vec3<f32>((sin(g.time * 2.0 + s * 100.0) * 0.5 + 0.5) * 0.9); }
    // curtains
    for (var i = 0; i < 4; i++) {
        let fi = f32(i);
        let x = uv.x * (2.0 + fi * 0.7) + g.time * (0.03 + fi * 0.01);
        let wave = sin(x * 3.0 + sin(x * 1.7 + g.time * 0.2) * 1.5) * 0.08 + 0.45 + fi * 0.07;
        let d = y - wave;
        let curtain = exp(-max(d, 0.0) * (6.0 + fi * 2.0)) * smoothstep(-0.02, 0.0, d) * 0.55;
        let c = mix(vec3<f32>(0.1, 1.0, 0.6), vec3<f32>(0.5, 0.3, 1.0), fi / 3.0);
        col += c * curtain * (0.6 + 0.4 * sin(uv.x * 20.0 + g.time + fi)) * (1.0 + band(4 + i * 6) * 0.8);
    }
    return vec4<f32>(col, 1.0);
}
"#,
    },
    BuiltinShader {
        name: "audio-bars",
        title: "Audio Spektrum",
        description: "Audio-reaktiver Visualizer: zeigt die Systemwiedergabe als leuchtendes Spektrum.",
        colors: [[255, 80, 120], [80, 200, 255]],
        source: r#"
@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / g.resolution;
    let y = 1.0 - uv.y;
    var col = mix(vec3<f32>(0.02, 0.02, 0.05), vec3<f32>(0.08, 0.03, 0.12), uv.y);
    let n = 64.0;
    let fx = uv.x * n;
    let idx = i32(floor(fx));
    let local = fract(fx);
    let h = band(idx) * 0.6 + 0.01;
    let bar = step(0.15, local) * step(local, 0.85);
    let hue = uv.x;
    let c = 0.5 + 0.5 * cos(6.28318 * (hue + vec3<f32>(0.0, 0.33, 0.67)) + g.time * 0.3);
    let center = abs(y - 0.5) * 2.0;
    if (center < h && bar > 0.0) { col = c * (1.2 - center / max(h, 0.001) * 0.5); }
    col += c * 0.25 * exp(-max(center - h, 0.0) * 12.0) * bar;
    return vec4<f32>(col, 1.0);
}
"#,
    },
    BuiltinShader {
        name: "matte-waves",
        title: "Matte Waves",
        description: "Ruhige, matte Wellen in Graustufen. Minimalistisch und sparsam.",
        colors: [[235, 235, 238], [40, 40, 45]],
        source: r#"
@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / g.resolution;
    var v = 0.0;
    for (var i = 0; i < 6; i++) {
        let fi = f32(i);
        let w = sin(uv.x * (3.0 + fi) + g.time * (0.15 + fi * 0.03) + fi * 1.3) * 0.05;
        let line = 0.2 + fi * 0.13 + w;
        v += smoothstep(0.004, 0.0, abs(uv.y - line)) * 0.18 + step(line, uv.y) * 0.04;
    }
    let base = mix(0.08, 0.16, uv.y);
    let c = base + v;
    return vec4<f32>(vec3<f32>(c, c, c * 1.03), 1.0);
}
"#,
    },
    BuiltinShader {
        name: "neon-grid",
        title: "Neon Grid",
        description: "Retro-Synthwave-Horizont mit Raster und Sonne.",
        colors: [[255, 60, 200], [40, 10, 80]],
        source: r#"
@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / g.resolution;
    let aspect = g.resolution.x / g.resolution.y;
    let horizon = 0.55;
    var col = mix(vec3<f32>(0.25, 0.02, 0.35), vec3<f32>(0.02, 0.0, 0.08), uv.y / horizon);
    // sun
    let sp = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.33);
    let sd = length(sp);
    let stripes = step(0.5, fract((uv.y - 0.33) * 30.0 - g.time * 0.5)) + step(uv.y, 0.36);
    if (sd < 0.2 && stripes > 0.0) { col = mix(vec3<f32>(1.0, 0.85, 0.2), vec3<f32>(1.0, 0.2, 0.6), (uv.y - 0.13) / 0.4); }
    col += vec3<f32>(1.0, 0.3, 0.7) * exp(-sd * 6.0) * 0.4 * (1.0 + g.audio_level);
    if (uv.y > horizon) {
        let d = uv.y - horizon;
        let z = 0.4 / d;
        let x = (uv.x - 0.5) * z;
        let gx = abs(fract(x * 2.0) - 0.5);
        let gz = abs(fract(z + g.time * 1.2) - 0.5);
        let line = smoothstep(0.03 * z, 0.0, min(gx, gz * 0.5) ) ;
        col = vec3<f32>(0.03, 0.0, 0.06) + vec3<f32>(1.0, 0.2, 0.9) * line * clamp(d * 3.0, 0.0, 1.0);
    }
    return vec4<f32>(col, 1.0);
}
"#,
    },
];

pub fn find(name: &str) -> Option<&'static BuiltinShader> {
    PRESETS.iter().find(|p| p.name == name)
}

/// Build the WGSL module source for a preset or a user `.wgsl` file.
pub fn wgsl_with_globals(body: &str) -> String {
    format!("{GLOBALS_WGSL}\n{body}")
}

/// Wrap Shadertoy GLSL (`mainImage`) into a GLSL 450 fragment shader that
/// uses the same uniform block as the WGSL presets.
pub fn shadertoy_to_glsl(user: &str) -> String {
    format!(
        r#"#version 450
layout(location = 0) out vec4 pe_FragColor;
layout(set = 0, binding = 0, std140) uniform Globals {{
    vec2 pe_resolution;
    float iTime;
    float pe_audio_level;
    vec2 pe_mouse;
    vec2 pe_pad;
    vec4 pe_audio[16];
}};
#define iResolution vec3(pe_resolution, 1.0)
#define iMouse vec4(pe_mouse * pe_resolution, 0.0, 0.0)
#define iTimeDelta (1.0 / 60.0)
#define iFrame int(iTime * 60.0)
float peBand(int i) {{ int j = clamp(i, 0, 63); return pe_audio[j / 4][j % 4]; }}
{user}
void main() {{
    vec4 c = vec4(0.0);
    vec2 fc = vec2(gl_FragCoord.x, pe_resolution.y - gl_FragCoord.y);
    mainImage(c, fc);
    pe_FragColor = vec4(c.rgb, 1.0);
}}
"#
    )
}
