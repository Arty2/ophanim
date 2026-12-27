// Things in the room, lit: how near they are and which way they face first, then the tones of
// Cell or the soft light of Clay from that, then smooth edges. Lengths are millimetres of the
// drawing: right, down, near.

struct View {
    // From the drawing to pixels, and back.
    there: mat3x3f,
    back: mat3x3f,
    size: vec2f,
    is_clay: f32,
    // Which pose it is, so that clay is touched anew at each.
    pose: f32,
    // Whether the window's colors are written as light and not as they're seen.
    is_linear: f32,
}

@group(0) @binding(0) var<uniform> view: View;

// ---- Nearness

struct Corner {
    @location(0) at: vec3f,
    @location(1) faces: vec3f,
    @location(2) ink: vec4f,
    // Its place among all things, far to near.
    @location(3) order: f32,
}

struct Spot {
    @builtin(position) place: vec4f,
    @location(0) faces: vec3f,
    @location(1) ink: vec4f,
    @location(2) near: f32,
}

@vertex
fn body(c: Corner) -> Spot {
    let p = view.there * vec3f(c.at.xy, 1.0);
    var s: Spot;
    let q = p.xy / view.size * 2.0;
    s.place = vec4f(q.x - p.z, p.z - q.y, c.order * p.z, p.z);
    s.faces = c.faces;
    s.ink = c.ink;
    s.near = c.at.z;
    return s;
}

struct Seen {
    @location(0) ink: vec4f,
    @location(1) faces: vec2f,
    @location(2) near: f32,
}

@fragment
fn surface(s: Spot) -> Seen {
    // Between corners that face away from each other there may be nothing left.
    var n = select(vec3f(0.0, 0.0, 1.0), normalize(s.faces), dot(s.faces, s.faces) > 1e-4);
    // A sheet is seen from behind too.
    n = select(n, -n, n.z < 0.0);
    return Seen(s.ink, n.xy, s.near);
}

// ---- Light

@group(1) @binding(0) var inks: texture_2d<f32>;
@group(1) @binding(1) var faces: texture_2d<f32>;
@group(1) @binding(2) var nears: texture_2d<f32>;

// From the top left and the viewer's side.
const LIGHT = vec3f(-0.485, -0.606, 0.63);

