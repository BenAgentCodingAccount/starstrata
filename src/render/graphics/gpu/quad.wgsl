// Starstrata GPU renderer: one instanced, textured quad per draw item.
//
// Flags: bit 0 marks a world quad; bit 1 a tile quad lit per pixel from
// the light texture, with bits 2-3 the quarter turns its rectangle is
// turned from its grid; bit 4 a glow mask; bit 5 a working screen's glow,
// which comes to life (screen_life); bit 6 open space, with far stars
// over it (star_field); bit 7 one of the UI's shapes (shape.wgsl, joined to
// this file), whose uv is the pixel of its box; bits 8 and up are the atlas
// page (the texture array layer) its image is on. The light word is the texel of its layer's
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
    // target width, target height (in the camera's pixels), 1.0 when the target is sRGB, seconds
    // (for animated effects)
    dest: vec4<f32>,
    // 1.0 when the world's effects are drawn (wall shading; the others
    // switch off through their textures), when the console on show came on
    // (seconds), the target's pixels to one of the camera's (of the UI's,
    // too), how far the stars have gone by under way, in tiles
    fx: vec4<f32>,
};

@group(0) @binding(0) var<uniform> g: Globals;
// One layer per atlas page.
@group(0) @binding(1) var atlas: texture_2d_array<f32>;
@group(0) @binding(2) var atlas_sampler: sampler;
// Every drawn layer's light, a texel per tile: RGB the light multiplier;
// A's top bit set where the tile blocks light, its low seven bits how hard
// the tile's light flickers (see gpu/light_field).
@group(1) @binding(0) var light_tex: texture_2d<f32>;
// The air, laid out as the light: RG its flow (0.5 still), B how thin it
// is, A how hot (above 0.5) or cold (below) (see gpu/light_field).
@group(1) @binding(1) var air_tex: texture_2d<f32>;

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
    // 1 for a glow mask (flags bit 4).
    @location(7) @interpolate(flat) glow: u32,
    // 1 for a working screen's glow (flags bit 5).
    @location(8) @interpolate(flat) screen: u32,
    // 1 for open space (flags bit 6).
    @location(9) @interpolate(flat) stars: u32,
    // 1 for a shape (flags bit 7): its box's size, numbers and word.
    @location(10) @interpolate(flat) shape: u32,
    @location(11) @interpolate(flat) box_size: vec2<f32>,
    @location(12) @interpolate(flat) numbers: vec4<f32>,
    @location(13) @interpolate(flat) word: u32,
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
            p = floor(p * g.fx.z + 0.5) / g.fx.z;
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
    out.glow = (inst.flags >> 4u) & 1u;
    out.screen = (inst.flags >> 5u) & 1u;
    out.stars = (inst.flags >> 6u) & 1u;
    out.shape = (inst.flags >> 7u) & 1u;
    // As far past the box at one corner as at the other.
    out.box_size = inst.uv.xy + inst.uv.zw;
    out.numbers = inst.pose;
    out.word = inst.light;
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
//
// With more than a texel to a screen pixel there is nothing to keep sharp:
// the coordinates are left as they are, and the smaller copies of the page
// (its mip levels) average the texels.
fn smooth_nearest_uv(uv: vec2<f32>) -> vec2<f32> {
    // Every page is the same size.
    let size = vec2<f32>(textureDimensions(atlas));
    let p = uv * size;
    // A solid-colour quad has constant uv (zero derivative).
    let fw = clamp(fwidth(p), vec2<f32>(1e-4), vec2<f32>(1.0));
    let edge = floor(p + 0.5);
    let f = clamp((p - edge) / fw, vec2<f32>(-0.5), vec2<f32>(0.5));
    return (edge + f) / size;
}

// The image under `uv` of page `page`. Which smaller copy it comes from
// goes by the plain coordinates: the smooth-nearest ones move in jerks.
fn atlas_at(uv: vec2<f32>, page: u32) -> vec4<f32> {
    return textureSampleGrad(atlas, atlas_sampler, smooth_nearest_uv(uv), page, dpdx(uv), dpdy(uv));
}

// The light multiplier at grid point `g` of the layer whose tile (0, 0) is
// texel `origin`: the four tiles whose centres surround the point, blended
// by distance, keeping only those that block light as the point's own tile
// does (the diagonal one only when a tile between counts), so light never
// crosses a wall. Must match LightAtlas::sample and blend_weights. W is
// how hard that light flickers, blended the same way.
fn smooth_light(g: vec2<f32>, origin: vec2<i32>) -> vec4<f32> {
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
    let own_blocks = blocks(taps[own].a);
    var same: array<bool, 4>;
    for (var i = 0u; i < 4u; i = i + 1u) {
        same[i] = blocks(taps[i].a) == own_blocks;
    }
    var keep = same;
    keep[own ^ 3u] = same[own ^ 3u] && (same[own ^ 1u] || same[own ^ 2u]);
    var sum = vec4<f32>(0.0);
    var total = 0.0;
    for (var i = 0u; i < 4u; i = i + 1u) {
        if (keep[i]) {
            sum = sum + vec4<f32>(taps[i].rgb, shakes(taps[i].a)) * base[i];
            total = total + base[i];
        }
    }
    return sum / total;
}

