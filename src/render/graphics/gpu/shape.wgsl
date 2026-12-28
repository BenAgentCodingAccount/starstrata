// The UI's shapes (render/ui/shape.rs), joined to quad.wgsl: a plate, a
// dial, a line and so on, worked out at each pixel. shape_pixels.rs works
// out the same on the CPU, but for what moves: keep the two alike.
//
// `p` is the pixel from the shape's own top left corner and `size` its box;
// the quad is larger by the shape's spill.

const TAU: f32 = 6.2831853;

struct ShapeIn {
    p: vec2<f32>,
    size: vec2<f32>,
    a: vec4<f32>,
    word: u32,
    color: vec4<f32>,
    second: vec4<f32>,
};

fn sq(v: f32) -> f32 {
    return v * v;
}

// `top` over `under`, neither premultiplied.
fn over(under: vec4<f32>, top: vec4<f32>) -> vec4<f32> {
    let a = top.a + under.a * (1.0 - top.a);
    if (a <= 0.0) {
        return vec4<f32>(0.0);
    }
    return vec4<f32>((top.rgb * top.a + under.rgb * under.a * (1.0 - top.a)) / a, a);
}

// How much of a pixel is inside, `d` pixels out from the edge.
fn inside(d: f32) -> f32 {
    return clamp(0.5 - d, 0.0, 1.0);
}

// How bright a glow of `reach` pixels is `d` pixels from what glows.
fn glow_at(d: f32, reach: f32) -> f32 {
    if (reach <= 0.0) {
        return 0.0;
    }
    let k = clamp(1.0 - max(d, 0.0) / reach, 0.0, 1.0);
    return k * k * 0.42;
}

// `color` with its coverage or its glow, whichever is more.
fn shine(color: vec4<f32>, d: f32, reach: f32) -> vec4<f32> {
    return vec4<f32>(color.rgb, color.a * max(inside(d), glow_at(d, reach)));
}

// Pixels out from the edge of a box with its corners cut off.
fn plate_edge(p: vec2<f32>, size: vec2<f32>, cuts: vec4<f32>) -> f32 {
    let half = size * 0.5;
    let q = p - half;
    let right = q.x > 0.0;
    let below = q.y > 0.0;
    let top_cut = select(cuts.x, cuts.y, right);
    let low_cut = select(cuts.w, cuts.z, right);
    let cut = select(top_cut, low_cut, below);
    let o = abs(q) - half;
    let square = length(max(o, vec2<f32>(0.0))) + min(max(o.x, o.y), 0.0);
    return max(square, (o.x + o.y + cut) * 0.70710678);
}

// `lit` is how strong its line is now.
fn plate(s: ShapeIn, reach: f32, width: f32, raised: bool, lit: f32) -> vec4<f32> {
    let d = plate_edge(s.p, s.size, s.a);
    var out = vec4<f32>(0.0);
    if (raised) {
        let low = plate_edge(s.p - vec2<f32>(0.0, 2.0), s.size, s.a);
        let k = clamp(1.0 - max(low, 0.0) / 10.0, 0.0, 1.0);
        out = vec4<f32>(0.0, 0.0, 0.0, k * k * 0.5 * (1.0 - inside(d)));
    }
    out = over(out, vec4<f32>(s.second.rgb, s.second.a * inside(d)));
    let from_line = abs(d + width * 0.5) - width * 0.5;
    // The glow falls outside whole, inside at half its strength.
    let near = glow_at(max(from_line, 0.0), reach) * select(1.0, 0.5, d < 0.0);
    let line = s.color.a * max(inside(from_line), near) * lit;
    return over(out, vec4<f32>(s.color.rgb, line));
}

