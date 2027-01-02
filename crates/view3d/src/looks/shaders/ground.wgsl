// The ground: the track's own picture, its darkest parts lifted, with a grain of its own close up,
// and going on past the picture's sides.

struct Corner {
    @builtin(position) at: vec4f,
    @location(0) place: vec3f,
}

@vertex
fn corner(@builtin(vertex_index) n: u32) -> Corner {
    // A square round the eye, as far as anything is seen.
    let side = vec2f(f32(n == 1u || n == 2u || n == 4u), f32(n == 2u || n == 4u || n == 5u)) * 2.0 - 1.0;
    let at = frame.eye.xz + side * 700.0;
    var out: Corner;
    out.place = vec3f(at.x, 0.0, at.y);
    out.at = frame.seen * vec4f(out.place, 1.0);
    return out;
}

// What the ground's picture has at a place: its colour, how much of a line's paint that is, and how
// speckled the original has it there.
struct Painted { colour: vec3f, paint: f32, speckled: f32 }

// The ground's pixels to a metre each way (`maths.rs`).
const PIXELS = vec2f(27.0, 22.5);
// A mark of the race is seen no finer than so many of the picture's pixels, for its shape and for how dark it
// is; it is eight of them wide.
const SOFT: f32 = 3.0;
const WIDE: f32 = 7.0;

// How many times as bright a place is for its pattern (`clean.rs`).
fn patterned(there: f32) -> f32 {
    let root = there * 255.0 / 128.0;
    return mix(1.0, root * root, frame.grains.w);
}

// The picture at `at` (0 to 1 each way), without the original's speckles, which from here are blots as
// large as a plate. A line's side is drawn sharp: each side takes its colour from a little further in,
// where the picture is not soft any more. From one pixel to those beside it it is `dx` and `dy` of the clean
// picture's, and it is looked at so many levels `softer` than that.
fn painted(at: vec2f, dx: vec2f, dy: vec2f, softer: f32, near: f32, rough: f32) -> Painted {
    let now = textureSampleBias(ground_picture, held, at, softer);
    let clean = textureSampleBias(ground_clean, held, at, softer);
    // From above, and as from there, cobbles and ripples show; near by they are blots as the speckles are.
    let pattern = patterned(clean.a);
    // Far off, where a speckle is no larger than the grain close up, some of them are left.
    let sees = max(length(dx), length(dy));
    var out = Painted(mix(clean.rgb, now.rgb, 0.3 * smoothstep(1.0, 4.0, sees)), 0.0, textureSampleLevel(ground_lamps, held, at, 0.0).a);
    if near > 0.0 {
        let level = max(0.5 * log2(min(dot(dx, dx), dot(dy, dy))), 0.0);
        let edge = textureSampleLevel(ground_edges, held, at, level);
        let much = edge.y * near;
        if much > 0.02 {
            let way = normalize(edge.zw * 2.0 - 1.0 + vec2f(1e-4, 0.0)) / frame.share.zw * 6.0;
            let dark = textureSampleLevel(ground_clean, held, at - way * edge.x, level).rgb;
            let light = textureSampleLevel(ground_clean, held, at + way * (1.0 - edge.x), level).rgb;
            // How much of that a pixel sees: from a line's dark side to its bright one are some four of
            // the picture's pixels.
            let soft = clamp(sees * 0.16, 0.015, 0.5);
            let side = edge.x + (rough - 0.5) * 0.04;
            let sharp = mix(dark, light, smoothstep(0.5 - soft, 0.5 + soft, side));
            out.colour = mix(out.colour, sharp, much);
            out.paint = much * smoothstep(0.5, 0.9, side);
        }
    }
    out.colour *= pattern;
    // What the race has left there since the start lies over all that.
    let along = vec2f(length(dx), length(dy)) * 2.0;
    // Most of the road has nothing of it near by, which a small copy tells for next to nothing.
    if textureSampleLevel(ground_picture, held, at, max(log2(max(along.x, along.y)), 4.0)).a > 0.995 {
        return out;
    }
    let to = 2.0 / frame.share.zw;
    let shape = textureSampleGrad(ground_picture, held, at,
        dx * to * max(SOFT / along.x, 1.0), dy * to * max(SOFT / along.y, 1.0));
    if shape.a > 0.98 {
        return out;
    }
    // A tire's mark turns each of the road's speckles into a darker entry of the palette, blue beside brown:
    // from here it is a chequered cloth. So it is the clean road, as much darker as it is all in all over
    // its own width, and the road's part of that is taken out again.
    let level = log2(max(WIDE, sqrt(along.x * along.y)));
    let there = textureSampleLevel(ground_picture, held, at, level);
    let under = textureSampleLevel(ground_clean, held, at, level - 1.0).rgb;
    let marked = max(1.0 - there.a, 0.15);
    let mark = max(under + (there.rgb - under) / marked, vec3f(0.0));
    // Dark paint is lifted most after this, and a mark with it: so it is the darker here, as far as it is.
    let darker = clamp(pow((bright(mark) + 0.0001) / (bright(under) + 0.0001), mix(1.6, 1.0, frame.drops.w)), 0.01, 1.0);
    // Blood is redder than the road, and a crater has a picture of its own, some of it as dark as a tire's
    // mark: these stay as they are, and so does what is no darker.
    let red = (mark.r - max(mark.g, mark.b)) - (under.r - max(under.g, under.b));
    let pictured = smoothstep(0.1, 0.5, textureSampleLevel(ground_pictured, held, at, 0.0).r);
    let is_tire = (1.0 - smoothstep(0.03, 0.08, red)) * (1.0 - smoothstep(0.85, 1.0, darker)) * (1.0 - pictured);
    let left = smoothstep(0.1, 0.55, mix(1.0 - shape.a, 1.0 - there.a, 0.3));
    let other = mix(out.colour, now.rgb, clamp((1.0 - now.a) * 4.0, 0.0, 1.0));
    out.colour = mix(other, mix(out.colour, clean.rgb * pattern * darker, left), is_tire);
    out.paint *= 1.0 - left;
    return out;
}

