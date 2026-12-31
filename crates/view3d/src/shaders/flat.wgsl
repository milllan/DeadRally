// Pictures with clear parts, whose colours are already less by as much: the signs on the buildings,
// people, and the shadows under the cars, which have no picture.
struct Corner {
    @builtin(position) place: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) on: vec2<f32>,
    @location(2) shadow: f32,
}

@vertex
fn corner(
    @location(0) at: vec3<f32>,
    @location(1) on: vec2<f32>,
    @location(2) shadow: f32,
) -> Corner {
    var out: Corner;
    out.place = frame.seen * vec4<f32>(at, 1.0);
    out.at = at;
    out.on = on;
    out.shadow = shadow;
    return out;
}

@fragment
fn pixel(in: Corner) -> @location(0) vec4<f32> {
    let picture = textureSample(first, soft, in.on);
    // Of a shadow, `on` goes from -1 to 1 across it.
    let off = pow(pow(abs(in.on.x), 4.0) + pow(abs(in.on.y), 4.0), 0.25);
    let dark = (1.0 - smoothstep(0.35, 1.0, off)) * in.shadow;
    if in.shadow > 0.0 {
        return vec4<f32>(0.0, 0.0, 0.0, dark);
    }
    let colour = through_air(picture.rgb / max(picture.a, 0.004), in.at) * picture.a;
    // People and what lies on the track are for the driver to see, whatever they are before.
    let shows = select(out_of_the_way(in.at), 1.0, in.shadow < 0.0);
    return vec4<f32>(colour, picture.a) * shows;
}
