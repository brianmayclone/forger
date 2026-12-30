// Light of a picture: how much of the sun reaches each point, and what comes
// from the sky and from everything around. One ray of each kind per point
// and picture. The passes after `trace` gather them over time and space.
enable wgpu_ray_query;

struct Camera {
    eye: vec4<f32>,      // w: tangent of half the height
    right: vec4<f32>,    // w: width by height
    up: vec4<f32>,
    ahead: vec4<f32>,
}

struct Frame {
    now: Camera,
    old: Camera,         // eye.w is 0 without an older picture
    sun: vec4<f32>,      // w: radius of the sun, as a tangent
    sunlight: vec4<f32>,
    sky: vec4<f32>,
    bounce: vec4<f32>,
    meadow: vec4<f32>,
    foliage: vec4<f32>,
    ground: vec4<f32>,   // snow, wetness, 1 if there is glass, and coloured lights
    size: vec4<u32>,     // width, height, number of the picture, lamps
    lamps: array<vec4<f32>, 8>, // w: strength
    // Lights that are wide and have a colour of their own.
    glows: array<Glow, 4>,
}

struct Glow {
    place: vec3<f32>,
    radius: f32,
    colour: vec3<f32>,
    // 0 for a ball, else how far eight of them are from the middle.
    hoop: f32,
}

struct Triangle {
    normals: array<u32, 3>,
    // Material, translucency and light of the game, a byte each.
    stuff: u32,
}

@group(0) @binding(0) var scene: acceleration_structure;
@group(0) @binding(1) var<storage, read> triangles: array<Triangle>;
@group(0) @binding(2) var<uniform> frame: Frame;
// Normal and distance of what is seen, distance 0 is the sky.
@group(0) @binding(3) var<storage, read_write> seen: array<vec4<f32>>;
@group(0) @binding(4) var<storage, read_write> seen_old: array<vec4<f32>>;
// Light on its way through the passes, see `pack`.
@group(0) @binding(5) var<storage, read_write> source: array<vec4<u32>>;
@group(0) @binding(6) var<storage, read_write> goal: array<vec4<u32>>;
@group(0) @binding(7) var<storage, read_write> memory: array<vec4<u32>>;
@group(0) @binding(8) var<storage, read_write> memory_old: array<vec4<u32>>;
// First all points as four half floats, then all as four bytes.
@group(0) @binding(9) var<storage, read_write> result: array<u32>;
@group(0) @binding(10) var<storage, read> palette: array<vec4<f32>>;

struct Light {
    around: vec3<f32>,
    // Shares of the sun and of the lamps that get here.
    sun: f32,
    lamps: f32,
    // Width of the edge of the sun's shadow.
    edge: f32,
    // Pictures in memory.
    count: f32,
    // Glass between here and the sun, one more than in `dye`. 0 is not known.
    pane: f32,
}

fn pack(l: Light) -> vec4<u32> {
    return vec4<u32>(pack2x16float(l.around.rg), pack2x16float(vec2<f32>(l.around.b, l.sun)), pack2x16float(vec2<f32>(l.lamps, l.edge)), pack2x16float(vec2<f32>(l.count, l.pane)));
}

fn unpack(p: vec4<u32>) -> Light {
    let a = unpack2x16float(p.x);
    let b = unpack2x16float(p.y);
    let c = unpack2x16float(p.z);
    let d = unpack2x16float(p.w);
    return Light(vec3<f32>(a, b.x), b.y, c.x, c.y, d.x, d.y);
}

const FAR: f32 = 400.0;
const AROUND: f32 = 64.0;
// Kinds of meshes.
// Records of a mesh begin at multiples of this, see `STEP` in scene.rs.
const STEP: u32 = 16u;
const SOLID: u32 = 1u;
const GLASS: u32 = 2u;

var<private> seed: u32;

fn random() -> f32 {
    seed = seed * 747796405u + 2891336453u;
    let word = ((seed >> ((seed >> 28u) + 4u)) ^ seed) * 277803737u;
    return f32((word >> 22u) ^ word) * 2.3283064e-10;
}