@vertex
fn whole(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

fn drawing_at(px: vec2f) -> vec2f {
    let p = view.back * vec3f(px, 1.0);
    return p.xy / p.z;
}

fn pixel_of(at: vec2f) -> vec2f {
    let p = view.there * vec3f(at, 1.0);
    return p.xy / p.z;
}

// How near what's seen at a place of the drawing is, and whether there's something.
fn near_at(at: vec2f) -> vec2f {
    let px = pixel_of(at);
    if any(px < vec2f(0.0)) || any(px >= view.size) {
        return vec2f(0.0);
    }
    let i = vec2i(px);
    if textureLoad(inks, i, 0).a == 0.0 {
        return vec2f(0.0);
    }
    return vec2f(textureLoad(nears, i, 0).r, 1.0);
}

fn facing(i: vec2i) -> vec3f {
    let n = textureLoad(faces, i, 0).rg;
    return vec3f(n, sqrt(max(1.0 - dot(n, n), 0.0)));
}

fn chance(p: vec2f) -> f32 {
    return fract(sin(dot(p, vec2f(12.9898, 78.233))) * 43758.5453);
}

// Waves without a pattern, from -1 to 1.
fn lumps(p: vec2f) -> f32 {
    let i = floor(p);
    let f = smoothstep(vec2f(0.0), vec2f(1.0), fract(p));
    let a = mix(chance(i), chance(i + vec2f(1.0, 0.0)), f.x);
    let b = mix(chance(i + vec2f(0.0, 1.0)), chance(i + vec2f(1.0, 1.0)), f.x);
    return mix(a, b, f.y) * 2.0 - 1.0;
}

// How much of the light something nearer to it takes, along `reach` millimetres. What's in
// front is known only as thin as it's seen: it takes light that comes out through its front.
fn shadow(from_at: vec3f, reach: f32, steps: i32, jitter: f32) -> f32 {
    for (var k = 0; k < steps; k++) {
        let part = (f32(k) + jitter) / f32(steps);
        let far = reach * part * mix(0.2, 1.0, part) + 4.0;
        let p = from_at + LIGHT * far;
        let s = near_at(p.xy);
        if s.y == 0.0 || s.x - p.z < 9.0 {
            continue;
        }
        // Where the light would come out, if its front were flat, and there again: that's
        // what gives the shadow the outline of the thing.
        var out = p;
        var is_out = true;
        var front = s.x;
        for (var i = 0; i < 2; i++) {
            out = from_at + LIGHT * ((front - from_at.z) / LIGHT.z);
            let next = near_at(out.xy);
            is_out = is_out && next.y > 0.0;
            front = next.x;
        }
        if is_out && abs(front - out.z) < 260.0 {
            return 1.0 - 0.5 * part;
        }
    }
    return 0.0;
}

fn anime(ink: vec4f, n: vec3f, at: vec3f) -> vec3f {
    let d = dot(n, LIGHT);
    var tone = select(select(0.4, 0.66, d > 0.06), 0.96, d > 0.4);
    if d > 0.06 && shadow(at + n * 9.0, 1500.0, 64, 0.5) > 0.0 {
        tone = min(tone, 0.5);
    }
    // Shade is a little colder than light.
    let cold = mix(vec3f(0.86, 0.95, 1.12), vec3f(1.0), smoothstep(0.4, 0.96, tone));
    return min(ink.rgb * tone * cold, vec3f(1.0));
}

fn clay(ink: vec4f, faces: vec3f, at: vec3f, px: vec2f) -> vec3f {
    // Pressed by fingers, a little elsewhere at each pose.
    let touch = at.xy + vec2f(view.pose * 17.0, view.pose * 29.0) + at.z * 0.37;
    let e = 5.0;
    let l0 = lumps(touch / 38.0) + 0.45 * lumps(touch / 13.0);
    let lx = lumps((touch + vec2f(e, 0.0)) / 38.0) + 0.45 * lumps((touch + vec2f(e, 0.0)) / 13.0);
    let ly = lumps((touch + vec2f(0.0, e)) / 38.0) + 0.45 * lumps((touch + vec2f(0.0, e)) / 13.0);
    let n = normalize(faces - vec3f(lx - l0, ly - l0, 0.0) * 0.24);

    // Each of 16 pixels looks elsewhere; they're smoothed together afterwards.
    let cell = vec2f(vec2i(px) % 4);
    let turn = (cell.x * 4.0 + cell.y) / 16.0;
    let around = 230.0;
    var hidden = 0.0;
    let taps = 14;
    for (var k = 0; k < taps; k++) {
        let r = around * sqrt((f32(k) + 0.6 + fract(turn * 7.0) * 0.6) / f32(taps));
        let a = f32(k) * 2.39996 + turn * 6.28318;
        let p = at.xy + vec2f(cos(a), sin(a)) * r;
        let s = near_at(p);
        if s.y > 0.0 {
            let v = vec3f(p - at.xy, s.x - at.z);
            let far = length(v);
            // What's far before it is something else, and keeps less light away.
            let much = max(1.0 - far / (around * 1.6), 0.0);
            hidden += max(dot(v / far, faces) - 0.08, 0.0) * much;
        }
    }
    let open = clamp(1.0 - hidden / f32(taps) * 4.4, 0.1, 1.0);

    let d = dot(n, LIGHT);
    let taken = shadow(at + faces * 9.0, 1300.0, 32, turn);
    let direct = smoothstep(-0.2, 1.12, d) * (1.0 - 0.8 * smoothstep(0.0, 0.7, taken));
    let sky = 0.2 - 0.12 * n.y;
    // White ink is light, warm clay; other inks are clay of that color.
    let own = pow(ink.rgb, vec3f(2.2));
    let gray = min(min(own.r, own.g), own.b);
    let warm = own * mix(vec3f(0.9, 0.86, 0.83), vec3f(0.86, 0.72, 0.59), gray)
        + 0.015;
    let light = warm * (direct * vec3f(1.02, 0.98, 0.92) + sky * open * vec3f(0.92, 0.97, 1.08));
    return pow(light * mix(0.6, 1.0, open), vec3f(1.0 / 2.2));
}

@fragment
fn light(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let i = vec2i(place.xy);
    let ink = textureLoad(inks, i, 0);
    if ink.a == 0.0 {
        return vec4f(0.0);
    }
    let n = facing(i);
    let at = vec3f(drawing_at(place.xy), textureLoad(nears, i, 0).r);
    var color: vec3f;
    if view.is_clay > 0.5 {
        color = clay(ink, n, at, place.xy);
    } else {
        color = anime(ink, n, at);
    }
    return vec4f(clamp(color, vec3f(0.0), vec3f(1.0)) * ink.a, ink.a);
}

// Glass is only a little lighter than what's behind it.
@fragment
fn glass(s: Spot) -> @location(0) vec4f {
    let n = normalize(select(s.faces, -s.faces, s.faces.z < 0.0));
    let shines = 0.1 + 0.16 * pow(max(dot(n, normalize(LIGHT + vec3f(0.0, 0.0, 1.0))), 0.0), 8.0);
    return vec4f(vec3f(0.85, 0.95, 1.0) * shines, shines) * s.ink.a;
}

// ---- Smoothed, but not across edges: Clay's 16 looks into one, and Cell's shadows get
// clean outlines, as if cut out of paper

@group(2) @binding(0) var lit: texture_2d<f32>;
@group(2) @binding(1) var smoothly: sampler;

fn is_beside(k: vec2i, ink: vec4f, near: f32, n: vec3f) -> bool {
    return all(abs(textureLoad(inks, k, 0) - ink) < vec4f(0.02))
        && abs(textureLoad(nears, k, 0).r - near) < 30.0
        && dot(facing(k), n) > 0.8;
}

// The tone that most around it have.
fn cut_out(i: vec2i, own: vec4f, ink: vec4f, near: f32, n: vec3f) -> vec4f {
    let most = vec2i(view.size) - 1;
    var mean = vec3f(0.0);
    var many = 0.0;
    for (var y = -3; y <= 3; y++) {
        for (var x = -3; x <= 3; x++) {
            let k = clamp(i + vec2i(x, y), vec2i(0), most);
            if is_beside(k, ink, near, n) {
                mean += textureLoad(lit, k, 0).rgb;
                many += 1.0;
            }
        }
    }
    mean /= max(many, 1.0);
    var best = own;
    for (var y = -3; y <= 3; y++) {
        for (var x = -3; x <= 3; x++) {
            let k = clamp(i + vec2i(x, y), vec2i(0), most);
            let its = textureLoad(lit, k, 0);
            if distance(its.rgb, mean) < distance(best.rgb, mean) - 0.01
                && is_beside(k, ink, near, n) {
                best = its;
            }
        }
    }
    return best;
}

@fragment
fn blur(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let i = vec2i(place.xy);
    let own = textureLoad(lit, i, 0);
    if own.a == 0.0 {
        // Where two sides meet a pixel may be left out.
        for (var k = 0; k < 2; k++) {
            let step = vec2i(1 - k, k);
            let a = textureLoad(lit, max(i - step, vec2i(0)), 0);
            let b = textureLoad(lit, min(i + step, vec2i(view.size) - 1), 0);
            if a.a > 0.0 && b.a > 0.0 {
                return (a + b) * 0.5;
            }
        }
        return own;
    }
    let near = textureLoad(nears, i, 0).r;
    let n = facing(i);
    let ink = textureLoad(inks, i, 0);
    if view.is_clay < 0.5 {
        return cut_out(i, own, ink, near, n);
    }
    let most = vec2i(view.size) - 1;
    var sum = vec4f(0.0);
    var many = 0.0;
    for (var y = -2; y < 2; y++) {
        for (var x = -2; x < 2; x++) {
            let k = clamp(i + vec2i(x, y), vec2i(0), most);
            if is_beside(k, ink, near, n) {
                sum += textureLoad(lit, k, 0);
                many += 1.0;
            }
        }
    }
    return select(own, sum / many, many > 0.0);
}

// ---- Onto the canvas, with smooth edges

struct Shown {
    @builtin(position) place: vec4f,
    @location(0) at: vec2f,
}

@vertex
fn window(@builtin(vertex_index) i: u32) -> Shown {
    let p = vec2f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0);
    return Shown(vec4f(p, 0.0, 1.0), vec2f(p.x + 1.0, 1.0 - p.y) / 2.0);
}

