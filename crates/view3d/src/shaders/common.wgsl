// What the shaders of the world and of all in it share: the pictures of the track and of the light on
// it, the air and the light. Every pipeline has these as its group 0 (`frame.rs`).

// The light that fires, shots and the cars' lamps throw, from above.
@group(0) @binding(1) var lamps: texture_2d<f32>;
@group(0) @binding(2) var lamps_soft: sampler;
// The track's ground as it is now, with its smaller copies down to a pixel a tile; its alpha is 1 less
// how much of it has changed since the start.
@group(0) @binding(3) var ground_picture: texture_2d<f32>;
// Of the ground as it was at the start: the sides of its lines, the light of its painted lamps, and its
// colour without light, with an alpha of 0 where there is no ground (`looks/maps.rs`).
@group(0) @binding(4) var ground_edges: texture_2d<f32>;
@group(0) @binding(5) var ground_lamps: texture_2d<f32>;
@group(0) @binding(6) var ground_land: texture_2d<f32>;
// One tiling grain for everything, in three layers (`looks/noise.rs`).
@group(0) @binding(7) var grain: texture_2d_array<f32>;
// What is in each cell of the houses' walls (`looks/facades.rs`).
@group(0) @binding(8) var wall_cells: texture_2d<u32>;
// How deep the water stands on the track, from 0.5 on a puddle; and where walls are.
@group(0) @binding(9) var water: texture_2d<f32>;
// Stops at a picture's sides, sharp at a slant; and goes on and on.
@group(0) @binding(10) var held: sampler;
@group(0) @binding(11) var again: sampler;
// The ground as it was at the start without the original's speckles, and how many of them there were.
@group(0) @binding(12) var ground_clean: texture_2d<f32>;
// Where the race has painted pictures into the ground, craters and mines: 1 there, in squares of four of the
// ground's pixels to a side.
@group(0) @binding(13) var ground_pictured: texture_2d<f32>;

// How much the eye is one that looks down from far off (`Seen::round`).
fn is_far_off() -> f32 {
    return clamp(frame.before.w / 40.0, 0.0, 1.0);
}

// How far off a place seems: less than it is for an eye that is far off.
fn seems_far(at: vec3f) -> f32 {
    return max(distance(at, frame.eye.xyz) - frame.before.w, 0.0);
}

fn bright(c: vec3f) -> f32 {
    return dot(c, vec3f(0.2126, 0.7152, 0.0722));
}

fn chance(at: vec2f) -> f32 {
    let p = fract(at * vec2f(0.1031, 0.1030));
    let q = p + dot(p, p.yx + 33.33);
    return fract((q.x + q.y) * q.x);
}

// The sky without clouds the way `to`, of length 1: the air's own colour too, so that what is far off
// fades into the horizon behind it.
fn sky_at(to: vec3f) -> vec3f {
    let low = 1.0 - clamp(to.y, 0.0, 1.0);
    let near = low * low;
    var c = mix(frame.zenith.rgb, frame.far.rgb, near * near * low);
    let wide = pow(max(dot(to, frame.towards.xyz), 0.0), frame.glow.w);
    // The same with a power twelve times as high.
    let four = wide * wide * wide * wide;
    c += frame.glow.rgb * ((wide * 0.55 + four * four * four * 0.5) * near);
    return c;
}

// How much of what is seen at a place is the air before it.
fn air_before(at: vec3f) -> f32 {
    // Near by it is clear: from above the track has the original's own depth of colour.
    let far = seems_far(at) - 14.0;
    if far <= 0.0 {
        return 0.0;
    }
    let thick = far * frame.sun.w * 1.15;
    // Thinner higher up.
    let high = exp(-max(at.y, 0.0) * 0.018);
    return 1.0 - exp(-thick * sqrt(thick) * high);
}

// `colour` as it is seen through that.
fn through_air(colour: vec3f, at: vec3f) -> vec3f {
    // None in what is as from above: a fiftieth of it is seen on a black road.
    let much = air_before(at) * (1.0 - frame.air.w);
    // So little is not seen, and that is most of a picture from a high camera.
    if much < 0.006 {
        return colour;
    }
    let to = at - frame.eye.xyz;
    let way = normalize(vec3f(to.x, max(to.y, 0.0) * 0.5, to.z));
    return mix(colour, sky_at(way), much - 0.006);
}

