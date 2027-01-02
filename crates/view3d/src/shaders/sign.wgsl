// The pictures stuck on roofs and gates, whose colours are already less by as much as they are clear.
struct Corner {
    @builtin(position) place: vec4f,
    @location(0) at: vec3f,
    @location(1) on: vec2f,
    // 1 if it is stuck on a rock, and 0 on a roof.
    @location(2) @interpolate(flat) on_rock: f32,
}

struct Pixel {
    @location(0) colour: vec4f,
    @builtin(sample_mask) samples: u32,
}

@vertex
fn corner(@location(0) at: vec3f, @location(1) on: vec2f, @location(2) on_rock: f32) -> Corner {
    var out: Corner;
    out.place = frame.seen * vec4f(at, 1.0);
    out.at = at;
    out.on = on;
    out.on_rock = on_rock;
    return out;
}

@fragment
fn pixel(in: Corner) -> Pixel {
    let picture = textureSample(first, soft, in.on);
    let there = max(picture.a, 0.004);
    // It wears as the roof under it does.
    let grime = textureSample(grain, again, in.at.xz * 0.11, 0);
    var worn = 0.72 + 0.42 * grime.a;
    if in.on_rock > 0.5 {
        worn = 1.0;
        if frame.grains.w < 1.0 {
            worn = mix(rocky(in.at, vec3f(0.0, 1.0, 0.0), grime), 1.0, frame.grains.w);
        }
    }
    let colour = lifted(picture.rgb / there, 1.0 - frame.air.w) * worn;
    let light = colour * light_as_painted(light_at(in.at, vec3f(0.0, 1.0, 0.0)));
    var out: Pixel;
    out.colour = vec4f(unbanded(through_air(light, in.at), in.place.xy) * picture.a, picture.a);
    // Of the samples the roof has where it is in the way.
    out.samples = samples(out_of_the_way(in.at), in.place);
    return out;
}
