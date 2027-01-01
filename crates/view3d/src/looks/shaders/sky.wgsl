// The sky, behind everything: one triangle over the whole picture at the far end, drawn last.

struct Corner {
    @builtin(position) at: vec4f,
    @location(0) way: vec3f,
}

@vertex
fn corner(@builtin(vertex_index) n: u32) -> Corner {
    let at = vec2f(f32((n << 1u) & 2u), f32(n & 2u)) * 2.0 - 1.0;
    var out: Corner;
    out.at = vec4f(at, 1.0, 1.0);
    out.way = frame.ahead.xyz + frame.right.xyz * (frame.right.w * at.x) + frame.up.xyz * (frame.up.w * at.y);
    return out;
}

// How high the roofs or the ridge are the way `turn` (0 to 1 round) looks, as the tangent of the
// angle, `row` 0 far and 1 nearer; and a number for each house.
fn skyline(turn: f32, row: f32) -> vec2f {
    let place = frame.track.z;
    if place < 1.5 {
        let count = 150.0 - row * 46.0;
        let x = turn * count;
        let house = floor(x);
        let n = chance(vec2f(house, row * 17.0 + 3.0));
        let hill = 0.5 + 0.5 * sin(turn * 25.13 + row * 2.0) * sin(turn * 56.5 + 1.0);
        var high = (0.035 + 0.085 * n * n) * (0.45 + 0.9 * hill) * (1.0 - 0.35 * row);
        // A few have a mast or a chimney.
        let in_it = fract(x);
        if n > 0.72 { high += 0.022 * step(abs(in_it - 0.5), 0.045); }
        if n < 0.2 { high += 0.010 * step(0.55, in_it); }
        return vec2f(high, n + house);
    }
    let a = textureSampleLevel(grain, again, vec2f(turn * 2.0, 0.13 + row * 0.31), 0, 2.0).a;
    let b = textureSampleLevel(grain, again, vec2f(turn * 9.0, 0.57 + row * 0.17), 0, 1.0).a;
    var high = (a - 0.32) * 0.16 + (b - 0.5) * 0.035;
    if place > 2.5 && place < 3.5 {
        // Mesas: flat on top, steep at the sides.
        high = mix(0.010, 0.066, smoothstep(0.55, 0.60, a)) + (b - 0.5) * 0.006;
    }
    if place > 3.5 { high = high * 0.6 + 0.02 + (b - 0.5) * 0.03; }
    return vec2f(high * (1.0 - 0.3 * row), 0.0);
}

fn clouds(to: vec3f) -> vec2f {
    let plane = to.xz / (max(to.y, 0.0) + 0.16);
    let drift = frame.eye.w * vec2f(0.0011, 0.0007);
    let large = textureSampleLevel(grain, again, plane * 0.062 + drift, 0, 0.0).a;
    let small = textureSampleLevel(grain, again, plane * 0.21 + drift * 2.3 + large * 0.08, 0, 0.0).a;
    let n = large * 0.68 + small * 0.32;
    let cover = frame.below.w;
    return vec2f(smoothstep(0.62 - 0.36 * cover, 0.86 - 0.30 * cover, n), n);
}

fn bolt(to: vec3f, turn: f32) -> f32 {
    // Down one side of the sky, bent by the grain; another place with each flash, of which there is one in
    // 18.48 seconds (`race/hd/weather/lightning.rs`).
    let where_it = fract(floor(frame.eye.w / 18.48) * 0.381 + 0.62);
    let bend = textureSampleLevel(grain, again, vec2f(0.3, to.y * 0.35 + where_it), 0, 0.0).a - 0.5;
    let fine = textureSampleLevel(grain, again, vec2f(0.7, to.y * 1.7 + where_it), 0, 0.0).a - 0.5;
    let off = abs(fract(turn - where_it + 0.5 - bend * 0.09 - fine * 0.022) - 0.5);
    let on = (1.0 - smoothstep(0.5, 0.62, to.y));
    return ((1.0 - smoothstep(0.0003, 0.0011, off)) * 5.0 + (1.0 - smoothstep(0.0, 0.05, off)) * 0.16) * on;
}

fn sky_look(way: vec3f, pixel: vec2f) -> vec3f {
    let to = normalize(way);
    var c = sky_at(to);
    let night = frame.zenith.w;
    if to.y > 0.0 {
        if frame.key.w > 0.0 {
            let grid = to.xz / (to.y + 0.35) * 90.0;
            let cell = floor(grid);
            let n = chance(cell);
            let off = length(fract(grid) - 0.5);
            c += vec3f(0.5, 0.58, 0.7) * step(0.975, n) * (1.0 - smoothstep(0.02, 0.22, off)) * fract(n * 311.0) * 0.5 * smoothstep(0.06, 0.4, to.y);
        }
        let cloud = clouds(to);
        // Thick clouds are dark below, their edges take the light that is left.
        let edge = cloud.x * (1.0 - cloud.x) * 4.0;
        let there = pow(max(dot(to, frame.towards.xyz), 0.0), 3.0);
        let body = mix(c * 0.62, frame.zenith.rgb * 1.5 + frame.far.rgb * 0.18, 0.55) * (0.75 + 0.7 * cloud.y);
        let rim = c * 0.35 + frame.glow.rgb * (0.08 + 0.55 * there);
        c = mix(c, body, cloud.x * 0.88 * smoothstep(0.0, 0.10, to.y)) + rim * edge * 0.55 * smoothstep(0.02, 0.2, to.y);
        if frame.towards.w > 0.0 {
            let lit = frame.towards.w * (0.25 + 0.9 * smoothstep(0.35, 0.75, cloud.y));
            c += vec3f(0.20, 0.23, 0.33) * lit * 0.6;
        }
    }
    let turn = atan2(to.z, to.x) / 6.2831853 + 0.5;
    if frame.towards.w > 0.25 { c += vec3f(0.8, 0.9, 1.2) * bolt(to, turn) * frame.towards.w; }
    // Two rows of what stands far off, each darker than the one behind it.
    let up = to.y / max(length(to.xz), 1e-4);
    // Asked for outside the branch: at its edge the chip would make it up, and there would be a line of dots
    // across the sky.
    let soft = fwidth(up);
    if up < 0.2 {
        let hazy = sky_at(vec3f(to.x, 0.0, to.z) / max(length(to.xz), 1e-4));
        for (var row = 0.0; row < 2.0; row += 1.0) {
            let line = skyline(turn, row);
            let inside = 1.0 - smoothstep(line.x - soft, line.x + soft, up);
            // As deep in the air as what stands there would be: past the last houses round the track.
            let thick = (300.0 - 90.0 * row) * frame.sun.w;
            let seen = exp(-thick * sqrt(thick));
            var body = mix(hazy, hazy * 0.25, seen);
            if frame.track.z < 1.5 && night > 0.1 {
                let grid = vec2f(turn * (1500.0 - 300.0 * row), up * 330.0);
                let lit = step(0.86, chance(floor(grid) + line.y * 13.0));
                let pane = step(0.25, fract(grid.x)) * step(0.4, fract(grid.y));
                let small = 1.0 - smoothstep(0.35, 1.2, soft * 330.0);
                body += vec3f(0.36, 0.23, 0.10) * lit * mix(0.35, pane, small) * night * min(seen * 2.2, 0.34);
            }
            c = mix(c, body, inside);
        }
    }
    return unbanded(c, pixel);
}

@fragment
fn pixel(in: Corner) -> @location(0) vec4f {
    return vec4f(sky_look(in.way, in.at.xy), 1.0);
}