fn normal_of(packed: u32) -> vec3<f32> {
    let e = unpack2x16snorm(packed);
    var n = vec3<f32>(e.x, e.y, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += select(t, -t, n.x >= 0.0);
    n.y += select(t, -t, n.y >= 0.0);
    return normalize(n);
}

fn ray_at(camera: Camera, at: vec2<f32>) -> vec3<f32> {
    let p = (at / vec2<f32>(frame.size.xy)) * 2.0 - 1.0;
    return normalize(camera.ahead.xyz + camera.right.xyz * p.x * camera.eye.w * camera.right.w - camera.up.xyz * p.y * camera.eye.w);
}

struct Hit {
    distance: f32,
    normal: vec3<f32>,
    material: u32,
    leafy: f32,
    light: f32,
    // Seen from the side that is drawn.
    outside: bool,
}

fn follow(start: vec3<f32>, way: vec3<f32>, far: f32) -> Hit {
    var q: ray_query;
    rayQueryInitialize(&q, scene, RayDesc(1u, SOLID, 0.0, far, start, way));
    rayQueryProceed(&q);
    let found = rayQueryGetCommittedIntersection(&q);
    if found.kind == RAY_QUERY_INTERSECTION_NONE {
        return Hit(0.0, vec3<f32>(0.0), 0u, 0.0, 0.0, true);
    }
    let t = triangles[found.instance_custom_data * STEP + found.primitive_index];
    let b = found.barycentrics;
    let n = normal_of(t.normals[0]) * (1.0 - b.x - b.y) + normal_of(t.normals[1]) * b.x + normal_of(t.normals[2]) * b.y;
    return Hit(max(found.t, 0.0001), normalize(n), t.stuff & 255u, f32(t.stuff >> 8u & 255u) / 255.0, f32(t.stuff >> 16u & 255u) / 64.0, found.front_face);
}

// Distance to what stands in the way, 0 if nothing does.
fn blocked(start: vec3<f32>, way: vec3<f32>, far: f32) -> f32 {
    var q: ray_query;
    rayQueryInitialize(&q, scene, RayDesc(1u, SOLID, 0.0, far, start, way));
    rayQueryProceed(&q);
    let found = rayQueryGetCommittedIntersection(&q);
    return select(max(found.t, 0.0001), 0.0, found.kind == RAY_QUERY_INTERSECTION_NONE);
}

// Number of the nearest pane on the way.
fn pane(start: vec3<f32>, way: vec3<f32>) -> u32 {
    if frame.ground.z == 0.0 {
        return 0u;
    }
    var q: ray_query;
    rayQueryInitialize(&q, scene, RayDesc(1u, GLASS, 0.0, AROUND, start, way));
    rayQueryProceed(&q);
    let found = rayQueryGetCommittedIntersection(&q);
    if found.kind == RAY_QUERY_INTERSECTION_NONE {
        return 0u;
    }
    return triangles[found.instance_custom_data * STEP + found.primitive_index].stuff;
}

// Colour that light has after it.
fn dye(pane: u32) -> vec3<f32> {
    switch pane {
        case 1u: { return vec3<f32>(0.92, 0.045, 0.04); }
        case 2u: { return vec3<f32>(0.06, 0.52, 0.11); }
        case 3u: { return vec3<f32>(0.98, 0.40, 0.035); }
        default: { return vec3<f32>(1.0); }
    }
}

fn sideways(n: vec3<f32>) -> mat3x3<f32> {
    let s = select(1.0, -1.0, n.z < 0.0);
    let a = -1.0 / (s + n.z);
    let b = n.x * n.y * a;
    return mat3x3<f32>(vec3<f32>(1.0 + s * n.x * n.x * a, s * b, -s * n.x), vec3<f32>(b, s + n.y * n.y * a, -n.y), n);
}

fn to_sun() -> vec3<f32> {
    let r = sqrt(random()) * frame.sun.w;
    let a = random() * 6.2831853;
    return normalize(sideways(frame.sun.xyz) * vec3<f32>(r * cos(a), r * sin(a), 1.0));
}

// The colour of a material, as the shader of the land has it on average.
fn colour(hit: Hit) -> vec3<f32> {
    let tex = palette[hit.material].rgb;
    var c = tex * tex;
    let grey = dot(c, vec3<f32>(0.3, 0.6, 0.1));
    c = mix(c, vec3<f32>(grey), 0.2);
    let green = clamp((tex.g - max(tex.r, tex.b)) * 7.0, 0.0, 1.0);
    let tone = select(frame.meadow, frame.foliage, hit.leafy > 0.5);
    c = mix(c, grey * tone.rgb, green * tone.a);
    let open = clamp(hit.light * 6.0 - 3.6, 0.0, 1.0);
    let snow = open * clamp(hit.normal.y * 4.0 - 2.0, 0.0, 1.0) * clamp((frame.ground.x * 1.5 - 0.43) * 4.0, 0.0, 1.0);
    return mix(c * (1.0 - 0.38 * open * frame.ground.y), vec3<f32>(0.49, 0.53, 0.60), snow);
}

fn sky(way: vec3<f32>) -> vec3<f32> {
    return mix(frame.bounce.rgb, frame.sky.rgb, clamp(way.y * 0.6 + 0.6, 0.0, 1.0));
}

const FLAME: vec3<f32> = vec3<f32>(1.5, 0.69, 0.225);

struct Lamp {
    // What all lamps give without anything in between.
    strength: f32,
    // Of one of them, chosen by its strength: 1 if it can be seen.
    share: f32,
}

// The fall of the light is the one of the shader of the land.
fn lamps(place: vec3<f32>, n: vec3<f32>) -> Lamp {
    var each: array<f32, 8>;
    var sum = 0.0;
    for (var i = 0u; i < frame.size.w; i++) {
        let way = frame.lamps[i].xyz - place;
        let far = dot(way, way);
        each[i] = frame.lamps[i].w * max(dot(n, way) * inverseSqrt(far + 0.01) * 0.8 + 0.2, 0.0) * clamp(1.0 - far * 0.0045, 0.0, 1.0) / (0.6 + far * 0.32);
        sum += each[i];
    }
    if sum < 0.0005 {
        return Lamp(0.0, 1.0);
    }
    var left = random() * sum;
    var chosen = 0u;
    for (var i = 0u; i < frame.size.w; i++) {
        if each[i] > 0.0 {
            chosen = i;
            left -= each[i];
            if left <= 0.0 {
                break;
            }
        }
    }
    // A flame is not a point. Its own lamp must not be in the way.
    let flicker = (vec3<f32>(random(), random(), random()) - 0.5) * 0.22;
    let way = frame.lamps[chosen].xyz + flicker - place;
    let far = length(way);
    let free = far < 0.55 || blocked(place, way / far, far - 0.5) == 0.0;
    return Lamp(sum, select(0.0, 1.0, free));
}

// What a coloured light gives from a point of it, with nothing in between.
fn gleam(way: vec3<f32>, n: vec3<f32>) -> f32 {
    let far = dot(way, way);
    return max(dot(n, way) * inverseSqrt(far + 0.0001), 0.0) * clamp(1.0 - far * 0.0016, 0.0, 1.0) / (1.0 + far * 0.12);
}

// Windows of a hoop, even all around.
const WINDOWS: u32 = 8u;

fn window(glow: Glow, i: u32) -> vec3<f32> {
    let turn = (f32(i) + 0.5) * 6.2831853 / f32(WINDOWS);
    return glow.place + vec3<f32>(cos(turn), 0.0, sin(turn)) * glow.hoop;
}

// What the coloured lights give, with what stands in between. Each is a ball
// or a hoop of them, so a ray goes to any point in it.
fn glows(place: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < u32(frame.ground.w); i++) {
        let glow = frame.glows[i];
        var middle = glow.place;
        // Of a hoop one window, those that give more light more often.
        var many = 1.0;
        if glow.hoop > 0.0 {
            var each: array<f32, WINDOWS>;
            var all = 0.0;
            for (var k = 0u; k < WINDOWS; k++) {
                each[k] = gleam(window(glow, k) - place, n) + 0.0001;
                all += each[k];
            }
            var left = random() * all;
            var chosen = 0u;
            for (var k = 0u; k < WINDOWS; k++) {
                chosen = k;
                left -= each[k];
                if left <= 0.0 {
                    break;
                }
            }
            middle = window(glow, chosen);
            many = all / each[chosen];
        }
        let up = random() * 2.0 - 1.0;
        let turn = random() * 6.2831853;
        let flat = sqrt(1.0 - up * up);
        let way = middle + vec3<f32>(flat * cos(turn), up, flat * sin(turn)) * glow.radius * pow(random(), 0.3333) - place;
        let long = length(way) + 0.001;
        let part = min(gleam(way, n) * many, 4.0);
        if part > 0.0005 && blocked(place, way / long, max(long - 0.05, 0.01)) == 0.0 {
            sum += glow.colour * part;
        }
    }
    return sum;
}