// Lifts what is painted dark so that the road can be read there, and leaves what is lit.
fn lifted_ground(c: vec3f, land: vec3f, there: f32) -> vec3f {
    let usual = frame.ground.w;
    let l = bright(c);
    let lit = usual * 1.5;
    let gain = clamp(pow((lit + 0.0015) / (l + 0.0015), 0.52), 1.0, 4.0);
    // Dark paint is all hue: lifted, it is dustier.
    var out = mix(vec3f(l), c, 1.0 - 0.10 * (gain - 1.0) / 2.6) * gain;
    // The palette's reds have nothing else in them; in so much of it that is glaring.
    let most = max(out.r, max(out.g, out.b));
    let pure = smoothstep(0.78, 0.98, 1.0 - out.g / max(most, 1e-5));
    out = mix(out, vec3f(0.74, 0.17, 0.065) * most, pure * 0.55);
    // In what is all black there is nothing to lift: some of the ground's colour round it.
    let missing = 1.0 - smoothstep(0.0, usual * 0.55, l);
    out += land * missing * 0.27;
    return out * frame.beyond.w;
}

// How the rings of the drops tilt the water, of one row of cells so large.
fn rings(p: vec2f, size: f32, seed: f32) -> vec2f {
    let cell = floor(p / size);
    let time = frame.eye.w * 1.9 + chance(cell + seed);
    let turn = floor(time);
    let own = vec2f(chance(cell + seed + turn * 0.37), chance(cell.yx + seed + turn * 0.61));
    let start = p - (cell + 0.3 + 0.4 * own) * size;
    let far = length(start);
    let age = time - turn;
    let off = (far - age * size * 0.62) / (size * 0.07);
    let wave = exp(-off * off) * sin(off * 2.4) * (1.0 - age) * (1.0 - smoothstep(size * 0.3, size * 0.5, far));
    return start / max(far, 1e-3) * wave;
}

// The grain at a place where not every pixel looks at it: `size` is how large a pixel is there, in metres.
fn grain_at(p: vec2f, scale: f32, layer: i32, size: f32) -> vec4f {
    return textureSampleLevel(grain, again, p * scale, layer, max(log2(size * scale * 1024.0), 0.0));
}

