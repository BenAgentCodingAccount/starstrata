// Starstrata post pass: the drawn world (the scene texture) to the
// screen, with the frame's effects. One full-screen triangle.
//
// Distortion: round each working reactor, space ripples outward in slow
// rings, in a band that is strongest halfway out and still at both the
// core and the edge, so the machine itself stays sharp while the space
// round it seems to swim. Pixels outside every ripple sample their own
// texel exactly.

const MAX_DISTORTIONS: u32 = 16u;

struct Post {
    // target width, target height, time in seconds, distortion count
    head: vec4<f32>,
    // the bloom's strength (0: no glow this frame), unused, unused, unused
    glow: vec4<f32>,
    // centre x, centre y, radius, strength (pixels; strength 0 to 1)
    distortions: array<vec4<f32>, 16>,
};

@group(0) @binding(0) var<uniform> post: Post;
@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(2) var scene_sampler: sampler;
// The glow masks, half size and blurred (see post/bloom.rs).
@group(0) @binding(3) var bloom: texture_2d<f32>;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> VertexOut {
    // A triangle that covers the screen: (-1,-1) (3,-1) (-1,3).
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    var out: VertexOut;
    out.position = vec4<f32>(x, y, 0.0, 1.0);
    return out;
}

// How far pixel `p` is pushed by every ripple, in pixels.
fn ripple(p: vec2<f32>) -> vec2<f32> {
    let time = post.head.z;
    let count = min(u32(post.head.w), MAX_DISTORTIONS);
    var offset = vec2<f32>(0.0);
    for (var i = 0u; i < count; i = i + 1u) {
        let d = post.distortions[i];
        let v = p - d.xy;
        let r = length(v);
        if (r < d.z && r > 0.5) {
            // 0 at the core and the edge, 1 halfway out, smooth.
            let k = r / d.z;
            let band = 4.0 * k * (1.0 - k);
            let fade = band * band;
            // Rings about a fifth of the radius apart, drifting outward.
            let wave = sin(r / d.z * 31.4 - time * 2.2);
            let amp = d.z * 0.016 * d.w;
            offset = offset + (v / r) * wave * fade * amp;
        }
    }
    return offset;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let size = post.head.xy;
    let p = in.position.xy;
    let uv = (p + ripple(p)) / size;
    var colour = textureSample(scene, scene_sampler, uv);
    // Added unrippled: the light round a lamp stays put. Sampled always
    // (uniform control flow), weighed 0 with no glow.
    let glow = textureSample(bloom, scene_sampler, p / size).rgb;
    colour = vec4<f32>(colour.rgb + glow * post.glow.x, colour.a);
    return colour;
}