// Where a place was in the last picture, in points. z is its distance.
fn before(place: vec3<f32>) -> vec3<f32> {
    let way = place - frame.old.eye.xyz;
    let z = dot(way, frame.old.ahead.xyz);
    if z < 0.05 {
        return vec3<f32>(-9.0);
    }
    let x = dot(way, frame.old.right.xyz) / (z * frame.old.eye.w * frame.old.right.w);
    let y = -dot(way, frame.old.up.xyz) / (z * frame.old.eye.w);
    return vec3<f32>((vec2<f32>(x, y) * 0.5 + 0.5) * vec2<f32>(frame.size.xy), length(way));
}

// Light from around at a place, w is 0 if the last picture does not show it.
fn shown(place: vec3<f32>, n: vec3<f32>) -> vec4<f32> {
    if frame.old.eye.w == 0.0 {
        return vec4<f32>(0.0);
    }
    let was = before(place);
    let at = vec2<i32>(floor(was.xy));
    if any(at < vec2<i32>(0)) || any(at >= vec2<i32>(frame.size.xy)) {
        return vec4<f32>(0.0);
    }
    let j = u32(at.y) * frame.size.x + u32(at.x);
    let there = seen_old[j];
    if there.w == 0.0 || abs(there.w - was.z) > 0.03 * was.z + 0.03 || dot(there.xyz, n) < 0.8 {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(unpack(memory_old[j]).around, 1.0);
}

@compute @workgroup_size(8, 8)
fn trace(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= frame.size.xy) {
        return;
    }
    let i = id.y * frame.size.x + id.x;
    seed = (id.x * 1973u + id.y * 9277u + frame.size.z * 26699u) | 1u;
    random();
    let eye = frame.now.eye.xyz;
    let ray = ray_at(frame.now, vec2<f32>(id.xy) + 0.5);
    let hit = follow(eye, ray, FAR);
    let leaf = hit.leafy > 0.1;
    // Two walls may stand back to back in the same place, then the ray may
    // find the one that looks away. Leaves have two sides. Normals of round
    // things may lean away a little, those of narrow ridges a lot: they only
    // turn as far as they have to, or light would be looked for in the ground.
    var n = hit.normal;
    let lean = dot(n, ray);
    if !leaf && lean > 0.3 {
        n = select(-n, normalize(n - ray * (lean + 0.05)), hit.outside);
    }
    seen[i] = vec4<f32>(n, hit.distance);
    if hit.distance == 0.0 {
        source[i] = pack(Light(sky(vec3<f32>(0.0, 1.0, 0.0)), 1.0, 1.0, 0.0, 0.0, 0.0));
        return;
    }
    let away = 0.004 + hit.distance * 0.0006;
    let place = eye + ray * hit.distance;
    let start = place + n * away;

    var share = 0.0;
    var edge = 0.0;
    var sunward = frame.sun.xyz;
    let bright = max(frame.sunlight.r, frame.sunlight.g) > 0.001;
    if bright && (leaf || dot(n, frame.sun.xyz) > 0.0) {
        let way = to_sun();
        let from_here = select(start, place + way * (0.05 + away), leaf);
        let block = blocked(from_here, way, FAR);
        share = select(0.0, 1.0, block == 0.0);
        // Light that gets here has the colour of its own way, which at the
        // rim of a pane is not the one to the middle of the sun.
        sunward = select(sunward, way, block == 0.0);
        edge = block * frame.sun.w;
    }

    // One way out of the half space, straight ones more often.
    let r = random();
    let a = random() * 6.2831853;
    let out = sideways(n) * vec3<f32>(sqrt(r) * cos(a), sqrt(r) * sin(a), sqrt(1.0 - r));
    let other = follow(start, out, AROUND);
    var light: vec3<f32>;
    if other.distance == 0.0 {
        light = sky(out) * dye(pane(start, out));
    } else {
        let at = start + out * other.distance;
        var m = other.normal;
        if dot(m, out) > 0.0 {
            m = -m;
        }
        // What this second place gets from around it is known if the last
        // picture shows it, so light goes on from wall to wall. Else guess.
        var there = sky(m) * min(other.light, 1.0) * 0.55;
        let known = shown(at, m);
        if known.w > 0.0 {
            there = known.rgb;
        }
        let facing = dot(m, frame.sun.xyz);
        if bright && facing > 0.0 && blocked(at + m * 0.01, frame.sun.xyz, FAR) == 0.0 {
            there += frame.sunlight.rgb * facing * dye(pane(at, frame.sun.xyz));
        }
        let glow = lamps(at + m * 0.01, m);
        there += FLAME * glow.strength * glow.share + glows(at + m * 0.01, m);
        light = colour(other) * there;
    }
    light += glows(start, n);
    var glass = 0u;
    if bright && (leaf || dot(n, frame.sun.xyz) > 0.0) {
        // Beside the light it may still be known. Without a pane there and
        // without sun it is a wall, and the points around know better.
        glass = pane(start, sunward) + 1u;
        glass = select(glass, 0u, glass == 1u && share == 0.0);
    }
    source[i] = pack(Light(min(light, vec3<f32>(6.0)), share, lamps(start, n).share, edge, 0.0, f32(glass)));
}

