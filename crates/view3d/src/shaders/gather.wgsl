// Each pixel's samples come together into one colour, and that into bytes the processor reads, in one
// go: to resolve the picture and then to copy it out took the chip twice as long.

// The texture is sRGB, so that what is read from it is light.
@group(0) @binding(0) var samples: texture_multisampled_2d<f32>;
@group(0) @binding(1) var<storage, read_write> bytes: array<u32>;
// The first column that is wanted, how many there are, and the rows.
@group(0) @binding(2) var<uniform> wanted: vec4u;

// Into a buffer it is not made sRGB by itself.
fn encoded(l: vec3f) -> vec3f {
    return select(1.055 * pow(l, vec3f(1.0 / 2.4)) - 0.055, l * 12.92, l <= vec3f(0.0031308));
}

@compute @workgroup_size(16, 4)
fn gather(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= wanted.y || id.y >= wanted.z {
        return;
    }
    let at = vec2u(wanted.x + id.x, id.y);
    var light = vec3f(0.0);
    for (var sample = 0; sample < 4; sample++) {
        light += textureLoad(samples, at, sample).rgb;
    }
    bytes[id.y * wanted.y + id.x] = pack4x8unorm(vec4f(encoded(light * 0.25), 1.0));
}