// The light texel's alpha byte.
fn alpha_byte(a: f32) -> u32 {
    return u32(a * 255.0 + 0.5);
}

// Whether a light texel's alpha says its tile blocks light.
fn blocks(a: f32) -> bool {
    return (alpha_byte(a) & 128u) != 0u;
}

// How hard a light texel's light flickers, 0 to 1.
fn shakes(a: f32) -> f32 {
    return f32(alpha_byte(a) & 127u) / 127.0;
}

// The light's flicker at `time`, 0 (steady) to 1 (out): mostly a faint
// unsteadiness, now and then a quick stutter of dips. The same everywhere,
// so a network's lights falter together.
fn flicker_dip(time: f32) -> f32 {
    let beat = floor(time * 14.0);
    // A stutter runs a few beats, every second or two.
    let burst = step(0.86, hash2(vec2<f32>(floor(time * 0.9), 7.0)));
    let dip = step(0.45, hash2(vec2<f32>(beat, 3.0))) * burst;
    let hum = 0.5 + 0.5 * sin(time * 9.0 + sin(time * 2.3) * 3.0);
    return dip * 0.4 + hum * 0.05;
}

// A working screen's brightness at grid point `g`, at most 1: it breathes
// slowly, and now and then a dim scanline runs down it (a dark line reads
// on a screen already at full brightness). Each screen (its tile) keeps its
// own pace.
fn screen_life(g: vec2<f32>, time: f32) -> f32 {
    let tile = floor(g);
    let phase = hash2(tile + vec2<f32>(17.0, 31.0));
    let breathe = 0.88 + 0.12 * sin(time * (1.1 + phase * 0.6) + phase * 6.28);
    // The line crosses the tile in about a second, then rests for two.
    let run = fract(time * 0.33 + phase);
    let line = 1.0 - smoothstep(0.0, 0.05, abs(fract(g.y) - run * 3.0));
    return breathe * (1.0 - line * 0.45);
}

// One layer of far stars at screen pixel `d` from the centre, turned to the
// world: a star in some cells of `cell` pixels, drifting `depth` times as
// fast as the world when the camera moves.
fn star_layer(d: vec2<f32>, depth: f32, cell: f32, seed: f32, density: f32) -> vec3<f32> {
    let zoom = length(g.view.xz);
    let at_sky = g.cam.xy - vec2<f32>(0.0, g.fx.w);
    let l = (d + at_sky * depth * zoom) / cell;
    let c = floor(l) + vec2<f32>(seed, seed * 1.7);
    if (hash2(c) > density) {
        return vec3<f32>(0.0);
    }
    let at = vec2<f32>(hash2(c + 11.0), hash2(c + 23.0)) * 0.8 + 0.1;
    let px = length(fract(l) - at) * cell;
    let bright = 0.45 + 0.55 * hash2(c + 37.0);
    let size = 0.6 + 0.6 * hash2(c + 41.0);
    let k = 1.0 - smoothstep(size * 0.4, size + 0.4, px);
    // Mostly white, some faintly blue, some faintly warm.
    let hue = hash2(c + 53.0);
    var tint = vec3<f32>(1.0);
    if (hue < 0.25) {
        tint = vec3<f32>(0.75, 0.85, 1.0);
    } else if (hue > 0.85) {
        tint = vec3<f32>(1.0, 0.9, 0.75);
    }
    return tint * k * bright;
}

// The far stars over open space at screen pixel `p`: two layers, the
// further fainter and slower. Nothing with effects off.
fn star_field(p: vec2<f32>) -> vec3<f32> {
    if (!effects_on()) {
        return vec3<f32>(0.0);
    }
    let zoom = max(length(g.view.xz), 1e-6);
    let s = p - g.cam.zw;
    // Turned back to the world, so the stars turn with it.
    let d = vec2<f32>(g.view.x * s.x + g.view.z * s.y, g.view.y * s.x + g.view.w * s.y) / zoom;
    let far = star_layer(d, 0.05, 38.0, 0.0, 0.3) * 0.45;
    let near = star_layer(d, 0.14, 64.0, 91.0, 0.32) * 0.7;
    return far + near;
}

