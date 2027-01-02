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
// So many there are of each in rain that is 1 heavy (`looks/mod.rs`).
const DROPS: f32 = 3400.0;
const SPLASHES: f32 = 900.0;

// Two rains, one round an eye near by and one under an eye far off, each in boxes of its own that never change:
// a drop's place comes of its box's size, and all would leap if that grew. As the eye goes from one to the other
// the one comes as the other goes.
struct Rain {
    // The box of the drops, and of the splashes on the ground; and up to how much of their sides they are whole.
    box: vec3f,
    ground: vec2f,
    whole: f32,
    // How far before the eye their middles are, if they are not where it looks.
    before: vec2f,
    // How long a drop's streak is, in seconds, and how wide.
    lasts: f32,
    wide: f32,
    // How many there are of what the near one has.
    many: f32,
    // How much there is of it now.
    there: f32,
    is_far: bool,
}

// The far one is for the widest picture, without a bar, whose top is 90 m of the ground wide. Seen from above a
// drop falls away from the eye: longer, and wide enough to be seen from so far off.
fn rain_of(is_far: bool) -> Rain {
    let far = is_far_off();
    if is_far {
        return Rain(vec3f(102.0, 17.0, 56.0), vec2f(102.0, 50.0), 0.9, vec2f(0.0), 0.076, 0.023, 2.0, far, true);
    }
    return Rain(vec3f(34.0, 17.0, 34.0), vec2f(44.0), 0.75, vec2f(15.0, 17.0), 0.026, 0.0065, 1.0, 1.0 - far, false);
}

// Which of the two number `index` is of, and its number there: while there are both every other one.
struct One { is_far: bool, which: u32 }

fn one_of(index: u32) -> One {
    let far = is_far_off();
    if far > 0.0 && far < 1.0 {
        return One((index & 1u) == 1u, index >> 1u);
    }
    return One(far >= 1.0, index);
}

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

// Where the view looks, on the ground: the boxes are round it. From far off that is the picture's middle.
fn looks_at(rain: Rain, far: f32) -> vec3f {
    let way = normalize(cross(frame.up.xyz, frame.right.xyz));
    if rain.is_far {
        let ground = frame.eye.xyz + way * (frame.eye.y / max(-way.y, 0.1));
        return vec3f(ground.x, 0.0, ground.z);
    }
    return vec3f(frame.eye.x + way.x * far, 0.0, frame.eye.z + way.z * far);
}

@vertex
fn drop_corner(@builtin(vertex_index) index: u32, @builtin(instance_index) number: u32) -> Drop {
    let one = one_of(number);
    let which = one.which;
    let rain = rain_of(one.is_far);
    let box = rain.box;
    let corner = corner_of(index);
    let own = hash3(which);
    // Not by a number that is in its place too: at some time all would be in one row.
    let fall = FALL * (0.85 + 0.3 * hash1(which + 90001u));
    let middle = looks_at(rain, rain.before.x) + vec3f(0.0, box.y * 0.5, 0.0);
    let p = wrapped(own * box * 7.0 + fall * frame.eye.w, middle, box);
    // As long as it falls while a frame is seen, past an eye that moves as the car does.
    let past = fall - frame.goes.xyz * 0.45;
    let tail = p - past * rain.lasts;
    let a = frame.seen * vec4f(p, 1.0);
    let b = frame.seen * vec4f(tail, 1.0);
    var out: Drop;
    out.ring = -1.0;
    out.uv = corner;
    let far = distance(p, frame.eye.xyz);
    if a.w < 0.4 || b.w < 0.4 || rain.there <= 0.0 || which >= u32(DROPS * rain.many * frame.goes.w) {
        out.at = vec4f(0.0, 0.0, -1.0, 1.0);
        return out;
    }
    // Never thinner than a pixel, but fainter instead.
    let pixel = frame.ahead.w * a.w;
    let real = rain.wide;
    let wide = max(real, pixel * 0.62);
    let side = normalize(cross(past, frame.eye.xyz - p));
    let place = select(p, tail, corner.y < 0.0) + side * corner.x * wide;
    out.at = frame.seen * vec4f(place, 1.0);
    let ends = falls(box.y * 0.8, box.y, p.y);
    let start = abs(p.xz - middle.xz) / (box.xz * 0.5);
    let edge = falls(rain.whole, 1.0, max(start.x, start.y)) * rain.there;
    let near = smoothstep(1.0, 6.0, far);
    let much = min(real / wide, 1.0) * 0.75 * ends * edge * near * (0.5 + 0.5 * own.x);
    // The lamps show it.
    let light = frame.drops.rgb * 1.9 + lamps_on(vec3f(p.x, p.y * 0.55, p.z));
    out.colour = vec4f(light, much * (1.0 - air_before(p) * 0.7));
    return out;
}

@vertex
fn splash_corner(@builtin(vertex_index) index: u32, @builtin(instance_index) number: u32) -> Drop {
    let one = one_of(number);
    let which = one.which;
    let rain = rain_of(one.is_far);
    let ground = rain.ground;
    let corner = corner_of(index);
    let lasts = 17.0 + 12.0 * hash1(which * 7u);
    let time = frame.eye.w / (lasts * TICK) + hash1(which * 7u + 1u);
    let round = floor(time);
    let age = time - round;
    let own = hash3(which * 131u + u32(round) * 7919u);
    let middle = looks_at(rain, rain.before.y);
    let at = wrapped(vec3f(own.x * ground.x * 5.0, 0.0, own.y * ground.y * 5.0), middle, vec3f(ground.x, 1.0, ground.y));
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
    let edge = falls(rain.whole - 0.05, 1.0, max(abs(p.x - middle.x) / ground.x, abs(p.z - middle.z) / ground.y) * 2.0);
    let light = frame.drops.rgb + lamps_on(p);
    let much = left * left * select(0.34, 0.4, is_puddle) * edge * falls(14.0, 34.0, seems_far(p)) * rain.there;
    out.colour = vec4f(light, much * (1.0 - air_before(p)));
    if water.y > 0.3 || much < 0.01 || which >= u32(SPLASHES * rain.many * frame.goes.w) {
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
