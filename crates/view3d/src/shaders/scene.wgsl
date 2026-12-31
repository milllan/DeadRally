// The buildings, rocks and lamps, in the original's colours.
struct Corner {
    @builtin(position) place: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) colour: vec3<f32>,
}

struct Pixel {
    @location(0) colour: vec4<f32>,
    @builtin(sample_mask) samples: u32,
}

@vertex
fn corner(@location(0) at: vec3<f32>, @location(1) colour: vec3<f32>) -> Corner {
    var out: Corner;
    out.place = frame.seen * vec4<f32>(at, 1.0);
    out.at = at;
    out.colour = colour;
    return out;
}

// The foot of a wall is darker than its top: seen from the side it would else have no height.
const FOOT: f32 = 0.55;
const HIGH: f32 = 9.0;

@fragment
fn pixel(in: Corner) -> Pixel {
    let light = mix(FOOT, 1.05, smoothstep(0.0, HIGH, in.at.y));
    var out: Pixel;
    out.colour = vec4<f32>(through_air(in.colour * (light + thrown_on(in.at)), in.at), 1.0);
    out.samples = samples(out_of_the_way(in.at), in.place);
    return out;
}
