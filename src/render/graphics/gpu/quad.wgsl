// Starstrata GPU renderer: one instanced, textured quad per draw item.
//
// Flags: bit 0 marks a world quad; bit 1 a tile quad lit per pixel from
// the light texture, with bits 2-3 the quarter turns its rectangle is
// turned from its grid; bits 8 and up are the atlas page (the texture
// array layer) its image is on. The light word is the texel of its layer's
// tile (0, 0) in the light texture: column in the low half, row in the high.
//
// World quads (flags bit 0) are first placed by their grid's pose (turn,
// then move, into the frame of the grid the player is on), then go through
// the camera: screen = view * (p - cam) + centre. Screen quads are already
// in pixels.

struct Globals {
    // view matrix, row-major: m00, m01, m10, m11
    view: vec4<f32>,
    // camera x, camera y, screen centre x, screen centre y
    cam: vec4<f32>,
    // target width, target height, 1.0 when the target is sRGB, unused
    dest: vec4<f32>,
};

@group(0) @binding(0) var<uniform> g: Globals;
// One layer per atlas page.
@group(0) @binding(1) var atlas: texture_2d_array<f32>;
@group(0) @binding(2) var atlas_sampler: sampler;
// Every drawn layer's light, a texel per tile: RGB the light multiplier,
// A 1 where the tile blocks light (see gpu/light_field).
@group(1) @binding(0) var light_tex: texture_2d<f32>;

