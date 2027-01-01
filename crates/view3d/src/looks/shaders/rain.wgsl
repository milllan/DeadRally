// Rain in depth: drops in a box round the view that stand in the world while the eye goes through
// them, and splashes where they land. Nothing is kept: each is worked out of its number and the time.

struct Drop {
    @builtin(position) at: vec4f,
    // Aside and along a streak; or the place in a splash.
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) colour: vec4f,
    // Of a ring how wide it is, or less than 0 for a streak.
    @location(2) @interpolate(flat) ring: f32,
};

// The race's, in seconds.
const TICK = 0.014;
// How fast a drop falls, and the wind, in metres a second.
const FALL = vec3f(2.4, -15.0, 1.4);
// The box of the drops, and of the splashes on the ground.
const BOX = vec3f(34.0, 17.0, 34.0);
const GROUND = vec2f(44.0, 44.0);

// 1 up to the first, 0 from the second on.
fn falls(low: f32, high: f32, x: f32) -> f32 {
    return 1.0 - smoothstep(low, high, x);
}

fn hash1(n: u32) -> f32 {
    var x = n * 747796405u + 2891336453u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    return f32((x >> 22u) ^ x) / 4294967295.0;
}

fn hash3(n: u32) -> vec3f {
    return vec3f(hash1(n * 3u), hash1(n * 3u + 1u), hash1(n * 3u + 2u));
}

fn corner_of(index: u32) -> vec2f {
    let corners = array<vec2f, 6>(
        vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
        vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0),
    );
    return corners[index];
}

fn wrapped(at: vec3f, middle: vec3f, size: vec3f) -> vec3f {
    let start = middle - size * 0.5;
    return start + fract((at - start) / size) * size;
}

// From far off all of the picture is as far away, and the boxes are as large as that.
const WIDER = vec2f(1.0, 0.35);

// Where the view looks, on the ground: the boxes are round it.
fn looks_at(far: f32) -> vec3f {
    let way = normalize(cross(frame.up.xyz, frame.right.xyz));
    let usual = vec3f(frame.eye.x + way.x * far, 0.0, frame.eye.z + way.z * far);
    let ground = frame.eye.xyz + way * (frame.eye.y / max(-way.y, 0.1));
    return mix(usual, vec3f(ground.x, 0.0, ground.z), is_far_off());
}

@vertex
fn drop_corner(@builtin(vertex_index) index: u32, @builtin(instance_index) which: u32) -> Drop {
    let corner = corner_of(index);
    let own = hash3(which);
    // Not by a number that is in its place too: at some time all would be in one row.
    let fall = FALL * (0.85 + 0.3 * hash1(which + 90001u));
    let wider = 1.0 + WIDER * is_far_off();
    let box = BOX * vec3f(wider.x, 1.0, wider.y);
    let middle = looks_at(15.0) + vec3f(0.0, box.y * 0.5, 0.0);
    let p = wrapped(own * BOX * 7.0 + fall * frame.eye.w, middle, box);
    // As long as it falls while a frame is seen, past an eye that moves.
    let past = fall - frame.goes.xyz * 0.45;
    // Seen from above it falls away from the eye: longer, and wide enough to be seen from so far off.
    let tail = p - past * (0.026 + 0.05 * is_far_off());
    let a = frame.seen * vec4f(p, 1.0);
    let b = frame.seen * vec4f(tail, 1.0);
    var out: Drop;
    out.ring = -1.0;
    out.uv = corner;
    let far = distance(p, frame.eye.xyz);
    if a.w < 0.4 || b.w < 0.4 {
        out.at = vec4f(0.0, 0.0, -1.0, 1.0);
        return out;
    }
    // Never thinner than a pixel, but fainter instead.
    let pixel = frame.ahead.w * a.w;
    let real = 0.0065 * (1.0 + 2.5 * is_far_off());
    let wide = max(real, pixel * 0.62);
    let side = normalize(cross(past, frame.eye.xyz - p));
    let place = select(p, tail, corner.y < 0.0) + side * corner.x * wide;
    out.at = frame.seen * vec4f(place, 1.0);
    let ends = falls(box.y * 0.8, box.y, p.y);
    let start = abs(p.xz - middle.xz) / (box.xz * 0.5);
    let edge = falls(0.75, 1.0, max(start.x, start.y));
    let near = smoothstep(1.0, 6.0, far);
    let much = min(real / wide, 1.0) * 0.75 * ends * edge * near * (0.5 + 0.5 * own.x);
    // The lamps show it.
    let light = frame.drops.rgb * 1.9 + lamps_on(vec3f(p.x, p.y * 0.55, p.z));
    out.colour = vec4f(light, much * (1.0 - air_before(p) * 0.7));
    return out;
}