// The ground's colour `c` in all the light on it, `lit`, on a wet road: darker, with a little of the sky,
// and where the race has its puddles these, which mirror it. `cloudy` is some of the grain's clouds
// there, and `there` 0 past the track's sides.
fn wet_look(c: vec3f, lit: vec3f, at: vec3f, cloudy: vec2f, there: f32) -> vec3f {
    let far = distance(frame.eye.xyz, at);
    let seems = seems_far(at);
    let to = (at - frame.eye.xyz) / far;
    // A puddle's shore is uneven, as the road is.
    let rough = cloudy.x * 0.45 + cloudy.y * 0.55;
    let deep = water_at(at).x * there + (rough - 0.5) * 0.24;
    let damp = smoothstep(0.27, 0.49, deep);
    let along = 1.0 + to.y;
    let glance = along * along * along * along * along;
    let road = c * lit * mix(0.72, 0.51, damp) + frame.far.rgb * (0.4 + rough) * (0.02 + 0.38 * glance);
    if deep < 0.49 {
        return road;
    }

    let size = far * frame.ahead.w * (1.0 + 0.5 / max(-to.y, 0.1));
    let flow = frame.eye.w * vec2f(0.05, 0.31) * min(frame.goes.w, 1.0);
    let ruffled = grain_at(at.xz + flow * 1.8, 0.55, 1, size).ba - 0.5;
    var slope = ruffled * 0.2 / (1.0 + seems * 0.05);
    if frame.goes.w > 0.0 && seems < 30.0 {
        let near = 1.0 - smoothstep(14.0, 30.0, seems);
        slope += (rings(at.xz, 0.7, 1.0) + rings(at.xz + 0.31, 0.5, 7.0)) * 0.16 * near;
    }
    let mirrored = reflect(to, normalize(vec3f(slope.x, 1.0, slope.y)));
    // Straight overhead the sky is nearly black, and a puddle there would be a hole in the road: what
    // the clouds have of light is in it too. From low down it mirrors the sky over the horizon, which has
    // light of its own.
    let steep = mix(0.35, 1.0, smoothstep(0.08, 0.50, -to.y));
    let clouds = grain_at(at.xz + mirrored.xz * 16.0, 0.065, 0, size).a;
    let sky = sky_at(normalize(vec3f(mirrored.x, abs(mirrored.y) + 0.02, mirrored.z)))
        + frame.drops.rgb * vec3f(0.80, 0.97, 1.18) * mix(0.10, 0.52, smoothstep(0.28, 0.74, clouds)) * steep;
    // And light on it from beside is a glint.
    let shines = vec3f(at.x + slope.x * 5.0, 0.0, at.z + slope.y * 5.0);
    let glint = lamps_at(shines) * 0.14 + painted_lamps(shines) * frame.zenith.w * 0.10;
    // Water gives back more than it has to: who looks down on it has to see it.
    // At its shore it is too shallow for that, and only dark.
    let inside = smoothstep(0.50, 0.66, deep);
    let water = mix(c * lit * mix(0.36, 0.26, inside), sky + glint, mix(0.06, 0.34, inside) + 0.62 * glance);
    return mix(road, water, smoothstep(0.49, 0.525, deep));
}