struct Instance {
    @location(0) rect: vec4<f32>,
    @location(1) uv: vec4<f32>,
    @location(2) mul: vec4<f32>,
    @location(3) tint: vec4<f32>,
    @location(4) flags: u32,
    // cos, sin, move x, move y
    @location(5) pose: vec4<f32>,
    @location(6) light: u32,
};

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) mul: vec4<f32>,
    @location(2) tint: vec4<f32>,
    @location(3) @interpolate(flat) page: u32,
    // The point of the quad's grid under the pixel, in its tile coordinates.
    @location(4) grid: vec2<f32>,
    // 1 when lit per pixel; the light region's tile (0, 0) texel.
    @location(5) @interpolate(flat) lit: u32,
    @location(6) @interpolate(flat) light_origin: vec2<i32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, inst: Instance) -> VertexOut {
    // Triangle strip corners: (0,0) (1,0) (0,1) (1,1).
    let corner = vec2<f32>(f32(vi & 1u), f32((vi >> 1u) & 1u));
    var p = mix(inst.rect.xy, inst.rect.zw, corner);
    // Back to the grid: turned back about the middle of the quad's tile,
    // as QuadLight::grid_point does.
    let centre = floor((inst.rect.xy + inst.rect.zw) * 0.5) + 0.5;
    var d = p - centre;
    let turns = (inst.flags >> 2u) & 3u;
    for (var i = 0u; i < turns; i = i + 1u) {
        d = vec2<f32>(d.y, -d.x);
    }
    let grid = centre + d;
    if ((inst.flags & 1u) == 1u) {
        let r = inst.pose;
        p = vec2<f32>(r.x * p.x - r.y * p.y + r.z, r.y * p.x + r.x * p.y + r.w);
        let d = p - g.cam.xy;
        p = vec2<f32>(g.view.x * d.x + g.view.y * d.y, g.view.z * d.x + g.view.w * d.y) + g.cam.zw;
        // Unturned on screen (the camera's turn and the quad's undo each
        // other, or neither turns): snap corners to whole pixels, as the
        // CPU renderer does, so pixel art stays crisp and neighbouring
        // tiles share edges.
        let m01 = g.view.y * r.x - g.view.x * r.y;
        let m10 = g.view.z * r.x + g.view.w * r.y;
        let m00 = g.view.x * r.x + g.view.y * r.y;
        let zoom = length(g.view.xz);
        let unturned = abs(m01) < 1e-6 * zoom && abs(m10) < 1e-6 * zoom && m00 > 0.0;
        if (unturned) {
            p = floor(p + 0.5);
        }
    }
    var out: VertexOut;
    out.position = vec4<f32>(p.x / g.dest.x * 2.0 - 1.0, 1.0 - p.y / g.dest.y * 2.0, 0.0, 1.0);
    out.uv = mix(inst.uv.xy, inst.uv.zw, corner);
    out.mul = inst.mul;
    out.tint = inst.tint;
    out.page = inst.flags >> 8u;
    out.grid = grid;
    out.lit = (inst.flags >> 1u) & 1u;
    out.light_origin = vec2<i32>(i32(inst.light & 0xffffu), i32(inst.light >> 16u));
    return out;
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

// Smooth-nearest texture coordinates: nearest-texel colour inside each
// texel, with a one-screen-pixel linear blend across texel edges, so pixel
// art stays sharp at any zoom and does not shimmer when turned. Needs a
// linear sampler. `fwidth` must run in uniform control flow, so this is
// called unconditionally, before any branch.
fn smooth_nearest_uv(uv: vec2<f32>) -> vec2<f32> {
    // Every page is the same size.
    let size = vec2<f32>(textureDimensions(atlas));
    let p = uv * size;
    // A solid-colour quad has constant uv (zero derivative).
    let fw = max(fwidth(p), vec2<f32>(1e-4));
    let edge = floor(p + 0.5);
    let f = clamp((p - edge) / fw, vec2<f32>(-0.5), vec2<f32>(0.5));
    return (edge + f) / size;
}

// The light multiplier at grid point `g` of the layer whose tile (0, 0) is
// texel `origin`: the four tiles whose centres surround the point, blended
// by distance, keeping only those that block light as the point's own tile
// does (the diagonal one only when a tile between counts), so light never
// crosses a wall. Must match LightAtlas::sample and blend_weights.
fn smooth_light(g: vec2<f32>, origin: vec2<i32>) -> vec3<f32> {
    let s = g - 0.5;
    let i0f = floor(s);
    let i0 = vec2<i32>(i0f);
    let f = s - i0f;
    var taps = array<vec4<f32>, 4>(
        textureLoad(light_tex, origin + i0, 0),
        textureLoad(light_tex, origin + i0 + vec2<i32>(1, 0), 0),
        textureLoad(light_tex, origin + i0 + vec2<i32>(0, 1), 0),
        textureLoad(light_tex, origin + i0 + vec2<i32>(1, 1), 0),
    );
    var base = array<f32, 4>(
        (1.0 - f.x) * (1.0 - f.y),
        f.x * (1.0 - f.y),
        (1.0 - f.x) * f.y,
        f.x * f.y,
    );
    let d = clamp(vec2<i32>(floor(g)) - i0, vec2<i32>(0), vec2<i32>(1));
    let own = u32(d.x + 2 * d.y);
    let own_blocks = taps[own].a > 0.5;
    var same: array<bool, 4>;
    for (var i = 0u; i < 4u; i = i + 1u) {
        same[i] = (taps[i].a > 0.5) == own_blocks;
    }
    var keep = same;
    keep[own ^ 3u] = same[own ^ 3u] && (same[own ^ 1u] || same[own ^ 2u]);
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var i = 0u; i < 4u; i = i + 1u) {
        if (keep[i]) {
            sum = sum + taps[i].rgb * base[i];
            total = total + base[i];
        }
    }
    return sum / total;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let t = textureSample(atlas, atlas_sampler, smooth_nearest_uv(in.uv), in.page);
    var rgb = t.rgb * in.mul.rgb;
    if (in.lit == 1u) {
        rgb = rgb * smooth_light(in.grid, in.light_origin);
    }
    rgb = mix(rgb, in.tint.rgb, in.tint.a);
    let a = t.a * in.mul.a;
    // Colours are authored as stored bytes. An sRGB target would encode
    // them again on write, so decode first to store the same bytes.
    if (g.dest.z > 0.5) {
        rgb = srgb_to_linear(rgb);
    }
    return vec4<f32>(rgb, a);
}