fn arc(s: ShapeIn, reach: f32, width: f32, n: f32) -> vec4<f32> {
    let half = min(s.size.x, s.size.y) * 0.5;
    let q = s.p - s.size * 0.5;
    let r = half - width * 0.5;
    let from_ring = abs(length(q) - r) - width * 0.5;
    // Clockwise from up, from where it starts.
    let turn = fract(atan2(q.x, -q.y) / TAU - s.a.x / 360.0);
    let whole = s.a.y / 360.0;
    let along = turn / max(whole, 1e-4);
    // Past the end, how far to the nearer end, in pixels.
    let past = select(min(turn - whole, 1.0 - turn) * TAU * r, -1e6, turn <= whole || whole >= 1.0);
    var d = max(from_ring, past);
    if (n > 0.0) {
        let piece = fract(along * n);
        let to_gap = min(piece, 1.0 - piece) / n * whole * TAU * r;
        d = max(d, 1.25 - to_gap);
    }
    let on = along <= s.a.z && turn <= whole;
    let lit = shine(s.color, d, select(reach, 0.0, !on));
    let unlit = vec4<f32>(s.second.rgb, s.second.a * inside(d));
    return select(unlit, lit, on);
}

fn line(s: ShapeIn, reach: f32, width: f32) -> vec4<f32> {
    let begin = s.a.xy + 0.5;
    let along = s.a.zw - s.a.xy;
    let k = clamp(dot(s.p - begin, along) / max(dot(along, along), 1e-4), 0.0, 1.0);
    let d = length(s.p - begin - along * k) - width * 0.5;
    return shine(s.color, d, reach);
}

fn meter(s: ShapeIn, reach: f32, n_in: f32) -> vec4<f32> {
    let n = max(n_in, 1.0);
    let lean = s.a.y * (0.5 - s.p.y / max(s.size.y, 1.0));
    let x = s.p.x - lean;
    let each = (s.size.x + 3.0) / n;
    let i = clamp(floor(x / each), 0.0, n - 1.0);
    let half = (each - 3.0) * 0.5;
    let dx = abs(x - i * each - half) - half;
    let d = max(dx, abs(s.p.y - s.size.y * 0.5) - s.size.y * 0.5);
    // In one piece it ends anywhere; in more, whole pieces are lit.
    let on = select((i + 0.5) / n < s.a.x, x < s.a.x * s.size.x, n <= 1.0);
    let lit = shine(s.color, d, reach);
    return select(vec4<f32>(s.second.rgb, s.second.a * inside(d)), lit, on);
}

fn scan(s: ShapeIn, time: f32) -> vec4<f32> {
    let row = fract(s.p.y / 3.0);
    let fine = select(0.0, 0.55, row < 0.34);
    let at = fract(time * 0.11) * (s.size.y + 240.0) - 120.0;
    let band = exp(-sq((s.p.y - at) / 38.0));
    return vec4<f32>(s.color.rgb, s.color.a * (fine + band * 0.9));
}

fn crosses(s: ShapeIn) -> vec4<f32> {
    let step = max(s.a.x, 4.0);
    let q = s.p - s.size * 0.5;
    let o = abs(q - round(q / step) * step);
    let on = (o.x < 0.6 && o.y < 2.6) || (o.y < 0.6 && o.x < 2.6);
    return vec4<f32>(s.color.rgb, s.color.a * select(0.0, 1.0, on));
}

fn sweep(s: ShapeIn, time: f32) -> vec4<f32> {
    let half = min(s.size.x, s.size.y) * 0.5;
    let q = s.p - s.size * 0.5;
    let r = length(q);
    let behind = fract(time / 6.0 - atan2(q.x, -q.y) / TAU);
    let trail = clamp(1.0 - behind / 0.22, 0.0, 1.0);
    let hand = clamp(1.4 - behind * TAU * r, 0.0, 1.0);
    let k = (trail * trail * 0.3 + hand * 0.8) * inside(r - half);
    return vec4<f32>(s.color.rgb, s.color.a * k);
}

// How high a heartbeat stands `t` of the way through it, -1 to 1.
fn beat(t: f32) -> f32 {
    let bump = 0.16 * exp(-sq((t - 0.2) * 22.0));
    let spike = exp(-sq((t - 0.36) * 60.0)) - 0.34 * exp(-sq((t - 0.41) * 60.0));
    let after = 0.24 * exp(-sq((t - 0.62) * 14.0));
    return bump + spike + after;
}

