// The cars: clean and glossy, in their drivers' colours.
struct Corner {
    @builtin(position) place: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) way: vec3<f32>,
    @location(2) on: vec2<f32>,
    @location(3) @interpolate(flat) paint: vec4<f32>,
    @location(4) @interpolate(flat) state: vec4<f32>,
    // Along the car, ahead.
    @location(5) along: f32,
}

struct Pixel {
    @location(0) colour: vec4<f32>,
    @builtin(sample_mask) samples: u32,
}

@vertex
fn corner(
    @location(0) at: vec3<f32>,
    @location(1) way: vec3<f32>,
    @location(2) on: vec2<f32>,
    @location(3) x: vec4<f32>,
    @location(4) y: vec4<f32>,
    @location(5) z: vec4<f32>,
    @location(6) origin: vec4<f32>,
    // Its driver's colour, and how much of the car shows.
    @location(7) paint: vec4<f32>,
    // How much of the light it is in, and whether it brakes.
    @location(8) state: vec4<f32>,
) -> Corner {
    let placed = mat4x4<f32>(x, y, z, origin);
    var out: Corner;
    out.at = (placed * vec4<f32>(at, 1.0)).xyz;
    out.place = frame.seen * vec4<f32>(out.at, 1.0);
    out.way = (placed * vec4<f32>(way, 0.0)).xyz;
    out.on = on;
    out.paint = paint;
    out.state = state;
    out.along = at.x;
    return out;
}

// What the car's body mirrors: the sky, bright overhead, and the ground.
fn mirrored(way: vec3<f32>) -> vec3<f32> {
    let sky = mix(vec3<f32>(0.55, 0.60, 0.66), vec3<f32>(1.0, 1.05, 1.15), smoothstep(0.0, 0.8, way.y));
    return mix(frame.beyond.rgb * 0.6, sky, smoothstep(-0.12, 0.12, way.y));
}

@fragment
fn pixel(in: Corner, @builtin(front_facing) front: bool) -> Pixel {
    let own = textureSample(first, soft, in.on);
    let finish = textureSample(second, soft, in.on);
    let rough = clamp(finish.g, 0.08, 1.0);
    let metal = finish.b;
    let base = mix(own.rgb, in.paint.rgb, own.a);

    let way = normalize(in.way) * select(-1.0, 1.0, front);
    let to_eye = normalize(frame.eye.xyz - in.at);
    let to_sun = frame.sun.xyz;
    let half_way = normalize(to_eye + to_sun);

    let sun = max(dot(way, to_sun), 0.0) * in.state.x;
    let around = mix(0.34, 0.62, way.y * 0.5 + 0.5) * mix(0.75, 1.0, in.state.x);
    let shine = mix(220.0, 6.0, sqrt(rough));
    let spark = pow(max(dot(way, half_way), 0.0), shine) * (1.0 - rough) * 1.6 * in.state.x;
    let edge = pow(1.0 - max(dot(way, to_eye), 0.0), 5.0);
    let gives_back = mix(vec3<f32>(0.04 + 0.5 * edge) * (1.0 - rough), base, metal);
    let around_it = mirrored(reflect(-to_eye, way)) * mix(0.6, 1.0, in.state.x);

    var colour = base * (1.0 - metal) * (around + sun * 0.95);
    colour += gives_back * around_it + vec3<f32>(spark);
    // The red glass at its tail.
    let red = own.r > 0.25 && own.g < own.r * 0.35 && own.b < own.r * 0.35 && own.a < 0.5;
    if red && in.along < 0.0 {
        colour += vec3<f32>(2.2, 0.12, 0.06) * in.state.y;
    }

    var out: Pixel;
    out.colour = vec4<f32>(through_air(colour, in.at), 1.0);
    out.samples = samples(in.paint.a, in.place);
    return out;
}
