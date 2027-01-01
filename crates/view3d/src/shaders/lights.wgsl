// The picture of the effects' light, from above: every light adds to it.

struct Lit {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) colour: vec4f,
};

@vertex
fn corner(@location(0) place: vec4f, @location(1) colour: vec4f) -> Lit {
    let uv = (place.xy - frame.lit.xy) * frame.lit.z;
    var out: Lit;
    out.at = vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    out.uv = place.zw;
    out.colour = colour;
    return out;
}

// All round: none at its end.
fn round_light(uv: vec2f) -> f32 {
    let left = max(1.0 - dot(uv, uv), 0.0);
    return left * left;
}

// A car's two lamps: `aside` of the cone and `gone` of the way.
fn beam_light(aside: f32, gone: f32) -> f32 {
    let off = vec2f(aside - 0.28, aside + 0.28) / 0.66;
    let two = max(1.0 - off * off, vec2f(0.0));
    let there = dot(two, two);
    let left = 1.0 - gone;
    return there * 0.8 * left * (0.3 + 0.7 * left) * smoothstep(0.0, 0.07, gone);
}

@fragment
fn pixel(in: Lit) -> @location(0) vec4f {
    let much = select(round_light(in.uv), beam_light(in.uv.x, in.uv.y), in.colour.w > 0.5);
    return vec4f(in.colour.rgb * much, 0.0);
}