@vertex
fn splash_corner(@builtin(vertex_index) index: u32, @builtin(instance_index) which: u32) -> Drop {
    let corner = corner_of(index);
    let lasts = 17.0 + 12.0 * hash1(which * 7u);
    let time = frame.eye.w / (lasts * TICK) + hash1(which * 7u + 1u);
    let round = floor(time);
    let age = time - round;
    let own = hash3(which * 131u + u32(round) * 7919u);
    let middle = looks_at(17.0);
    let ground = GROUND * (1.0 + (WIDER * 1.3 - 0.3) * is_far_off());
    let at = wrapped(vec3f(own.x * GROUND.x * 5.0, 0.0, own.y * GROUND.y * 5.0), middle, vec3f(ground.x, 1.0, ground.y));
    let p = vec3f(at.x, 0.025, at.z);
    let water = water_at(p);
    let is_puddle = water.x > 0.52;
    let far = distance(p, frame.eye.xyz);
    var out: Drop;
    out.uv = corner;
    // Every third shows the water that jumps up, the others the ring; a puddle has rings alone.
    let jumps = which % 3u == 0u && !is_puddle;
    let left = 1.0 - age;
    var place: vec3f;
    if jumps {
        let high = 0.04 + 0.12 * sin(min(age * 1.8, 1.0) * 3.14);
        place = p + frame.right.xyz * corner.x * (0.035 + 0.05 * age) + vec3f(0.0, (corner.y * 0.5 + 0.5) * high, 0.0);
        out.ring = 3.0;
    } else {
        let size = select(0.03 + 0.1 * age, 0.05 + 0.4 * age, is_puddle);
        place = p + vec3f(corner.x, 0.0, corner.y) * size;
        // At least a pixel wide.
        out.ring = clamp(frame.ahead.w * far / size * 1.3, 0.16, 1.0);
    }
    out.at = frame.seen * vec4f(place, 1.0);
    let edge = falls(0.7, 1.0, max(abs(p.x - middle.x) / ground.x, abs(p.z - middle.z) / ground.y) * 2.0);
    let light = frame.drops.rgb + lamps_on(p);
    let much = left * left * select(0.34, 0.4, is_puddle) * edge * falls(14.0, 34.0, far - frame.before.w);
    out.colour = vec4f(light, much * (1.0 - air_before(p)));
    if water.y > 0.3 || much < 0.01 {
        out.at = vec4f(0.0, 0.0, -1.0, 1.0);
    }
    return out;
}

@fragment
fn drop_there(in: Drop) -> @location(0) vec4f {
    var much = 1.0 - in.uv.x * in.uv.x;
    if in.ring < 0.0 {
        // Brightest at its head.
        much *= 0.35 + 0.65 * (in.uv.y * 0.5 + 0.5);
    } else if in.ring > 2.0 {
        // A little heap of water, thin at its top.
        let up = in.uv.y * 0.5 + 0.5;
        let aside = in.uv.x / (1.05 - 0.6 * up);
        much = max(1.0 - aside * aside, 0.0) * (1.0 - up);
    } else {
        let off = (length(in.uv) - 1.0 + in.ring) / in.ring;
        much = max(1.0 - off * off, 0.0);
    }
    much *= in.colour.a;
    return vec4f(in.colour.rgb * much, much * 0.35);
}