fn ground_look(at: vec3f) -> vec3f {
    let size = frame.track.xy;
    let p = at.xz;
    let dpx = dpdx(p);
    let dpy = dpdy(p);
    // How far past the picture's sides.
    let past = max(max(-p, p - size), vec2f(0.0));
    let out = length(past);
    // There it goes on with what is before them, as in a mirror: its last pixels alone would be streaks.
    let straight = p / size;
    let place = select(straight, 1.0 - abs(1.0 - abs(straight)), out > 0.0);
    let share = frame.share.xy;
    let wide = 1.0 + out * 0.9;
    // The clean picture has a pixel for two of the other's. Past the track's side both are softer and softer.
    let to_clean = PIXELS * 0.5 * wide;

    // How much of a grain's 256th a pixel sees: the grain's own levels fade it out.
    let turned = vec2f(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8);
    let fine = textureSample(grain, again, p * 0.41, 0);
    let other = textureSample(grain, again, turned * 0.153 + 0.31, 0);
    let broad = textureSample(grain, again, turned * 0.0171, 0).a;
    let texels = max(length(dpx), length(dpy)) * 27.0;
    let near = 1.0 - smoothstep(1.0, 3.0, texels);
    let picture = painted(place * share, dpx * to_clean, dpy * to_clean, log2(wide), near * step(out, 0.0), other.a);
    var c = picture.colour;
    let land_at = clamp(place, vec2f(0.004), vec2f(0.996)) * share;
    let land = textureSampleLevel(ground_land, held, land_at, clamp(out * 0.25, 0.0, 6.0));
    // Nothing is to be read where there is no ground.
    let own = c;
    c = mix(c, lifted_ground(c, land.rgb, 1.0), land.a);
    // Seen as from above it is as dark in the sky's light as it is painted. What a fire or a lamp throws on it
    // shows on a black road too, as it does there.
    let as_painted = frame.drops.w;
    var depth = mix(vec3f(1.0), own / max(c, vec3f(1e-6)), as_painted);

    // Past the picture: its mirrored sides run out into plain land.
    if out > 0.0 {
        let plain = mix(land.rgb, frame.beyond.rgb, smoothstep(6.0, 40.0, out)) * frame.beyond.w * (0.32 + 0.45 * broad);
        // What shines on it stays with the track.
        c *= mix(1.0, min(1.0, 0.05 / max(bright(c), 1e-4)), smoothstep(0.0, 1.0, out));
        // A kerb along the side is soon gone, or it would be there twice.
        var gone = smoothstep(-0.5, 3.0, out + (broad - 0.5) * 3.0) * smoothstep(0.0, 0.5, out);
        // Rocks stand on black, where nobody looks straight down on it.
        if frame.track.z > 1.5 {
            gone = max(gone, as_painted * (1.0 - smoothstep(0.1, 0.5, bright(own) / frame.ground.w)));
        }
        c = mix(c, plain, gone);
        depth = mix(depth, vec3f(mix(1.0, 1.0 / frame.beyond.w, as_painted)), gone);
    }

    // Its own grain: stones in the tar, pebbles in dirt, blades in the grass.
    let green = smoothstep(1.15, 1.6, land.g / max(max(land.r, land.b), 1e-4));
    let clean = picture.paint;
    let amounts = frame.grains * (1.0 - 0.55 * clean) * (1.0 - green);
    var rough = 1.0;
    // Where the original's road is speckled it is the more so.
    let speckled = 0.7 + 0.7 * picture.speckled;
    rough += (fine.r - 0.5) * 1.35 * amounts.x * speckled;
    rough += (other.r - 0.5) * 0.9 * amounts.x * speckled;
    // Pebbles lie in drifts.
    // Seen as from above the original has its own.
    let pebbles = amounts.y * (1.0 - 0.6 * frame.grains.w);
    let drift = pebbles * smoothstep(0.30, 0.62, other.a) * 1.25 + pebbles * 0.18;
    // A town's road has hardly any.
    if frame.grains.y > 0.2 {
        rough += (textureSample(grain, again, turned * 0.62, 0).g - 0.5) * 1.35 * drift;
    }
    rough += (other.g - 0.5) * 1.3 * drift;
    if green > 0.01 {
        let tall = vec2f(0.52, 0.47);
        let blades = textureSampleGrad(grain, again, p * tall, 1, dpx * tall, dpy * tall).r - 0.5;
        let more = textureSampleGrad(grain, again, turned * 0.27, 1, dpx * 0.27, dpy * 0.27).r - 0.5;
        rough += (blades * 1.7 + more * 1.2) * green;
        // It is thicker in some places and drier in others.
        let patchy = other.a * 0.65 + broad * 0.35;
        rough += (0.5 - patchy) * 0.9 * green;
        c = mix(c, c * vec3f(1.9, 1.15, 0.8), smoothstep(0.46, 0.74, patchy) * 0.75 * green);
    }
    rough *= 1.0 + (broad - 0.5) * 0.5 * (1.0 - clean);
    // Cracks, wider ones from afar and finer ones close up.
    let split = min(other.b, mix(1.0, fine.b, 0.5));
    rough *= 1.0 - (1.0 - split) * 0.72 * amounts.z;
    c *= max(rough, 0.12);
    let night = frame.zenith.w;
    // Nothing of them is seen below on a dry day.
    var light = vec3f(0.0);
    if night > 0.0 || frame.goes.w > 0.0 {
        light = painted_lamps(at);
    }
    let cars = lamps_at(at) * 1.8;
    // By night and in the rain there is less colour in all of it, but for what a lamp lights.
    let pale = 0.42 * max(night, 0.8 * min(frame.goes.w, 1.0)) * (1.0 - 0.6 * min(bright(light + cars), 1.0));
    c = mix(c, vec3f(bright(c)), pale);

    // By night the painted pools of light are lit by their lamps, and the rest by the sky alone.
    let lit = frame.ground.rgb * depth + light * night * 1.5 + cars;
    if frame.far.w > 0.0 {
        return wet_look(c, lit, at, vec2f(other.a, fine.a), step(out, 0.0));
    }
    return c * lit;
}

@fragment
fn pixel(in: Corner) -> @location(0) vec4f {
    let c = through_air(ground_look(in.place), in.place);
    return vec4f(unbanded(c, in.at.xy), 1.0);
}