// The light of the lamps that stand on the track, painted into its ground.
fn painted_lamps(at: vec3f) -> vec3f {
    let past = length(max(max(-at.xz, at.xz - frame.track.xy), vec2f(0.0)));
    let light = textureSampleLevel(ground_lamps, held, at.xz / frame.track.xy * frame.share.xy, 1.0).rgb;
    return light * light * exp(-past * 0.5 - max(at.y, 0.0) * 0.30) * frame.above.w;
}

// The light that fires, shots and the cars' lamps throw on the road at a place: it comes from near the
// ground, so it goes out up a wall.
fn lamps_at(at: vec3f) -> vec3f {
    let on = (at.xz - frame.lit.xy) * frame.lit.z;
    let side = min(min(on.x, on.y), min(1.0 - on.x, 1.0 - on.y));
    if side <= 0.0 {
        return vec3f(0.0);
    }
    let up = clamp(1.0 - at.y * 0.16, 0.0, 1.0);
    return textureSampleLevel(lamps, lamps_soft, on, 0.0).rgb * smoothstep(0.0, 0.04, side) * up * up;
}

// The same on what is paler than a road: the lamps are as strong as one needs that swallows most of
// their light.
fn lamps_on(at: vec3f) -> vec3f {
    return lamps_at(at) * 0.3;
}

// The sky's light on a surface that looks this way, and that of the sun or the moon.
fn light_on(normal: vec3f) -> vec3f {
    let sky = mix(frame.below.rgb, frame.above.rgb, normal.y * 0.5 + 0.5);
    return sky + frame.key.rgb * max(dot(normal, frame.sun.xyz), 0.0);
}

// `light` on what has the original's own colours, by how much the picture has those: they have the original's
// light in them already, so what faces away from this one is darker by only half as much.
fn light_as_painted(light: vec3f) -> vec3f {
    return mix(light, light * 0.5 + bright(frame.above.rgb + frame.key.rgb * 0.5), frame.air.w);
}

// All the light on a thing at a place that looks this way.
fn light_at(at: vec3f, normal: vec3f) -> vec3f {
    return light_on(normal) + painted_lamps(at) * (0.65 + 0.65 * normal.y) + lamps_on(at);
}

// The original's colours are made for an eye high above, and very dark; seen from the street they are
// lifted, the darkest most, and keep their hue.
fn lifted(c: vec3f, much: f32) -> vec3f {
    let l = bright(c);
    let to = pow(l + 0.0025, 0.60) * 0.46;
    // What is nearly black has hardly a hue: it takes some of the place's own.
    let place = frame.beyond.rgb / max(bright(frame.beyond.rgb), 1e-4);
    let hue = mix(mix(place, vec3f(1.0), 0.55), c / max(l, 1e-5), l / (l + 0.0075));
    return mix(c, hue * to, much);
}

// What is grained the same on all sides: the grain laid on along the axis it faces most.
fn all_round(at: vec3f, normal: vec3f, scale: f32, layer: i32) -> vec4f {
    let n = abs(normal);
    var p = at.xz;
    if n.x > n.y && n.x > n.z { p = at.zy; } else if n.z > n.y { p = at.xy; }
    // By the distance alone, for the axis may change from pixel to pixel.
    let far = distance(at, frame.eye.xyz);
    let size = far * frame.ahead.w * scale * 1024.0;
    return textureSampleLevel(grain, again, p * scale, layer, max(log2(size) + 0.3, 0.0));
}

// How bright a stone is at a place, which has `grime` on it.
fn rocky(at: vec3f, normal: vec3f, grime: vec4f) -> f32 {
    let large = all_round(at, normal, 0.045, 0);
    let small = all_round(at, normal, 0.33, 0);
    // Layers that lie nearly level, bent by the clouds.
    let level = at.y * 0.9 + (large.a - 0.5) * 3.2;
    let layer = textureSampleLevel(grain, again, vec2f(level * 0.11, 0.37), 0, 3.0).a;
    let ledge = smoothstep(0.42, 0.50, fract(level * 0.55)) * (1.0 - smoothstep(0.55, 1.0, fract(level * 0.55)));
    var c = 0.62 + 0.55 * large.a + (small.g - 0.5) * 0.95 + (grime.g - 0.5) * 1.35 + (large.g - 0.5) * 0.7;
    c *= mix(1.0, 0.74 + 0.60 * layer + 0.22 * ledge, 1.0 - abs(normal.y) * 0.7);
    c *= 1.0 - 0.55 * (1.0 - grime.b) - 0.35 * (1.0 - large.b);
    return c;
}

