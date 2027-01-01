// The lamps that stand on the track: the glow round each, and its streak on a wet road. Light that is
// added to what is there.

struct Lamp { @location(0) at: vec4f, @location(1) colour: vec4f }   // place, how wide; colour

struct Corner {
    @builtin(position) at: vec4f,
    @location(0) off: vec2f,
    @location(1) @interpolate(flat) colour: vec3f,
    @location(2) place: vec3f,
    @location(3) @interpolate(flat) lamp: vec3f,
}

fn square(n: u32) -> vec2f {
    return vec2f(f32(n == 1u || n == 2u || n == 4u), f32(n == 2u || n == 4u || n == 5u)) * 2.0 - 1.0;
}

// How much it rains, 0 to 1.
fn rains() -> f32 {
    return min(frame.goes.w, 1.0);
}

@vertex
fn glow_corner(@builtin(vertex_index) n: u32, lamp: Lamp) -> Corner {
    let off = square(n);
    let to = lamp.at.xyz - frame.eye.xyz;
    let far = length(to);
    // In mist a lamp has a wider ring.
    let wide = lamp.at.w * (1.0 + 0.8 * rains());
    var out: Corner;
    // A little towards the eye, so that its own lamp does not cut it.
    let middle = lamp.at.xyz - to / far * min(0.8, far * 0.5);
    out.place = middle + (frame.right.xyz * off.x + frame.up.xyz * off.y) * wide;
    out.at = frame.seen * vec4f(out.place, 1.0);
    out.off = off;
    out.lamp = lamp.at.xyz;
    let on = max(frame.zenith.w, rains() * 0.55);
    // An eye within its width would have it all over the picture; and it is cut off at once as it gets
    // behind, also where that is beside the eye.
    let before = (frame.seen * vec4f(middle, 1.0)).w;
    let near = smoothstep(0.5, 2.0, far / lamp.at.w) * smoothstep(0.5, 4.0, before);
    out.colour = lamp.colour.rgb * on * near * exp(-(far - frame.before.w) * frame.sun.w * 0.8);
    return out;
}

@fragment
fn glow(in: Corner) -> @location(0) vec4f {
    let d = length(in.off);
    let ring = max(1.0 - d, 0.0);
    let much = ring * ring * 0.16 + pow(ring, 7.0) * 0.75;
    return vec4f(in.colour * much, 0.0);
}

// A lamp mirrored in a wet road: where the road throws it to the eye, drawn out towards that.
@vertex
fn streak_corner(@builtin(vertex_index) n: u32, lamp: Lamp) -> Corner {
    let off = square(n);
    let to = lamp.at.xz - frame.eye.xz;
    let far = max(length(to), 0.1);
    let way = to / far;
    let there = far * frame.eye.y / (frame.eye.y + lamp.at.y);
    // As far off as it seems.
    let seems = far * (1.0 - frame.before.w / distance(lamp.at.xyz, frame.eye.xyz));
    let long = min(1.2 + seems * 0.13, there * 0.75);
    let wide = 0.35 + lamp.at.y * 0.07;
    let p = frame.eye.xz + way * (there + off.y * long) + vec2f(-way.y, way.x) * off.x * wide;
    var out: Corner;
    out.place = vec3f(p.x, 0.015, p.y);
    out.at = frame.seen * vec4f(out.place, 1.0);
    out.off = off;
    out.lamp = lamp.at.xyz;
    let on = max(frame.zenith.w, 0.45);
    out.colour = lamp.colour.rgb * on * frame.far.w * exp(-seems * frame.sun.w) * step(there, 120.0);
    return out;
}

@fragment
fn streak(in: Corner) -> @location(0) vec4f {
    // Broken into bars by the ripples, as a light in water is.
    let flow = vec2f(0.0, frame.eye.w * 0.11);
    let ripple = textureSample(grain, again, in.place.xz * 0.23 + flow, 1).ba - 0.5;
    let d = vec2f(in.off.x + ripple.x * 0.9, in.off.y + ripple.y * 0.25);
    let side = max(1.0 - d.x * d.x, 0.0);
    let end = max(1.0 - d.y * d.y, 0.0);
    // The car between the road and the lamp hides it.
    let to = in.lamp - in.place;
    let part = clamp(1.3 / max(to.y, 1.4), 0.0, 1.0);
    let up = in.place.xz + to.xz * part;
    let along = up - in.place.xz;
    let t = clamp(dot(frame.car.xz - in.place.xz, along) / max(dot(along, along), 1e-3), 0.0, 1.0);
    let free = smoothstep(1.0, 2.3, distance(frame.car.xz, in.place.xz + along * t));
    return vec4f(in.colour * side * side * end * end * free * 0.40 * (0.75 + 1.3 * ripple.y), 0.0);
}