fn luma(c: vec4f) -> f32 {
    return dot(c.rgb, vec3f(0.3, 0.59, 0.11)) + c.a * 0.5;
}

@fragment
fn show(s: Shown) -> @location(0) vec4f {
    // FXAA, the short one: along an edge, colors are mixed.
    let texel = 1.0 / vec2f(textureDimensions(lit));
    let tap = array<vec2f, 4>(
        vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0), vec2f(1.0, 1.0));
    let own = textureSampleLevel(lit, smoothly, s.at, 0.0);
    var l: array<f32, 4>;
    for (var k = 0; k < 4; k++) {
        l[k] = luma(textureSampleLevel(lit, smoothly, s.at + tap[k] * texel, 0.0));
    }
    let m = luma(own);
    let least = min(m, min(min(l[0], l[1]), min(l[2], l[3])));
    let most = max(m, max(max(l[0], l[1]), max(l[2], l[3])));
    var color = own;
    if most - least > 0.03 {
        var along = vec2f((l[2] + l[3]) - (l[0] + l[1]), (l[0] + l[2]) - (l[1] + l[3]));
        let soft = max((l[0] + l[1] + l[2] + l[3]) * 0.03, 0.008);
        along = clamp(along / (min(abs(along.x), abs(along.y)) + soft), vec2f(-8.0), vec2f(8.0));
        let step = along * texel;
        let a = 0.5 * (textureSampleLevel(lit, smoothly, s.at - step / 6.0, 0.0)
            + textureSampleLevel(lit, smoothly, s.at + step / 6.0, 0.0));
        let b = a * 0.5 + 0.25 * (textureSampleLevel(lit, smoothly, s.at - step * 0.5, 0.0)
            + textureSampleLevel(lit, smoothly, s.at + step * 0.5, 0.0));
        let lb = luma(b);
        color = select(b, a, lb < least || lb > most);
    }
    if view.is_linear > 0.5 {
        color = vec4f(pow(color.rgb, vec3f(2.2)), color.a);
    }
    return color;
}
