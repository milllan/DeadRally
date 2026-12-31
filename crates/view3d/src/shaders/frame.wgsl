// The frame's view, which every shader gets.
struct Frame {
    // From the world to the picture.
    seen: mat4x4<f32>,
    // Where the camera is, and the middle of the player's car; each with a 1.
    eye: vec4<f32>,
    car: vec4<f32>,
    // The way to the light.
    sun: vec4<f32>,
    // The colour far away, and what the ground comes to past the track.
    far: vec4<f32>,
    beyond: vec4<f32>,
    // The track's size in metres.
    track: vec4<f32>,
    // The camera's right and up, and the light on everything.
    right: vec4<f32>,
    up: vec4<f32>,
    air: vec4<f32>,
    // The effects' light from above: its first corner on the ground, and one through its side.
    lit: vec4<f32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
