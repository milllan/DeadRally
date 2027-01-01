// A picture laid on the screen as SDL lays one: its bytes as they are, not the light they stand for.

@group(0) @binding(0) var sheet: texture_2d<f32>;
@group(0) @binding(1) var hard: sampler;
@group(0) @binding(2) var soft: sampler;

struct Lay {
    // Its left and upper side, width and height in the screen's pixels.
    @location(0) at: vec4f,
    // The screen's width and height, how much of the light shows and how much of it is there.
    @location(1) on: vec4f,
    // Whether it is mixed between its pixels.
    @location(2) soft: f32,
}

struct Corner {
    @builtin(position) at: vec4f,
    @location(0) place: vec2f,
    @location(1) @interpolate(flat) much: vec3f,
}

@vertex
fn corner(@builtin(vertex_index) which: u32, lay: Lay) -> Corner {
    let place = vec2f(f32(which & 1u), f32(which >> 1u));
    let at = (lay.at.xy + place * lay.at.zw) / lay.on.xy;
    return Corner(vec4f(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0), place, vec3f(lay.on.zw, lay.soft));
}

@fragment
fn laid(in: Corner) -> @location(0) vec4f {
    var pixel: vec4f;
    if in.much.z > 0.5 {
        pixel = textureSampleLevel(sheet, soft, in.place, 0.0);
    } else {
        pixel = textureSampleLevel(sheet, hard, in.place, 0.0);
    }
    return vec4f(pixel.rgb * in.much.x, pixel.a * in.much.y);
}