@compute @workgroup_size(8, 8)
fn remember(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= frame.size.xy) {
        return;
    }
    let i = id.y * frame.size.x + id.x;
    let here = seen[i];
    var light = unpack(source[i]);
    var sum = Light();
    var glass = 0.0;
    var nearest = 0.0;
    var weight = 0.0;
    if here.w > 0.0 && frame.old.eye.w > 0.0 {
        let place = frame.now.eye.xyz + ray_at(frame.now, vec2<f32>(id.xy) + 0.5) * here.w;
        let was = before(place);
        let corner = floor(was.xy - 0.5);
        let part = was.xy - 0.5 - corner;
        for (var k = 0; k < 4; k++) {
            let step = vec2<i32>(k & 1, k >> 1);
            let at = vec2<i32>(corner) + step;
            if any(at < vec2<i32>(0)) || any(at >= vec2<i32>(frame.size.xy)) {
                continue;
            }
            let j = u32(at.y) * frame.size.x + u32(at.x);
            let there = seen_old[j];
            // The same surface, not something behind it.
            if there.w == 0.0 || abs(there.w - was.z) > 0.03 * was.z + 0.03 || dot(there.xyz, here.xyz) < 0.85 {
                continue;
            }
            let side = mix(1.0 - part, part, vec2<f32>(step));
            let w = side.x * side.y + 0.0001;
            let old = unpack(memory_old[j]);
            sum.around += old.around * w;
            sum.sun += old.sun * w;
            sum.lamps += old.lamps * w;
            sum.edge += old.edge * w;
            sum.count += old.count * w;
            if old.pane > 0.0 && w > nearest {
                nearest = w;
                glass = old.pane;
            }
            weight += w;
        }
    }
    var count = 1.0;
    if weight > 0.01 {
        count = min(sum.count / weight + 1.0, 40.0);
        let quick = max(1.0 / count, 0.10);
        light.around = mix(sum.around / weight, light.around, 1.0 / count);
        light.sun = mix(sum.sun / weight, light.sun, quick);
        light.lamps = mix(sum.lamps / weight, light.lamps, quick);
        // Only blocked rays know how wide the edge is.
        let edge = sum.edge / weight;
        light.edge = select(edge * 0.97, mix(edge, light.edge, 0.2), light.edge > 0.0);
    }
    light.count = count;
    // In the soft edge only some pictures see the sun, all need its colour.
    // Without any light left there is no colour to remember either.
    if light.pane == 0.0 && light.sun > 0.002 {
        light.pane = glass;
    }
    memory[i] = pack(light);
}

