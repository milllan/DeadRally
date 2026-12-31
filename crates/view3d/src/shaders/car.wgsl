// What moves: the cars, clean and glossy in their drivers' colours or shot to pieces, the people, and
// what lies on the track.
@group(1) @binding(3) var worn: texture_2d<f32>;
@group(1) @binding(4) var worn_finish: texture_2d<f32>;

struct Corner {
    @builtin(position) place: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) way: vec3<f32>,
    @location(2) on: vec2<f32>,
    @location(3) @interpolate(flat) paint: vec4<f32>,
    @location(4) @interpolate(flat) state: vec4<f32>,
    // On the car itself.
    @location(5) own: vec3<f32>,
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
    // How much of the light it is in, how bright its lamps are, how damaged it is (4 is burnt out), and
    // whether there are pictures of that.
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
    out.own = at;
    return out;
}

// What the car's body mirrors: the sky, bright overhead, and the ground.
fn mirrored(way: vec3f) -> vec3f {
    let up = vec3f(way.x, abs(way.y), way.z);
    let sky = sky_at(up) + frame.above.rgb * (0.35 + 0.9 * smoothstep(0.0, 0.8, way.y));
    return mix(frame.beyond.rgb * 0.6 * frame.ground.rgb, sky, smoothstep(-0.12, 0.12, way.y));
}

// Hills and hollows, one to a metre or so, from 0 to 1.
fn uneven(p: vec3<f32>) -> f32 {
    let a = sin(p.x * 3.1 + 1.7 * sin(p.z * 2.3 + 0.6)) * sin(p.z * 3.7 + 1.3 * sin(p.y * 4.1));
    let b = sin(p.x * 8.3 + 2.0 * sin(p.y * 7.1)) * sin(p.z * 9.1 + p.y * 6.0);
    return clamp(0.5 + 0.36 * a + 0.2 * b, 0.0, 1.0);
}

@fragment
fn pixel(in: Corner, @builtin(front_facing) front: bool) -> Pixel {
    var own = textureSample(first, soft, in.on);
    var finish = textureSample(second, soft, in.on);
    let damage = in.state.z;
    let own_worn = textureSample(worn, soft, in.on);
    let finish_worn = textureSample(worn_finish, soft, in.on);
    if in.state.w > 0.5 && damage > 0.5 {
        let shows = clamp((finish_worn.r - (1.0 - min(damage, 3.0) / 3.0)) * 6.0, 0.0, 1.0);
        own = mix(own, own_worn, shows);
        finish = vec4<f32>(finish.r, mix(finish.gb, finish_worn.gb, shows), 1.0);
    }
    if in.state.w < 0.5 && damage > 0.5 {
        // Soot, more of it at each step and at the front first; a wreck has nothing else.
        let much = damage * 0.17 + 0.1 * clamp(in.own.x * 0.5, -1.0, 1.0);
        let soot = select(smoothstep(1.02 - much, 1.12 - much, uneven(in.own) + 0.42), 0.95, damage > 3.5);
        own = mix(own, vec4<f32>(0.012, 0.010, 0.009, 0.0), soot * 0.9);
        finish = vec4<f32>(finish.r * (1.0 - soot), mix(finish.g, 0.9, soot), finish.b * (1.0 - soot), 1.0);
    }
    let rough = clamp(finish.g, 0.08, 1.0);
    let metal = finish.b;
    let base = mix(own.rgb, in.paint.rgb, own.a);

    let way = normalize(in.way) * select(-1.0, 1.0, front);
    let to_eye = normalize(frame.eye.xyz - in.at);
    let half_way = normalize(to_eye + frame.sun.xyz);

    // The painted shadow it stands in takes the sun's light, and some of the sky's.
    let sun = frame.key.rgb * max(dot(way, frame.sun.xyz), 0.0);
    let around = light_at(in.at, way) - sun;
    let light = around * mix(0.75, 1.0, in.state.x) + sun * in.state.x;
    let shine = mix(220.0, 6.0, sqrt(rough));
    let spark = pow(max(dot(way, half_way), 0.0), shine) * (1.0 - rough) * 1.6 * in.state.x;
    let edge = pow(1.0 - max(dot(way, to_eye), 0.0), 5.0);
    let gives_back = mix(vec3f(0.04 + 0.5 * edge) * (1.0 - rough), base, metal);
    let around_it = mirrored(reflect(-to_eye, way)) * mix(0.6, 1.0, in.state.x);

    var colour = base * (1.0 - metal) * light;
    colour += gives_back * around_it + frame.key.rgb * spark;
    colour += own.rgb * (finish.r * in.state.y);

    var out: Pixel;
    out.colour = vec4f(unbanded(through_air(colour, in.at), in.place.xy), 1.0);
    out.samples = samples(in.paint.a, in.place);
    return out;
}
