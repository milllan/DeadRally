// The frame's view, which every shader gets.
struct Frame {
    // From the world to the picture.
    seen: mat4x4<f32>,
    // Where the camera is, and the middle of the player's car; each with a 1.
    eye: vec4<f32>,
    // With how near the line to it something is in its way.
    car: vec4<f32>,
    // The road before it, which nothing is to be in the way of either.
    before: vec4<f32>,
    // The way to the light.
    sun: vec4<f32>,
    // The colour far away, and what the ground comes to past the track.
    far: vec4<f32>,
    beyond: vec4<f32>,
    // The track's size in metres.
    track: vec4<f32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(1) @binding(0) var first: texture_2d<f32>;
@group(1) @binding(1) var second: texture_2d<f32>;
@group(1) @binding(2) var soft: sampler;

// From where on the air is seen, in metres from the camera, and where nothing else is.
const AIR: vec2<f32> = vec2<f32>(60.0, 320.0);
// How much is left of what is in the way: one of a pixel's four samples.
const LEFT: f32 = 0.25;

fn through_air(colour: vec3<f32>, at: vec3<f32>) -> vec3<f32> {
    let part = smoothstep(AIR.x, AIR.y, distance(at, frame.eye.xyz));
    return mix(colour, frame.far.rgb, part);
}

// How far `at` is from the line between the camera and `to`; far past its end.
fn beside(at: vec3<f32>, to: vec3<f32>) -> f32 {
    let line = to - frame.eye.xyz;
    let along = dot(at - frame.eye.xyz, line) / dot(line, line);
    return select(distance(at, frame.eye.xyz + line * max(along, 0.0)), 1000.0, along > 0.95);
}

// How much shows of what is at `at`: less where it hides the player's car or the road before it.
fn out_of_the_way(at: vec3<f32>) -> f32 {
    let way = frame.car.w;
    if way <= 0.0 {
        return 1.0;
    }
    let off = min(beside(at, frame.car.xyz), beside(at, frame.before.xyz));
    return mix(LEFT, 1.0, smoothstep(way * 0.35, way * 1.1, off));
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
