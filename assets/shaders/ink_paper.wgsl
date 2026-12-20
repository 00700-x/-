#import bevy_sprite::mesh2d_vertex_output::VertexOutput

struct InkPaperParams {
    vignette_strength: f32,
    grain_strength: f32,
    tint_r: f32,
    tint_g: f32,
    tint_b: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
};

@group(2) @binding(0)
var<uniform> params: InkPaperParams;

fn hash21(p: vec2<f32>) -> f32 {
    let h = dot(p, vec2<f32>(127.1, 311.7));
    return fract(sin(h) * 43758.5453123);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let centered = uv - vec2<f32>(0.5, 0.5);
    let dist = length(centered * vec2<f32>(1.18, 1.0));

    // 水墨宣纸暗角 + 细微纤维纸纹
    let vignette = smoothstep(0.32, 0.78, dist) * params.vignette_strength;
    let fiber_h = sin(uv.y * 280.0 + hash21(floor(uv * 160.0)) * 3.14) * 0.5 + 0.5;
    let grain = (hash21(floor(uv * 520.0)) - 0.5) * params.grain_strength
        + (fiber_h - 0.5) * params.grain_strength * 0.45;

    let ink = vec3<f32>(params.tint_r, params.tint_g, params.tint_b);
    let alpha = clamp(vignette + abs(grain) * 0.35, 0.0, 0.52);
    return vec4<f32>(ink, alpha);
}