// What a glow mask shines at: faltering with its light, and alive when it
// is a working screen.
fn glow_shine(in: VertexOut) -> f32 {
    var k = 1.0;
    if (in.lit == 1u) {
        k = glow_flicker(in.grid, in.light_origin);
    }
    if (in.screen == 1u) {
        k = k * screen_life(in.grid, g_time());
    }
    return k;
}

// The soft shadow at the foot of anything that blocks light, for a point
// `g` on a tile that does not: 1 away from it, a thin dark line right at a
// blocking side or corner and a faint shade out to under half a tile. The
// nearest one alone counts, so a corner is no darker than a wall. 1
// everywhere with effects off.
fn wall_shade(g: vec2<f32>, origin: vec2<i32>) -> f32 {
    if (!effects_on()) {
        return 1.0;
    }
    let tile = vec2<i32>(floor(g));
    let f = g - floor(g);
    let at = origin + tile;
    if (blocks(textureLoad(light_tex, at, 0).a)) {
        return 1.0;
    }
    // How near the nearest is: sides first, then corners.
    var near = 1.0;
    let sides = array<vec3<f32>, 4>(
        vec3<f32>(-1.0, 0.0, f.x),
        vec3<f32>(1.0, 0.0, 1.0 - f.x),
        vec3<f32>(0.0, -1.0, f.y),
        vec3<f32>(0.0, 1.0, 1.0 - f.y),
    );
    for (var i = 0u; i < 4u; i = i + 1u) {
        let s = sides[i];
        if (blocks(textureLoad(light_tex, at + vec2<i32>(s.xy), 0).a)) {
            near = min(near, s.z);
        }
    }
    let corners = array<vec2<f32>, 4>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(1.0, 1.0),
    );
    for (var i = 0u; i < 4u; i = i + 1u) {
        let c = corners[i];
        if (blocks(textureLoad(light_tex, at + vec2<i32>(c), 0).a)) {
            let to = (c * 0.5 + 0.5) - f;
            near = min(near, length(to));
        }
    }
    let shade = 1.0 - smoothstep(0.0, 0.44, near);
    let line = 1.0 - smoothstep(0.0, 0.09, near);
    return 1.0 - shade * shade * 0.24 - line * 0.1;
}

// Light at `g` as smooth_light gives it, dimmed while it flickers.
fn lit_by(g: vec2<f32>, origin: vec2<i32>) -> vec3<f32> {
    let l = smooth_light(g, origin);
    return l.rgb * (1.0 - l.w * flicker_dip(g_time()));
}

// A glow mask's dimming while the light of the tile under the pixel
// flickers, 1 when steady.
fn glow_flicker(g: vec2<f32>, origin: vec2<i32>) -> f32 {
    let t = textureLoad(light_tex, origin + vec2<i32>(floor(g)), 0);
    return 1.0 - shakes(t.a) * flicker_dip(g_time());
}

// The air at grid point `g`: flow (tiles a second, about), thinness and
// heat (-1 cold to 1 hot), blended between tile centres.
fn air_at(g: vec2<f32>, origin: vec2<i32>) -> vec4<f32> {
    let s = g - 0.5;
    let i0f = floor(s);
    let i0 = vec2<i32>(i0f);
    let f = s - i0f;
    let a = textureLoad(air_tex, origin + i0, 0);
    let b = textureLoad(air_tex, origin + i0 + vec2<i32>(1, 0), 0);
    let c = textureLoad(air_tex, origin + i0 + vec2<i32>(0, 1), 0);
    let d = textureLoad(air_tex, origin + i0 + vec2<i32>(1, 1), 0);
    let m = mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
    let half = 128.0 / 255.0;
    return vec4<f32>((m.xy - half) * 2.0, m.z, (m.w - half) * 2.0);
}

fn hash2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.547);
}

