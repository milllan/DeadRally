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

// What the car's body mirrors from `at`: a sky as bright as its light, and the ground.
fn mirrored(way: vec3<f32>, at: vec3<f32>) -> vec3<f32> {
    let sky = sky_at(way) + frame.above.rgb * mix(0.6, 1.5, smoothstep(0.0, 0.8, way.y));
    let around = at + vec3<f32>(way.x, 0.0, way.z) * 3.0;
    let ground = frame.beyond.rgb * frame.ground.rgb * 0.6;
    return mix(ground, sky, smoothstep(-0.12, 0.12, way.y)) + painted_lamps(around) * 0.5;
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
    let around = mix(frame.below.rgb, frame.above.rgb, way.y * 0.5 + 0.5) * mix(0.75, 1.0, in.state.x);
    let lamps = painted_lamps(in.at) * (0.65 + 0.65 * way.y) + lamps_on(in.at);
    let shine = mix(220.0, 6.0, sqrt(rough));
    let spark = pow(max(dot(way, half_way), 0.0), shine) * (1.0 - rough) * 1.6 * in.state.x;
    let edge = pow(1.0 - max(dot(way, to_eye), 0.0), 5.0);
    let gives_back = mix(vec3<f32>(0.04 + 0.5 * edge) * (1.0 - rough), base, metal);
    let around_it = mirrored(reflect(-to_eye, way), in.at) * mix(0.6, 1.0, in.state.x);

    var colour = base * (1.0 - metal) * (around + frame.key.rgb * sun + lamps);
    colour += gives_back * around_it + frame.key.rgb * spark;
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