fn pulse(s: ShapeIn, reach: f32, width: f32, time: f32) -> vec4<f32> {
    // 60 pixels a second.
    let each = 3600.0 / max(s.a.x, 1.0);
    let x = s.p.x + floor(time * 60.0);
    let alive = select(0.0, 1.0, s.a.x > 0.0);
    let y_at = s.size.y * 0.62;
    let high = s.size.y * 0.55 * alive;
    let here = y_at - beat(fract(x / each)) * high;
    let next = y_at - beat(fract((x + 1.0) / each)) * high;
    let steep = abs(next - here);
    let d = abs(s.p.y - here) / sqrt(1.0 + steep * steep) - width * 0.5;
    // Older to the left.
    let age = 0.15 + 0.85 * clamp(s.p.x / max(s.size.x, 1.0), 0.0, 1.0);
    let on = shine(s.color, d, reach);
    return vec4<f32>(on.rgb, on.a * age);
}

// `since` is how long ago the console came on.
fn boot(s: ShapeIn, since: f32) -> vec4<f32> {
    let open = smoothstep(0.0, 0.22, since);
    if (open >= 1.0) {
        return vec4<f32>(0.0);
    }
    let begin = abs(s.p.y - s.size.y * 0.5) - open * s.size.y * 0.5;
    let line = exp(-abs(begin) * 0.22) * (1.0 - open);
    let dark = vec4<f32>(s.second.rgb, s.second.a * inside(-begin) * inside(max(-s.p.x, s.p.x - s.size.x)));
    return over(dark, vec4<f32>(s.color.rgb, line * s.color.a));
}

// One stroke of the lock mark laid over what is there, with its glow.
fn stroke(under: vec4<f32>, color: vec3<f32>, d: f32, reach: f32, k: f32) -> vec4<f32> {
    let far = clamp(1.0 - max(d, 0.0) / reach, 0.0, 1.0);
    return over(under, vec4<f32>(color, max(inside(d), far * far * 0.4) * k));
}

fn lock(s: ShapeIn, time: f32) -> vec4<f32> {
    let half = min(s.size.x, s.size.y) * 0.5;
    let q = s.p - s.size * 0.5;
    let r = length(q);
    let line = max(half * 0.085, 1.5);
    let reach = half * 0.2;
    let breath = 0.82 + 0.18 * sin(time * 3.0);
    let hot = mix(s.color.rgb, vec3<f32>(1.0), 0.85);
    // Dark glass behind, soft at its rim.
    let back = clamp((half * 0.72 - r) / (half * 0.18), 0.0, 1.0);
    var out = vec4<f32>(s.second.rgb, s.second.a * back);
    // Two rings going out, half a turn apart, fading as they go.
    for (var i = 0; i < 2; i = i + 1) {
        let t = fract(time * 0.45 + f32(i) * 0.5);
        let ring = abs(r - half * mix(0.62, 0.97, t)) - 0.5;
        out = over(out, vec4<f32>(s.color.rgb, inside(ring) * (1.0 - t) * min(t * 6.0, 1.0) * 0.75));
    }
    // A ring in three pieces, turning.
    let piece = fract((atan2(q.x, -q.y) / TAU - time * 0.09) * 3.0);
    let gap = (abs(piece - 0.5) - 0.29) / 3.0 * TAU * half * 0.62;
    out = stroke(out, s.color.rgb, max(abs(r - half * 0.62) - line * 0.5, gap), reach, breath);
    // Fine marks inside it, turning the other way.
    let tick = fract((atan2(q.x, -q.y) / TAU + time * 0.05) * 12.0);
    let mark = (abs(tick - 0.5) - 0.12) / 12.0 * TAU * half * 0.48;
    let fine = max(abs(r - half * 0.48) - line * 0.3, mark);
    // Too fine to be told apart when it is small.
    let large = clamp((half - 14.0) / 8.0, 0.0, 1.0);
    out = over(out, vec4<f32>(s.color.rgb, inside(fine) * 0.5 * large));
    // The diamond and its core.
    let m = (abs(q.x) + abs(q.y)) * 0.70710678;
    out = stroke(out, s.color.rgb, abs(m - half * 0.27) - line * 0.5, reach, 1.0);
    return stroke(out, hot, m - half * 0.12, reach, breath);
}

