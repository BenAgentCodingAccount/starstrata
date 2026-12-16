// Starstrata bloom blur: one direction of a separable Gaussian, from the
// source glow texture to another of the same size. Run across, then down.

struct Blur {
    // texel step along the blur (x, y, in uv), unused, unused
    step: vec4<f32>,
};

@group(0) @binding(0) var<uniform> blur: Blur;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var src_sampler: sampler;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> VertexOut {
    // A triangle that covers the target: (-1,-1) (3,-1) (-1,3).
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    var out: VertexOut;
    out.position = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>((x + 1.0) * 0.5, (1.0 - y) * 0.5);
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    // Nine taps as five linear samples (pairs of texels share one), a
    // Gaussian of about 2.5 texels.
    let d = blur.step.xy;
    var sum = textureSample(src, src_sampler, in.uv) * 0.2270270;
    sum = sum + textureSample(src, src_sampler, in.uv + d * 1.3846154) * 0.3162162;
    sum = sum + textureSample(src, src_sampler, in.uv - d * 1.3846154) * 0.3162162;
    sum = sum + textureSample(src, src_sampler, in.uv + d * 3.2307692) * 0.0702703;
    sum = sum + textureSample(src, src_sampler, in.uv - d * 3.2307692) * 0.0702703;
    return sum;
}
