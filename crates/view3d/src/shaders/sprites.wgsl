// The effects' pictures (`effects/sprites.rs`). One blend for all: what is given is added, and as much of what
// is behind it hidden as the last number says; so fire, smoke and light can lie in one row from
// the furthest to the nearest.

@group(1) @binding(0) var fx_shapes: texture_2d_array<f32>;
@group(1) @binding(1) var fx_heat: texture_2d<f32>;
@group(1) @binding(2) var fx_smooth: sampler;

const ALONG = 1u;
const FLAT = 2u;
const HEAT = 0u;
const SMOKE = 1u;
const LIGHT = 2u;

struct Sprite {
    @location(0) at: vec4f,
    @location(1) along: vec4f,
    @location(2) tint: vec4f,
    @location(3) look: u32,
    // The shape times this, less that; how near the ground it fades; how much nearer it counts.
    @location(4) times: vec4f,
};

struct Seen {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
    @location(1) place: vec3f,
    @location(2) @interpolate(flat) look: u32,
    // Its colour in this light, and how much of it there is.
    @location(3) @interpolate(flat) tint: vec4f,
    @location(4) @interpolate(flat) times: vec3f,
    @location(5) @interpolate(flat) fog: f32,
};

// So far round the line from the eye to the player's car smoke is thin, in metres.
const KEEPS = 2.0;

// How much of smoke there is so near the eye, and between it and the player's car.
fn thinned(p: vec3f, half: f32) -> f32 {
    let to_car = frame.car.xyz - frame.eye.xyz;
    let start = p - frame.eye.xyz;
    let gone = dot(start, to_car) / max(dot(to_car, to_car), 1e-3);
    let off = distance(start, to_car * clamp(gone, 0.0, 1.0));
    let before = smoothstep(KEEPS * 0.35, KEEPS * 1.5 + half * 0.5, off);
    // As much before the car as if the eye were as near by as it counts.
    let share = max(seems_far(frame.car.xyz) / max(length(to_car), 1e-3), 0.05);
    let is_before = 1.0 - smoothstep(0.92, 1.04, 1.0 - (1.0 - gone) / share);
    let near = smoothstep(half + 1.2, half * 1.5 + 5.5, length(start));
    return near * mix(1.0, mix(0.4, 1.0, before), is_before);
}

@vertex
fn corner(@builtin(vertex_index) index: u32, s: Sprite) -> Seen {
    let six = array<vec2f, 6>(
        vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
        vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0),
    );
    let corner = six[index];
    let lies = (s.look >> 8u) & 3u;
    let is_of = (s.look >> 10u) & 3u;
    var p = s.at.xyz;
    var middle = p;
    if lies == ALONG {
        let side = cross(s.along.xyz, frame.eye.xyz - p);
        middle += s.along.xyz * s.along.w * 0.5;
        p += s.along.xyz * s.along.w * (corner.y * 0.5 + 0.5) + side / max(length(side), 1e-4) * corner.x * s.at.w;
    } else if lies == FLAT {
        let side = vec3f(s.along.z, 0.0, -s.along.x);
        p += s.along.xyz * s.along.w * corner.y + side * corner.x * s.at.w;
    } else {
        let sin_ = sin(s.along.x);
        let cos_ = cos(s.along.x);
        let turned = vec2f(corner.x * cos_ - corner.y * sin_, corner.x * sin_ + corner.y * cos_);
        p += (frame.right.xyz * turned.x + frame.up.xyz * turned.y) * s.at.w;

    }
    var out: Seen;
    // As deep as a place so much nearer to the eye, which is seen at the same pixel: so fire is not cut
    // by the car it burns on, nor light by what it is round.
    let far = distance(p, frame.eye.xyz);
    let nearer = select(min(s.times.w, far * 0.4), 0.0, lies == FLAT);
    out.at = frame.seen * vec4f(mix(p, frame.eye.xyz, nearer / far), 1.0);
    out.place = p;
    let across = select(corner.x, -corner.x, (s.look & 0x20000u) != 0u);
    out.uv = vec2f(across * 0.5 + 0.5, 0.5 - corner.y * 0.5);
    out.look = s.look;
    out.times = s.times.xyz;
    out.fog = air_before(middle);
    var tint = s.tint;
    if is_of == SMOKE {
        tint = vec4f(tint.rgb * (frame.air.rgb + lamps_on(middle)), tint.a);
    }
    if (s.look & 0x10000u) != 0u {
        tint.a *= thinned(middle, s.at.w);
    }
    if tint.a <= 0.012 {
        out.at = vec4f(0.0, 0.0, -1.0, 1.0);
    }
    out.tint = tint;
    return out;
}

@fragment
fn pixel(in: Seen) -> @location(0) vec4f {
    let shape = textureSample(fx_shapes, fx_smooth, in.uv, in.look & 0xffu).rg;
    var much = clamp(shape.r * in.times.x - in.times.y, 0.0, 1.0);
    let is_of = (in.look >> 10u) & 3u;
    // Soft where it meets the ground, which is flat everywhere.
    let soft = select(1.0, smoothstep(0.0, max(in.times.z, 0.001), in.place.y), in.times.z > 0.0);
    let clear = 1.0 - in.fog;
    if is_of == HEAT {
        let row = (in.look >> 12u) & 3u;
        much *= mix(0.6, 1.0, soft);
        let heat = textureSampleLevel(fx_heat, fx_smooth, vec2f(much * 0.996 + 0.002, (f32(row) + 0.5) / 3.0), 0.0);
        let there = heat.a * soft * in.tint.a * clear;
        return vec4f(heat.rgb * there, there * in.tint.x);
    }
    if is_of == SMOKE {
        let there = much * soft * in.tint.a;
        let colour = in.tint.rgb * mix(0.66, 1.22, shape.g);
        return vec4f(mix(colour, frame.far.rgb, in.fog) * there, there);
    }
    if (in.look & 0x40000u) != 0u {
        // On a wet road: whole in a puddle, broken up beside it.
        let deep = water_at(in.place).x;
        let rough = 0.5 + 0.5 * sin(in.place.x * 9.0 + 3.0 * sin(in.place.z * 7.0));
        much *= mix(0.4 + 0.3 * rough, 1.5, smoothstep(0.49, 0.54, deep));
    }
    return vec4f(in.tint.rgb * much * soft * clear, 0.0);
}
