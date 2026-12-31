@group(0) @binding(1) var lamps: texture_2d<f32>;
@group(0) @binding(2) var lamps_soft: sampler;

// From where on the air is seen, in metres from the camera, and where nothing else is.
const AIR: vec2<f32> = vec2<f32>(60.0, 320.0);
// How far from the line between the camera and the car something is in the way, and how much of it is
// left then: one of a pixel's four samples.
const WAY: f32 = 1.5;
const LEFT: f32 = 0.25;

fn air_before(at: vec3<f32>) -> f32 {
    return smoothstep(AIR.x, AIR.y, distance(at, frame.eye.xyz));
}

fn through_air(colour: vec3<f32>, at: vec3<f32>) -> vec3<f32> {
    return mix(colour, frame.far.rgb, air_before(at));
}

// The light that fires, shots and lamps throw on the road at a place: it comes from near the ground,
// so it goes out up a wall.
fn thrown_at(at: vec3<f32>) -> vec3<f32> {
    let on = (at.xz - frame.lit.xy) * frame.lit.z;
    let side = min(min(on.x, on.y), min(1.0 - on.x, 1.0 - on.y));
    let up = clamp(1.0 - at.y * 0.16, 0.0, 1.0);
    return textureSampleLevel(lamps, lamps_soft, on, 0.0).rgb * smoothstep(0.0, 0.04, side) * up * up;
}

// The same on what is paler than a road: the lamps are as strong as one needs that swallows most of
// their light.
fn thrown_on(at: vec3<f32>) -> vec3<f32> {
    return thrown_at(at) * 0.3;
}

// How much shows of what is at `at`: less where it hides the player's car.
fn out_of_the_way(at: vec3<f32>) -> f32 {
    let line = frame.car.xyz - frame.eye.xyz;
    let along = dot(at - frame.eye.xyz, line) / dot(line, line);
    let beside = distance(at, frame.eye.xyz + line * along);
    if along > 0.95 {
        return 1.0;
    }
    return mix(LEFT, 1.0, smoothstep(WAY - 0.2, WAY + 0.2, beside));
}

// The samples of a pixel that are covered by what shows so much. Two walls one behind the other cover
// the same ones, so as much shows behind both as behind one. What lies between two numbers of samples
// is spread over four pixels.
fn samples(shows: f32, at: vec4<f32>) -> u32 {
    let place = vec2<u32>(at.xy) % 2u;
    let turn = f32((place.x * 2u + place.y * 3u) % 4u);
    let count = u32(clamp(shows * 4.0 + (turn + 0.5) * 0.25, 0.0, 4.0));
    return (1u << count) - 1u;
}