// A number of 0 to 1 for each whole place, the same every time.
fn speck(at: vec2<f32>, seed: f32) -> f32 {
    return fract(sin(dot(at, vec2<f32>(12.9898, 78.233)) + seed * 3.17) * 437.585);
}

// Those run together between the places: 0 to 1.
fn cloud(at: vec2<f32>, seed: f32) -> f32 {
    let i = floor(at);
    let f = at - i;
    let k = f * f * (3.0 - 2.0 * f);
    let top = mix(speck(i, seed), speck(i + vec2<f32>(1.0, 0.0), seed), k.x);
    let low = mix(speck(i + vec2<f32>(0.0, 1.0), seed), speck(i + vec2<f32>(1.0, 1.0), seed), k.x);
    return mix(top, low, k.y);
}

// Coarse and fine clouds together.
fn clouds(at: vec2<f32>, seed: f32) -> f32 {
    return cloud(at, seed) * 0.55 + cloud(at * 2.3 + 7.0, seed) * 0.3 + cloud(at * 5.1 + 3.0, seed) * 0.15;
}

fn orbit(s: ShapeIn, width: f32, rocks: bool) -> vec4<f32> {
    let q = s.p - s.a.xy;
    let off = length(q) - s.a.z;
    if (!rocks) {
        return vec4<f32>(s.color.rgb, s.color.a * inside(abs(off) - width * 0.5));
    }
    // One rock or none in each piece of it, four pixels or so across.
    let wide = max(s.a.w, 3.0);
    let turn = atan2(q.y, q.x) / TAU + 0.5;
    let pieces = max(floor(s.a.z * TAU / 5.0), 12.0);
    let at = vec2<f32>(floor(turn * pieces), floor(off / 5.0));
    let mid = vec2<f32>((fract(turn * pieces) - 0.5) * 5.0, (fract(off / 5.0) - 0.5) * 5.0);
    let k = speck(at, 1.0);
    let thin = clamp(1.0 - abs(off) / (wide * 0.5), 0.0, 1.0);
    let rock = select(0.0, inside(length(mid) - 0.5 - k * 1.3), k < 0.62 * thin);
    return vec4<f32>(s.color.rgb, s.color.a * (rock * (0.45 + 0.55 * speck(at, 2.0)) + thin * 0.10));
}

// `wide` degrees wide, a line round it and its fill less the farther out.
fn cone(s: ShapeIn, wide: f32) -> vec4<f32> {
    let half = wide / 720.0 * TAU;
    let far = max(s.a.z, 1.0);
    let q = s.p - s.a.xy;
    let r = length(q);
    let off = fract(atan2(q.x, -q.y) / TAU - s.a.w + 0.5) - 0.5;
    let past = abs(off) * TAU - half;
    let side = select(sign(past), sin(past), abs(past) < 1.5) * r;
    let d = max(side, r - far);
    let fill = vec4<f32>(s.second.rgb, s.second.a * inside(d) * (1.0 - 0.75 * min(r / far, 1.0)));
    return over(fill, vec4<f32>(s.color.rgb, s.color.a * inside(abs(d) - 0.75)));
}