fn smooth_by(id: vec2<u32>, step: i32) {
    if any(id >= frame.size.xy) {
        return;
    }
    let i = id.y * frame.size.x + id.x;
    let here = seen[i];
    if here.w == 0.0 {
        goal[i] = source[i];
        return;
    }
    let eye = frame.now.eye.xyz;
    let place = eye + ray_at(frame.now, vec2<f32>(id) + 0.5) * here.w;
    // Size of a point there.
    let grain = here.w * frame.now.eye.w * 2.0 / f32(frame.size.y);
    var own = unpack(source[i]);
    var kernel = array<f32, 3>(0.375, 0.25, 0.0625);
    var light = own.around * 0.140625;
    var lights = 0.140625;
    var share = own.sun * 0.140625;
    var shares = 0.140625;
    var lamp = own.lamps * 0.140625;
    var many = 0.140625;
    var closest = 0.0;
    let known = own.pane > 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let at = vec2<i32>(id) + vec2<i32>(x, y) * step;
            if (x == 0 && y == 0) || any(at < vec2<i32>(0)) || any(at >= vec2<i32>(frame.size.xy)) {
                continue;
            }
            let j = u32(at.y) * frame.size.x + u32(at.x);
            let there = seen[j];
            if there.w == 0.0 {
                continue;
            }
            let way = eye + ray_at(frame.now, vec2<f32>(at) + 0.5) * there.w - place;
            let off = abs(dot(way, here.xyz)) / (grain * 2.0 + 0.012);
            let w = kernel[abs(x)] * kernel[abs(y)] * pow(max(dot(here.xyz, there.xyz), 0.0), 24.0) * exp(-off);
            let other = unpack(source[j]);
            light += other.around * w;
            lights += w;
            // The edge of a shadow is as wide as its thrower is far away.
            let reach = max(own.edge, other.edge) * 0.5 + grain * 0.7;
            let apart = dot(way, way);
            let v = w * exp(-apart / (2.0 * reach * reach));
            share += other.sun * v;
            shares += v;
            if !known && other.pane > 0.0 && v > closest {
                closest = v;
                own.pane = other.pane;
            }
            let u = w * exp(-apart / (2.0 * (0.012 + grain * grain)));
            lamp += other.lamps * u;
            many += u;
        }
    }
    own.around = light / lights;
    own.sun = share / shares;
    own.lamps = lamp / many;
    goal[i] = pack(own);
}