// How deep the water stands at a place: from 0.5 on it is a puddle, 0 on a dry road. And whether it is
// a wall.
fn water_at(at: vec3f) -> vec2f {
    return textureSampleLevel(water, lamps_soft, at.xz / frame.track.xy, 0.0).rg;
}

// How much is left of what is in the way of seeing the player's car: one of a pixel's four samples.
const LEFT: f32 = 0.25;

// How far a place, `off` the eye, is from the line between that and `to`, in lengths of the last of `to` and
// squared; far past its end.
fn beside(off: vec3f, to: vec4f) -> f32 {
    let line = to.xyz - frame.eye.xyz;
    let long = dot(line, line);
    let along = dot(off, line) / long;
    let aside = off - line * max(along, 0.0);
    // As near to its end as if the eye were as near by as it counts.
    let end = 1.0 - 0.05 * (1.0 - frame.before.w / sqrt(long));
    return select(dot(aside, aside) / (to.w * to.w), 1e6, along > end);
}

// The place between the player's car and the road before it whose line from the eye is the nearest to a place
// `off` that: from far off the road goes across the picture, and not up it, and all of it there is to be seen.
fn between_them(off: vec3f) -> vec3f {
    let line = frame.car.xyz - frame.eye.xyz;
    let part = dot(off, line) / dot(line, line);
    let whole = frame.before.xyz - frame.car.xyz;
    let goes = (whole - line * (dot(whole, line) / dot(line, line))) * part;
    let along = dot(off - line * part, goes) / max(dot(goes, goes), 1e-6);
    return frame.car.xyz + whole * clamp(along, 0.0, 1.0);
}

// How much shows of what is at `at`: less where it hides the player's car, the road before it, or
// another car or a mine near by. Round the line to each nothing is to be within so many metres.
fn out_of_the_way(at: vec3f) -> f32 {
    let way = frame.car.w;
    if way <= 0.0 {
        return 1.0;
    }
    let off = at - frame.eye.xyz;
    var nearest = min(beside(off, frame.car), beside(off, vec4f(frame.before.xyz, way)));
    if is_far_off() > 0.0 {
        nearest = min(nearest, beside(off, vec4f(between_them(off), way * is_far_off())));
    }
    for (var k = 0; k < 4; k++) {
        let other = frame.others[k];
        if other.w <= 0.0 {
            break;
        }
        nearest = min(nearest, beside(off, other));
    }
    return mix(LEFT, 1.0, smoothstep(0.35, 1.1, sqrt(nearest)));
}

// The samples of a pixel that are covered by what shows so much. Two walls one behind the other cover
// the same ones, so as much shows behind both as behind one. What lies between two numbers of samples
// is spread over four pixels.
fn samples(shows: f32, at: vec4f) -> u32 {
    let place = vec2u(at.xy) % 2u;
    let turn = f32((place.x * 2u + place.y * 3u) % 4u);
    let count = u32(clamp(shows * 4.0 + (turn + 0.5) * 0.25, 0.0, 4.0));
    return (1u << count) - 1u;
}

// A pixel's colour from its light. What is brighter than white keeps its hue; and less than half a step
// of a colour's 256 goes to and fro, or a dark sky would be in bands.
fn unbanded(light: vec3f, pixel: vec2f) -> vec3f {
    let most = max(light.r, max(light.g, light.b));
    var c = light;
    // From here on it gets brighter by less and less; the white lines seen from above stay white.
    let bends = mix(0.42, 0.85, frame.air.w);
    if most > bends {
        c *= (1.0 - (1.0 - bends) * exp((bends - most) / (0.95 / 0.58 * (1.0 - bends)))) / most;
    }
    let n = fract(52.9829189 * fract(dot(pixel, vec2f(0.06711056, 0.00583715)))) - 0.5;
    return max(c + n * (sqrt(c) * 0.0075 + 0.0002), vec3f(0.0));
}