// Smooth value noise, 0 to 1.
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash2(i);
    let b = hash2(i + vec2<f32>(1.0, 0.0));
    let c = hash2(i + vec2<f32>(0.0, 1.0));
    let d = hash2(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// Faint streaks carried along the flow `v` at grid point `g`: round
// noise drifted with the flow and smeared back along it (a few taps), so
// it reads as streaks. Two staggered phases cross-fade, so the pattern
// moves without stretching out. The noise is never turned to the flow,
// which would scramble it where the flow bends.
fn wisps(g: vec2<f32>, v: vec2<f32>, time: f32) -> f32 {
    let speed = length(v);
    if (speed < 0.02) {
        return 0.0;
    }
    let t = time * 0.35;
    var sum = 0.0;
    for (var k = 0; k < 2; k = k + 1) {
        let phase = fract(t + f32(k) * 0.5);
        let p = (g - v * phase * 3.0) * 1.3 + f32(k) * 17.0;
        var n = 0.0;
        for (var s = 0; s < 4; s = s + 1) {
            n = n + noise(p - v * f32(s) * 0.45);
        }
        let streak = smoothstep(0.58, 0.8, n * 0.25);
        sum = sum + streak * (1.0 - abs(phase * 2.0 - 1.0));
    }
    return sum * min(speed, 1.0);
}

// Hot air at grid point `g`, `hot` 0 to 1: faint wavy bands of light
// rising through it, as air shimmers over heat.
fn shimmer(g: vec2<f32>, hot: f32, time: f32) -> f32 {
    let sway = sin(g.x * 2.7 + time * 1.3) * 0.6;
    return sin(g.y * 5.0 + sway + time * 3.2) * hot;
}

// Cold air at grid point `g`, `cold` 0 to 1: frost speckles, sparse at
// first and thicker as it gets colder. Still.
fn frost(g: vec2<f32>, cold: f32) -> f32 {
    let n = noise(g * 7.0) * 0.6 + noise(g * 19.0) * 0.4;
    return smoothstep(0.78 - cold * 0.22, 0.86 - cold * 0.2, n) * cold;
}

// The air over a lit pixel: thin air washes the colour out to a cold grey
// haze; moving air shows as faint pale streaks drifting with it; hot air
// warms and shimmers, cold air turns icy and frosts over.
fn air_look(rgb: vec3<f32>, g: vec2<f32>, origin: vec2<i32>) -> vec3<f32> {
    let air = air_at(g, origin);
    let grey = vec3<f32>(dot(rgb, vec3<f32>(0.299, 0.587, 0.114)));
    let haze = vec3<f32>(0.55, 0.6, 0.68) * (0.4 + 0.6 * grey);
    var out = mix(rgb, mix(grey, haze, 0.35), air.z * 0.55);
    out = out + vec3<f32>(0.75, 0.82, 0.9) * wisps(g, air.xy, g_time()) * 0.18;
    let hot = max(air.w, 0.0);
    let cold = max(-air.w, 0.0);
    out = mix(out, out * vec3<f32>(1.12, 0.92, 0.75), hot * 0.45);
    out = out * (1.0 + shimmer(g, hot, g_time()) * 0.07);
    let ice = vec3<f32>(0.78, 0.88, 1.0) * (0.35 + 0.65 * dot(out, vec3<f32>(0.299, 0.587, 0.114)));
    out = mix(out, ice, cold * 0.4);
    out = out + vec3<f32>(0.85, 0.93, 1.0) * frost(g, cold) * 0.26;
    return out;
}

fn g_time() -> f32 {
    return g.dest.w;
}

// Whether the world's effects are drawn (Globals::fx).
fn effects_on() -> bool {
    return g.fx.x > 0.5;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let t = atlas_at(in.uv, in.page);
    var rgb = t.rgb * in.mul.rgb;
    if (in.glow == 1u) {
        // A glow mask shines at full brightness (glow_shine).
        rgb = rgb * glow_shine(in);
    } else if (in.lit == 1u) {
        rgb = rgb * lit_by(in.grid, in.light_origin) * wall_shade(in.grid, in.light_origin);
        rgb = air_look(rgb, in.grid, in.light_origin);
    }
    if (in.stars == 1u) {
        rgb = rgb + star_field(in.position.xy / g.fx.z);
    }
    rgb = mix(rgb, in.tint.rgb, in.tint.a);
    var a = t.a * in.mul.a;
    if (in.shape == 1u) {
        let s = ShapeIn(in.uv, in.box_size, in.numbers, in.word, in.mul, in.tint);
        let drawn = shape_at(s, g_time(), g_time() - g.fx.y);
        rgb = drawn.rgb;
        a = drawn.a;
    }
    // Colours are authored as stored bytes. An sRGB target would encode
    // them again on write, so decode first to store the same bytes.
    if (g.dest.z > 0.5) {
        rgb = srgb_to_linear(rgb);
    }
    return vec4<f32>(rgb, a);
}

// Into the glow texture (see post/bloom.rs): a glow mask in its own
// colour, anything else black, so what stands in front of a light hides
// its glow. Drawn at the quads' own alpha.
@fragment
fn fs_glow(in: VertexOut) -> @location(0) vec4<f32> {
    let t = atlas_at(in.uv, in.page);
    let a = t.a * in.mul.a;
    var rgb = vec3<f32>(0.0);
    if (in.glow == 1u) {
        rgb = t.rgb * glow_shine(in);
        if (g.dest.z > 0.5) {
            rgb = srgb_to_linear(rgb);
        }
    }
    return vec4<f32>(rgb, a);
}