@compute @workgroup_size(8, 8)
fn smooth1(@builtin(global_invocation_id) id: vec3<u32>) {
    smooth_by(id.xy, 1);
}
@compute @workgroup_size(8, 8)
fn smooth2(@builtin(global_invocation_id) id: vec3<u32>) {
    smooth_by(id.xy, 2);
}
@compute @workgroup_size(8, 8)
fn smooth4(@builtin(global_invocation_id) id: vec3<u32>) {
    smooth_by(id.xy, 4);
}
@compute @workgroup_size(8, 8)
fn smooth8(@builtin(global_invocation_id) id: vec3<u32>) {
    smooth_by(id.xy, 8);
}

// Half floats for the texture. Plants sway in the picture but not here, so
// points at edges may have seen the sky: they take the light beside them.
@compute @workgroup_size(8, 8)
fn finish(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= frame.size.xy) {
        return;
    }
    let i = id.y * frame.size.x + id.x;
    let own = unpack(source[i]);
    var light = vec4<f32>(own.around, own.sun);
    var lamp = own.lamps;
    if seen[i].w == 0.0 {
        var sum = vec4<f32>(0.0);
        var many = 0.0;
        var count = 0.0;
        for (var y = -2; y <= 2; y++) {
            for (var x = -2; x <= 2; x++) {
                let at = vec2<i32>(id.xy) + vec2<i32>(x, y);
                if any(at < vec2<i32>(0)) || any(at >= vec2<i32>(frame.size.xy)) {
                    continue;
                }
                let j = u32(at.y) * frame.size.x + u32(at.x);
                if seen[j].w > 0.0 {
                    let other = unpack(source[j]);
                    sum += vec4<f32>(other.around, other.sun);
                    many += other.lamps;
                    count += 1.0;
                }
            }
        }
        if count > 0.0 {
            light = sum / count;
            lamp = many / count;
        }
    }
    result[i * 2u] = pack2x16float(light.rg);
    result[i * 2u + 1u] = pack2x16float(light.ba);
    result[frame.size.x * frame.size.y * 2u + i] = pack4x8unorm(vec4<f32>(lamp, dye(max(u32(own.pane + 0.5), 1u) - 1u)));
}
