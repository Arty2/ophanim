// Things in the room, lit: how near they are and which way they face first, then the tones of
// Cell or the soft, gray light of Clay from that, then smooth edges. Lengths are millimetres of the
// drawing: right, down, near.

struct View {
    // From the drawing to pixels, and back.
    there: mat3x3f,
    back: mat3x3f,
    size: vec2f,
    is_clay: f32,
    // Which time clay is touched: a little elsewhere at each.
    touch: f32,
    // Whether the window's colors are written as light and not as they're seen.
    is_linear: f32,
    // What the light meets: left, top, and one by the width and height of its picture.
    casts: vec4f,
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

// ---- What the light meets first

// How far and near things are at most, millimetres, for depths from 0 to 1.
const FAR = 50000.0;

// Moved along the light until it's on the wall: what's on one ray of it is in one place.
fn cast_at(at: vec3f) -> vec3f {
    let q = (at.xy - LIGHT.xy / LIGHT.z * at.z - view.casts.xy) * view.casts.zw;
    return vec3f(q, (at.z + FAR) / (2.0 * FAR));
}

@vertex
fn casting(c: Corner) -> @builtin(position) vec4f {
    let q = cast_at(c.at);
    return vec4f(q.x * 2.0 - 1.0, 1.0 - q.y * 2.0, q.z, 1.0);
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
@group(1) @binding(3) var casts: texture_depth_2d;
@group(1) @binding(4) var compares: sampler_comparison;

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
fn waves(p: vec2f) -> f32 {
    let i = floor(p);
    let f = smoothstep(vec2f(0.0), vec2f(1.0), fract(p));
    let a = mix(chance(i), chance(i + vec2f(1.0, 0.0)), f.x);
    let b = mix(chance(i + vec2f(0.0, 1.0)), chance(i + vec2f(1.0, 1.0)), f.x);
    return mix(a, b, f.y) * 2.0 - 1.0;
}

// How high clay is where fingers pressed it: large dents with smaller ones in them.
fn lumps(p: vec2f) -> f32 {
    return waves(p / 38.0) + 0.45 * waves(p / 13.0);
}

// Fingerprints are in cells this large, millimetres, their lines this far apart and this dark.
// They're those of who makes a small model of the room, so they're large beside what's in it.
const PRINT: f32 = 210.0;
const RIDGE: f32 = 14.0;
const LINES: f32 = 0.2;

// Where on clay a place is, a little elsewhere each time it's touched.
fn touched(at: vec3f) -> vec2f {
    return at.xy + vec2f(view.touch * 17.0, view.touch * 29.0) + at.z * 0.37;
}

// How deep the lines of fingerprints are at a place, from 0 to 1.
fn prints(p: vec2f) -> f32 {
    let i = floor(p / PRINT);
    var best = 0.0;
    var on = vec2f(0.0);
    var kind = 0.0;
    // Only the print that's pressed most there, or their lines would cross.
    for (var x = -1; x <= 1; x++) {
        for (var y = -1; y <= 1; y++) {
            let c = i + vec2f(f32(x), f32(y));
            let off = vec2f(chance(c + 3.1), chance(c + 7.7)) - 0.5;
            let turn = (chance(c + 5.3) - 0.5) * 2.6;
            let v = p - (c + 0.5 + off * 0.7) * PRINT;
            let q = vec2f(v.x * cos(turn) + v.y * sin(turn), v.y * cos(turn) - v.x * sin(turn));
            // A finger's tip: higher than it's wide.
            let much = 1.0 - length(q / (vec2f(0.46, 0.64) * PRINT));
            if much > best {
                best = much;
                on = q;
                kind = chance(c + 9.1);
            }
        }
    }
    // A whorl goes round its middle, and a loop comes back to where it's from.
    let long = select(0.0, PRINT, kind > 0.4);
    let core = vec2f(on.x, on.y - clamp(on.y, 0.0, long));
    let around = length(core * vec2f(1.0, 0.75)) + waves(on / 50.0) * 9.0;
    let line = 0.5 - 0.5 * cos(around / RIDGE * 6.28318);
    // Here and there a finger touched less.
    let worn = 0.75 + 0.25 * waves(on / 38.0 + kind * 50.0);
    return line * smoothstep(0.0, 0.22, best) * worn;
}

// The same for pixels this large, millimetres: from farther off prints twice as large take over,
// and again, as the lines of the others couldn't be told apart.
fn prints_from(p: vec2f, mm: f32) -> f32 {
    let far = clamp(log2(mm / RIDGE * 6.0), 0.0, 4.0);
    let size = exp2(floor(far));
    let next = smoothstep(0.7, 1.0, fract(far));
    let these = prints(p / size);
    if next == 0.0 {
        return these;
    }
    return mix(these, prints(p / (size * 2.0)), next);
}

// How much of the light something nearer to it takes.
fn shadow(at: vec3f) -> f32 {
    let q = cast_at(at);
    if any(q.xy < vec2f(0.0)) || any(q.xy > vec2f(1.0)) {
        return 0.0;
    }
    return textureSampleCompareLevel(casts, compares, q.xy, q.z);
}

// The same with soft edges, softer the farther away what takes it is, and then it takes less.
fn soft_shadow(at: vec3f, turn: f32) -> f32 {
    let q = cast_at(at);
    let size = vec2f(textureDimensions(casts));
    // How far away it is, of what's looked at about there.
    var far = 0.0;
    var many = 0.0;
    for (var k = 0; k < 4; k++) {
        let a = (f32(k) + turn) * 1.5708;
        let p = q.xy + vec2f(cos(a), sin(a)) * 24.0 * view.casts.zw;
        if any(p < vec2f(0.0)) || any(p >= vec2f(1.0)) {
            continue;
        }
        let near = textureLoad(casts, vec2i(p * size), 0) * 2.0 * FAR - FAR;
        if near > at.z {
            far += near - at.z;
            many += 1.0;
        }
    }
    far = select(0.0, far / many, many > 0.0);
    let wide = 3.0 + min(far * 0.03, 30.0);
    var taken = 0.0;
    for (var k = 0; k < 6; k++) {
        let a = (f32(k) + turn) * 2.39996;
        let r = wide * sqrt((f32(k) + 0.5) / 6.0);
        // Moved along with where it is in the drawing.
        taken += shadow(at + vec3f(cos(a) * r, sin(a) * r, 0.0));
    }
    return taken / 6.0 * (1.0 - 0.5 * min(far / 820.0, 1.0));
}

fn anime(ink: vec4f, n: vec3f, at: vec3f) -> vec3f {
    let d = dot(n, LIGHT);
    var tone = select(select(0.4, 0.66, d > 0.06), 0.96, d > 0.4);
    if d > 0.06 && shadow(at + n * 9.0) > 0.5 {
        tone = min(tone, 0.5);
    }
    // Shade is a little colder than light.
    let cold = mix(vec3f(0.86, 0.95, 1.12), vec3f(1.0), smoothstep(0.4, 0.96, tone));
    return min(ink.rgb * tone * cold, vec3f(1.0));
}

// How deep fingers press clay.
const PRESSED: f32 = 0.24;
// How much that shows, whichever way the clay faces.
const SHOWN: f32 = 0.4;

// An architect's model, of white clay pressed by hand and without colors: what faces up is
// lightest, then what faces who looks, and shade is only a little darker.
fn clay(ink: vec4f, faces: vec3f, at: vec3f, px: vec2f) -> vec3f {
    let touch = touched(at);
    let e = 5.0;
    let high = lumps(touch);
    let slope = vec2f(lumps(touch + vec2f(e, 0.0)), lumps(touch + vec2f(0.0, e))) - high;
    let n = normalize(faces - vec3f(slope, 0.0) * PRESSED);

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
    let open = clamp(1.0 - hidden / f32(taps) * 3.6, 0.0, 1.0);

    let taken = soft_shadow(at + faces * 9.0, turn);
    let direct = smoothstep(-0.5, 1.0, dot(n, LIGHT)) * (1.0 - 0.75 * smoothstep(0.0, 0.8, taken));
    let sky = 0.5 - 0.5 * n.y;
    let tone = (0.62 + 0.25 * direct + 0.12 * sky) * mix(0.62, 1.0, open);
    let dent = 1.0 + SHOWN * (dot(n, LIGHT) - dot(faces, LIGHT));
    // White ink is white clay; other inks are a gray as light as they are.
    let gray = dot(ink.rgb, vec3f(0.3, 0.59, 0.11));
    return vec3f(min(tone * dent, 1.0) * mix(0.6, 1.0, gray));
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
    let soft = select(own, sum / many, many > 0.0);
    // After that, or their fine lines would be smoothed away.
    let mm = length(view.back[0].xy) / abs((view.back * vec3f(place.xy, 1.0)).z);
    let dark = LINES * prints_from(touched(vec3f(drawing_at(place.xy), near)), mm);
    return vec4f(soft.rgb * (1.0 - dark), soft.a);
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