fn orb(s: ShapeIn, seed: f32, look: u32) -> vec4<f32> {
    let far = max(s.a.z, 1.0);
    let q = s.p - s.a.xy;
    let r = length(q);
    let k = q / far;
    if (look == 0u) {
        // The sun: white hot in the middle, its light going out from it.
        let glow = clamp(1.0 - (r - far) / (far * 1.5), 0.0, 1.0);
        let halo = vec4<f32>(s.second.rgb, glow * glow * glow * 0.6);
        let core = mix(vec3<f32>(1.0, 0.98, 0.9), s.color.rgb, smoothstep(0.2, 1.0, r / far));
        return over(halo, vec4<f32>(core, inside(r - far)));
    }
    let gas = look == 2u || look == 3u;
    let z = sqrt(max(1.0 - dot(k, k), 0.0));
    let angle = s.a.w / 360.0 * TAU;
    let light = vec3<f32>(sin(angle) * 0.88, -cos(angle) * 0.88, 0.47);
    let lit = clamp(dot(vec3<f32>(k, z), light) * 1.35 + 0.1, 0.0, 1.0);
    // Where it is on the ground, closer together towards the rim.
    let ground = k / (0.45 + 0.55 * z) * 2.2 + seed;
    var mixed = smoothstep(0.42, 0.58, clouds(ground, seed));
    if (gas) {
        let lean = k.y + k.x * 0.22;
        let warp = (cloud(ground * 1.6, seed) - 0.5) * 0.16;
        mixed = clouds(vec2<f32>(3.0, (lean + warp) * 6.0 + seed), seed);
        mixed = smoothstep(0.3, 0.7, mixed);
    }
    if (look == 4u) {
        mixed = clouds(ground * 1.7, seed) * 0.8;
    }
    let base = mix(s.color.rgb, s.second.rgb, mixed);
    let rim = (1.0 - z) * lit * select(0.5, 0.12, look == 4u);
    let seen = base * (0.07 + 0.93 * lit) + mix(s.second.rgb, vec3<f32>(0.7, 0.85, 1.0), 0.6) * rim * 0.5;
    var out = vec4<f32>(seen, inside(r - far));
    if (look == 3u) {
        // A ring, tilted: before the planet below, behind it above.
        let flat_q = vec2<f32>(k.x * 0.97 - k.y * 0.22, (k.y * 0.97 + k.x * 0.22) * 3.4);
        let at = length(flat_q);
        let band = smoothstep(1.35, 1.42, at) * (1.0 - smoothstep(2.1, 2.2, at));
        let gap = 0.55 + 0.45 * cloud(vec2<f32>(at * 14.0, 1.0), seed);
        let ring = vec4<f32>(mix(s.second.rgb, vec3<f32>(0.9, 0.86, 0.78), 0.4), band * gap * 0.8);
        out = select(over(ring, out), over(out, ring), flat_q.y > 0.0);
    }
    return out;
}

fn shape_at(s: ShapeIn, time: f32, since: f32) -> vec4<f32> {
    let raised = (s.word & 16u) != 0u;
    let reach = f32((s.word >> 8u) & 255u);
    let width = f32((s.word >> 16u) & 255u) * 0.25;
    let n = f32(s.word >> 24u);
    let kind = s.word & 15u;
    let throbs = (s.word & 32u) != 0u;
    let beat = select(1.0, 0.72 + 0.28 * sin(time * 4.2), throbs);
    var out = vec4<f32>(0.0);
    switch (kind) {
        case 0u: { out = plate(s, reach, width, raised, beat); }
        case 1u: { out = arc(s, reach, width, n); }
        case 2u: { out = line(s, reach, width); }
        case 3u: { out = meter(s, reach, n); }
        case 4u: {
            let at = select(s.p.y / max(s.size.y, 1.0), s.p.x / max(s.size.x, 1.0), s.a.x > 0.5);
            let edge = max(max(-s.p.x, s.p.x - s.size.x), max(-s.p.y, s.p.y - s.size.y));
            out = mix(s.color, s.second, clamp(at, 0.0, 1.0));
            out.a = out.a * inside(edge);
        }
        case 5u: { out = scan(s, time); }
        case 6u: { out = crosses(s); }
        case 7u: { out = sweep(s, time); }
        case 8u: { out = pulse(s, reach, width, time); }
        case 10u: { out = lock(s, time); }
        case 11u: { out = orbit(s, width, n > 0.5); }
        case 12u: { out = orb(s, width * 4.0 * 0.37, u32(n)); }
        case 13u: { out = cone(s, width * 4.0); }
        default: { out = boot(s, since); }
    }
    // What has no glow of its own ends at its box.
    if ((kind >= 5u && kind <= 8u) || kind >= 11u) {
        let edge = max(max(-s.p.x, s.p.x - s.size.x), max(-s.p.y, s.p.y - s.size.y));
        out.a = out.a * inside(edge);
    }
    // Of a plate only the line throbs: what is written on it stays clear.
    if (kind != 0u) {
        out.a = out.a * beat;
    }
    return out;
}
