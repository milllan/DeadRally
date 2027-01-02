// The track's buildings, gates, lamps, rocks and trees, and what stands round the track.

struct Given {
    @location(0) place: vec3f,
    @location(1) wall: vec2f,
    @location(2) size: vec2f,
    @location(3) grid: vec4f,
    @location(4) normal: vec4f,
    @location(5) colour: vec4f,
    @location(6) about: vec4u,   // kind, cells across, cells up, chance
    @location(7) first: u32,
}

struct Corner {
    // To the last bit the same for a shape and for its colours, which are drawn where that is.
    @builtin(position) @invariant at: vec4f,
    @location(0) place: vec3f,
    @location(1) wall: vec2f,
    @location(2) normal: vec3f,
    @location(3) colour: vec3f,
    @location(4) @interpolate(flat) size: vec2f,
    @location(5) @interpolate(flat) grid: vec4f,
    @location(6) @interpolate(flat) about: vec4u,
    @location(7) @interpolate(flat) first: u32,
}

@vertex
fn corner(corner: Given) -> Corner {
    var out: Corner;
    out.at = frame.seen * vec4f(corner.place, 1.0);
    out.place = corner.place;
    out.wall = corner.wall;
    out.normal = corner.normal.xyz;
    let c = corner.colour.rgb;
    let light = mix(c / 12.92, pow((c + 0.055) / 1.055, vec3f(2.4)), step(vec3f(0.04045), c));
    out.colour = lifted(light, 1.0 - frame.air.w);
    out.size = corner.size;
    out.grid = corner.grid;
    out.about = corner.about;
    out.first = corner.first;
    return out;
}

// The ground is open over a pit: all of that pressed flat is as large as the opening. It lies with the ground,
// but nearer to the eye by a 500th of the way: only its depth is another, or there was a gap at the rim.
@vertex
fn opening(corner: Given) -> Under {
    let place = vec3f(corner.place.x, 0.0, corner.place.z);
    let at = frame.seen * vec4f(place, 1.0);
    let eye = frame.seen * vec4f(frame.eye.xyz, 1.0);
    return Under(vec4f(at.xy, at.z + eye.z * 0.002, at.w), place);
}

@fragment
fn nothing(in: Under) -> @location(0) vec4f {
    // A mine can be laid over the very edge, and there is ground under it.
    if textureSampleLevel(ground_pictured, held, in.place.xz / frame.track.xy * frame.share.xy, 0.0).r > 0.1 {
        discard;
    }
    return vec4f(0.0);
}

struct Under { @builtin(position) at: vec4f, @location(0) place: vec3f }

// What is seen through that where there is nothing else, as far off as the sky: a canyon is open where it
// goes on past the track's side.
@vertex
fn under(corner: Given) -> Under {
    let place = vec3f(corner.place.x, 0.0, corner.place.z);
    let at = frame.seen * vec4f(place, 1.0);
    return Under(at.xyww, place);
}

@fragment
fn earth(in: Under) -> @location(0) vec4f {
    let c = frame.beyond.rgb * frame.ground.rgb * frame.beyond.w * 0.12;
    return vec4f(unbanded(through_air(c, in.place), in.at.xy), 1.0);
}

const PLAIN = 0u;
const HOUSE = 1u;
const ROOF = 2u;
const ROCK = 3u;
const LEAVES = 4u;
const LOW = 5u;
const LAMP = 6u;
const FAR = 7u;

// 1 between `low` and `high`, with sides `soft` wide.
fn between(x: f32, low: f32, high: f32, soft: f32) -> f32 {
    return clamp((x - low) / soft + 0.5, 0.0, 1.0) * clamp((high - x) / soft + 0.5, 0.0, 1.0);
}

// 1 in a box of half its size round the middle.
fn boxed(q: vec2f, half_size: vec2f, soft: vec2f) -> f32 {
    let d = (half_size - abs(q)) / soft + 0.5;
    return clamp(d.x, 0.0, 1.0) * clamp(d.y, 0.0, 1.0);
}

struct Surface { colour: vec3f, shines: vec3f }

// A house's wall: storeys, joints or bricks, windows with depth, doors, shutters, pipes, a dark
// foot, and what the rain has washed down. `c` is the wall's colour, lit later.
fn house(in: Corner, c: vec3f, soft: vec2f) -> Surface {
    let wall = in.wall;
    let night = frame.zenith.w;
    let own = f32(in.about.w) / 255.0;
    let wide = max(soft.x, soft.y);
    // How much of the small things there is to see, a metre and a hand's breadth large.
    let fine = 1.0 - smoothstep(0.015, 0.06, wide);
    let some = 1.0 - smoothstep(0.08, 0.35, wide);
    let grime = textureSample(grain, again, wall * vec2f(0.071, 0.083) + own, 0);
    let grit = textureSample(grain, again, wall * 0.47 + own, 2);
    let runs = textureSample(grain, again, vec2f(wall.x * 0.071 + own, wall.y * 0.034), 1).g;

    var colour = c;
    var shines = vec3f(0.0);
    // What it is made of.
    if in.about.x == HOUSE {
        if own < 0.36 {
            // Bricks.
            let row = wall.y / 0.17;
            let brick = vec2f(wall.x / 0.42 + 0.5 * floor(row - 2.0 * floor(row * 0.5)), row);
            let q = (fract(brick) - 0.5) * vec2f(0.42, 0.17);
            let joint = 1.0 - boxed(q, vec2f(0.198, 0.073), soft * 1.3);
            let each = chance(floor(brick)) - 0.5;
            colour *= mix(1.0, (1.0 - 0.36 * joint) * (1.0 + each * 0.30), fine);
        } else if own < 0.72 {
            // Slabs of concrete.
            let slab = max(vec2f(in.grid.z, in.grid.w * 0.5), vec2f(1.6));
            let q = (fract((wall - in.grid.xy) / slab) - 0.5) * slab;
            let joint = 1.0 - boxed(q, slab * 0.5 - 0.022, soft);
            let light = 1.0 - boxed(q + vec2f(0.03, -0.03), slab * 0.5 - 0.022, soft);
            let each = chance(floor((wall - in.grid.xy) / slab) + own) - 0.5;
            // The holes its mould was held by.
            let hole = length(abs(q) - slab * 0.5 + 0.42);
            let held = 1.0 - smoothstep(0.022, 0.034, hole);
            colour *= mix(1.0, (1.0 + 0.18 * light) * (1.0 - 0.55 * joint), some) * (1.0 + each * 0.16) * (1.0 - 0.6 * held * fine);
        } else {
            // Sheets of metal.
            let wave = fract(wall.x / 0.24);
            // Ridges, one side of each in the light and one in the shade, held by a screw at each seam.
            let rises = smoothstep(0.0, 0.10, wave) * (1.0 - smoothstep(0.10, 0.22, wave));
            let falls = smoothstep(0.50, 0.62, wave) * (1.0 - smoothstep(0.62, 0.74, wave));
            let up = smoothstep(0.02, 0.2, wave) * (1.0 - smoothstep(0.52, 0.7, wave));
            let fold = 0.84 + 0.20 * up + 0.34 * rises - 0.42 * falls;
            let over = fract(wall.y / 2.4) * 2.4;
            let seam = between(over, 0.0, 0.035, soft.y);
            let screw = 1.0 - smoothstep(0.011, 0.017, length(vec2f((wave - 0.37) * 0.24, over - 0.10)));
            colour *= mix(1.0, fold * (1.0 - 0.45 * seam) * (1.0 - 0.45 * screw), fine);
            // Bare metal has some of the sky's light in it, where the rain has left it bare.
            shines = (1.0 - 0.7 * frame.air.w) * frame.far.rgb * (0.025 + 0.05 * up + 0.13 * rises) * (1.0 - 0.8 * smoothstep(0.35, 0.65, runs)) * some;
        }
    }
    colour *= 0.74 + 0.52 * grime.a + ((grit.b - 0.5) * 1.3 + (grit.a - 0.5) * 0.35) * fine;

    // A band at each storey, and the top.
    let storey = (wall.y - in.grid.y) / max(in.grid.w, 0.1);
    let from_floor = (storey - round_to(storey)) * in.grid.w;
    let ledge = step(0.6, storey) * step(1.2, in.size.y - wall.y);
    colour *= 1.0 + ledge * some * (0.28 * between(from_floor, 0.0, 0.10, soft.y) - 0.42 * between(from_floor, -0.10, 0.0, soft.y));
    let from_top = in.size.y - wall.y;
    colour *= 1.0 + some * (0.30 * between(from_top, -1.0, 0.16, soft.y) + 0.10 * between(from_top, 0.16, 0.42, soft.y) - 0.45 * between(from_top, 0.42, 0.56, soft.y));

    var dirt = 0.0;
    let count = vec2i(in.about.yz);
    let cell = (wall - in.grid.xy) / max(in.grid.zw, vec2f(0.1));
    let id = vec2i(floor(cell));
    if frame.lit.w > 0.0 && count.x > 0 && all(id >= vec2i(0)) && all(id < count) {
        let number = in.first + u32(id.y * count.x + id.x);
        let has = textureLoad(wall_cells, vec2u(number % 1024u, number / 1024u), 0).r;
        let what = has & 7u;
        let luck = f32(has >> 3u) / 31.0;
        let q = (fract(cell) - 0.5) * in.grid.zw;
        let to_eye = normalize(frame.eye.xyz - in.place);
        let right = normalize(cross(vec3f(0.0, 1.0, 0.0), in.normal));
        let slant = vec2f(dot(to_eye, right), to_eye.y) / max(dot(to_eye, in.normal), 0.18);
        // The house's own kind of window: wide or tall.
        let shape = fract(own * 7.3);
        var half_size = vec2f(min(in.grid.z * mix(0.27, 0.42, shape), 1.25), min(mix(0.86, 0.62, shape), in.grid.w * 0.30));
        if what == 1u || what == 5u || what == 6u {
            let hole = boxed(q, half_size, soft);
            let deep = q - slant * 0.16;
            let glass_size = half_size - vec2f(0.055);
            let glass = boxed(deep, glass_size, soft);
            // Where the wall has a hole it does not shine.
            shines *= 1.0 - hole;
            let bars = max(
                between(abs(deep.x - select(0.0, glass_size.x * 0.33, shape > 0.5)), -1.0, 0.028, soft.x),
                between(abs(deep.y - glass_size.y * 0.36), -1.0, 0.026, soft.y)) * some;
            // The hole's own sides, the frame, the glass.
            var pane = vec3f(0.0045, 0.0055, 0.0075);
            let mirrored = reflect(-to_eye, normalize(in.normal + vec3f((luck - 0.5) * 0.06, (luck - 0.5) * 0.05, 0.0)));
            let glance = 0.10 + 0.75 * pow(1.0 - clamp(dot(to_eye, in.normal), 0.0, 1.0), 4.0);
            pane += sky_at(normalize(vec3f(mirrored.x, max(mirrored.y, 0.03), mirrored.z))) * glance * (0.65 + 0.35 * grime.a);
            if what == 5u {
                let plank = fract(deep.y / 0.21 + deep.x * 0.12);
                let wood = c * 0.35 + vec3f(0.030, 0.018, 0.009);
                pane = wood * (0.6 + 0.7 * grit.a) * (1.0 - 0.7 * between(plank, -1.0, 0.09, soft.y / 0.21));
            }
            if what == 6u {
                // Somebody is in: a lamp under the ceiling, a curtain or a blind, few of them cold.
                let warm = mix(vec3f(1.0, 0.56, 0.20), vec3f(1.0, 0.76, 0.42), fract(luck * 5.0));
                let hue = select(warm, vec3f(0.50, 0.78, 0.85), luck > 0.86);
                let inside = q - slant * 1.1;
                let ceiling = 0.35 + 0.65 * smoothstep(-0.9, 0.7, inside.y);
                let shade = 1.0 - 0.6 * step(0.42, fract(luck * 9.0)) * smoothstep(0.02, 0.06, abs(inside.x + (fract(luck * 13.0) - 0.5)) - 0.42);
                let much = (0.35 + 0.65 * fract(luck * 3.0)) * ceiling * shade;
                shines += hue * much * glass * (1.0 - 0.8 * bars) * mix(0.10, 0.85, night);
            }
            let frame_colour = c * mix(0.5, 1.5, step(0.5, fract(own * 3.1))) + 0.002;
            let in_hole = mix(c * 0.28, mix(pane, frame_colour * 0.7, bars * select(1.0, 0.0, what == 5u)), glass);
            colour = mix(colour, in_hole, hole);
            // A sill that catches the light, and its shadow and dirt below.
            let sill = q - vec2f(0.0, -half_size.y - 0.05);
            colour *= 1.0 + some * (0.55 * boxed(sill, vec2f(half_size.x + 0.08, 0.05), soft) - 0.40 * boxed(sill + vec2f(0.0, 0.10), vec2f(half_size.x + 0.08, 0.05), soft));
            dirt = between(q.x, -half_size.x, half_size.x, 0.25) * smoothstep(-in.grid.w * 0.5 - 0.1, -half_size.y, q.y) * step(q.y, -half_size.y);
        } else if what == 2u || what == 3u {
            // On the ground: a door with a lamp over it, or a shutter wide enough for a car.
            let is_door = what == 2u;
            half_size = select(vec2f(in.grid.z * 0.42, 1.36), vec2f(0.56, 1.08), is_door);
            let up = vec2f(q.x, wall.y - half_size.y);
            let hole = boxed(up, half_size, soft);
            let deep = up - slant * 0.10;
            let leaf = boxed(deep, half_size - vec2f(0.07, 0.03), soft);
            shines *= 1.0 - hole;
            var metal = mix(c, vec3f(0.030, 0.026, 0.024), 0.55) * (0.65 + 0.7 * grime.a);
            if is_door {
                metal *= 1.0 - 0.45 * boxed(deep - vec2f(0.0, 0.35), vec2f(0.30, 0.42), soft) * some;
                let lamp = up - vec2f(0.0, half_size.y + 0.28);
                let d = length(lamp * vec2f(1.0, 1.5));
                let on = mix(0.12, 1.0, night);
                // Its light ends inside the cell.
                let room = clamp((in.grid.zw * 0.5 - abs(q)) / 0.45, vec2f(0.0), vec2f(1.0));
                shines += vec3f(1.0, 0.55, 0.20) * on * ((1.0 - smoothstep(0.05, 0.13, d)) * 1.6 + 0.10 * exp(-d * 2.2) * room.x * room.y);
            } else {
                let rib = fract(deep.y / 0.13);
                metal *= mix(1.0, 0.65 + 0.7 * rib, fine) * (1.0 + 0.3 * (luck - 0.5));
                dirt = 0.6;
            }
            colour = mix(colour, mix(c * 0.25, metal, leaf), hole);
        } else if what == 4u {
            let size = vec2f(0.48, 0.34);
            let hole = boxed(q, size, soft);
            let slat = fract(q.y / 0.11);
            shines *= 1.0 - hole;
            colour = mix(colour, c * mix(0.45, 0.30 + 0.9 * slat, fine), hole);
            dirt = between(q.x, -size.x, size.x, 0.2) * smoothstep(-1.7, -size.y, q.y) * step(q.y, -size.y);
        }
    }

    // A pipe down one end, or both.
    let pipes = fract(own * 5.7);
    if in.about.x == HOUSE && pipes > 0.35 && in.size.x > 4.0 && in.size.y > 3.0 {
        let off = select(in.size.x - wall.x, wall.x, pipes > 0.68) - 0.24;
        let shape = clamp(1.0 - (off * off) / 0.0052, 0.0, 1.0);
        let body = between(off, -0.072, 0.072, soft.x);
        let clip = between(fract(wall.y / 1.9) * 1.9, 0.0, 0.07, soft.y) * between(off, -0.12, 0.12, soft.x);
        colour *= 1.0 - 0.45 * between(off, 0.06, 0.20, soft.x + 0.05) * some;
        colour = mix(colour, (c * 0.7 + vec3f(0.010, 0.008, 0.007)) * (0.35 + 1.1 * sqrt(shape)), body * some);
        shines *= 1.0 - body * some;
        colour = mix(colour, c * 0.45, clip * some);
        dirt = max(dirt, 0.7 * between(off, -0.2, 0.2, 0.15));
    }

    // Rust and soot that the rain has washed down, most under sills and from the top.
    let washed = smoothstep(0.50, 0.78, runs + 0.24 * dirt + 0.08 * exp(-from_top * 0.7));
    let rust = mix(vec3f(0.085, 0.030, 0.010), c * 0.35, step(0.55, fract(own * 11.0)));
    // As dark as the paint is under it.
    colour = mix(colour, rust * (0.45 + 0.9 * grit.a) * (1.0 - 0.7 * frame.air.w), washed * 0.50 * some);
    return Surface(colour, shines);
}

fn round_to(x: f32) -> f32 { return floor(x + 0.5); }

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

fn look(in: Corner, front: bool) -> vec3f {
    let kind = in.about.x;
    var normal = normalize(in.normal);
    let to_eye = normalize(frame.eye.xyz - in.place);
    let soft = max(fwidth(in.wall), vec2f(1e-4));
    var c = in.colour;
    var shines = vec3f(0.0);
    let grime = all_round(in.place, normal, 0.11, 0);
    let foot = in.place.y;
    let near_foot = exp(-max(foot, 0.0) * 1.1);

    if kind == HOUSE || kind == FAR {
        let made = house(in, c, soft);
        c = made.colour;
        shines = made.shines;
    } else if kind == ROOF {
        let grit = all_round(in.place, normal, 0.35, 0);
        c *= 0.72 + 0.42 * grime.a + (grit.g - 0.5) * 0.7 + (grit.r - 0.5) * 0.4;
        let seam = abs(fract(in.place.xz / 3.6) - 0.5) * 3.6;
        let lines = between(max(seam.x, seam.y), 1.765, 9.0, max(fwidth(in.place.x), fwidth(in.place.z)));
        c *= 1.0 - 0.30 * lines * (1.0 - smoothstep(0.05, 0.35, soft.x + soft.y));
    } else if kind == ROCK {
        let large = all_round(in.place, normal, 0.045, 0);
        let small = all_round(in.place, normal, 0.33, 0);
        // Layers that lie nearly level, bent by the clouds.
        let level = in.place.y * 0.9 + (large.a - 0.5) * 3.2;
        let layer = textureSampleLevel(grain, again, vec2f(level * 0.11, 0.37), 0, 3.0).a;
        let ledge = smoothstep(0.42, 0.50, fract(level * 0.55)) * (1.0 - smoothstep(0.55, 1.0, fract(level * 0.55)));
        c *= 0.62 + 0.55 * large.a + (small.g - 0.5) * 0.95 + (grime.g - 0.5) * 1.35 + (large.g - 0.5) * 0.7;
        c *= mix(1.0, 0.74 + 0.60 * layer + 0.22 * ledge, 1.0 - abs(normal.y) * 0.7);
        c *= 1.0 - 0.55 * (1.0 - grime.b) - 0.35 * (1.0 - large.b);
    } else if kind == LEAVES {
        let leaf = all_round(in.place, normal, 0.36, 2);
        c *= select(0.55 + 0.9 * leaf.r, 0.05 + 1.9 * leaf.r, in.size.x == 1.0) * (0.72 + 0.56 * grime.a);
        c *= 0.75 + 0.45 * clamp(normal.y + 0.4, 0.0, 1.3);
    } else if kind == LOW {
        let grit = all_round(in.place, normal, 0.47, 2);
        c *= 0.76 + 0.38 * grime.a + (grit.b - 0.5) * 1.1 + (grit.a - 0.5) * 0.35;
        let part = abs(fract(in.wall.x / 2.6) - 0.5) * 2.6;
        c *= 1.0 - 0.45 * between(part, 1.28, 9.0, soft.x) * (1.0 - smoothstep(0.08, 0.3, soft.x));
        let from_top = in.size.y - in.wall.y;
        c *= 1.0 + 0.32 * between(from_top, -1.0, 0.13, soft.y) - 0.30 * between(from_top, 0.13, 0.22, soft.y);
        let runs = textureSampleLevel(grain, again, vec2f(in.wall.x * 0.071, in.wall.y * 0.034), 1, clamp(log2(soft.x * 110.0), 0.0, 9.0)).g;
        c *= 1.0 - 0.45 * smoothstep(0.52, 0.78, runs + 0.15 * exp(-from_top));
    } else if kind == LAMP {
        let on = mix(0.22, 1.0, max(frame.zenith.w, min(frame.goes.w, 1.0) * 0.6));
        let lamp = max(painted_lamps(vec3f(in.place.x, 0.0, in.place.z)) / max(frame.above.w, 0.01), vec3f(0.0));
        let hue = lamp / max(max(lamp.r, max(lamp.g, lamp.b)), 0.05);
        let down = select(1.0, 0.35, normal.y > 0.5 && in.place.y > 2.5);
        shines = mix(vec3f(1.0, 0.84, 0.56), hue, 0.6 * step(0.05, lamp.r + lamp.g)) * on * down;
        c *= 0.6;
    } else {
        // Posts and gates: the original's, a little worn.
        let grit = all_round(in.place, normal, 0.45, 2);
        c *= 0.80 + 0.34 * grime.a + (grit.b - 0.5) * 0.9 + (grit.a - 0.5) * 0.3;
        c = mix(c, c * vec3f(0.75, 0.48, 0.32), smoothstep(0.60, 0.78, grime.a * 0.7 + grit.a * 0.4) * 0.6);
    }

    // Dirt and shade where it meets the ground.
    if kind != LAMP && kind != LEAVES {
        c *= 1.0 - 0.62 * near_foot * (0.6 + 0.8 * grime.a);
    }
    if !front && kind != LEAVES { normal = -normal; }
    var light = light_on(normal);
    // The road gives back some of its light, and its colour with it, to what stands there or hangs over it.
    light += frame.beyond.rgb * frame.ground.rgb * frame.beyond.w * (1.0 - normal.y) * 0.9 * exp(-max(in.place.y, 0.0) * 0.22);
    // The lamps light a wall's foot, as they do in the original seen from above.
    let before = in.place + normal * 0.5;
    light += painted_lamps(in.place + vec3f(normal.x, 0.0, normal.z) * 1.6) * 1.7 + lamps_on(before);
    if kind != LEAVES { light = light_as_painted(light); }
    var out = c * light;
    if frame.far.w > 0.0 && kind != LEAVES {
        // Wet: darker, and what lies flat shines.
        let mirrored = reflect(-to_eye, normal);
        let glance = pow(max(1.0 - abs(dot(to_eye, normal)), 0.0), 5.0);
        out = mix(out * 0.80, sky_at(normalize(vec3f(mirrored.x, abs(mirrored.y) + 0.03, mirrored.z))), 0.02 + 0.30 * glance * max(normal.y, 0.25));
    }
    return out + shines;
}

@fragment
fn pixel(in: Corner, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    return vec4f(unbanded(through_air(look(in, front), in.place), in.at.xy), 1.0);
}

// Leaves that hang over a road go through a driver's eye as the car goes under them: from so far off, in
// metres, they give way, and nearer than the first of these they are gone (`lumps.rs`).
const GIVES: vec2f = vec2f(1.5, 4.0);

// The shape of what may be in the way of seeing the player's car, and of leaves: which of a pixel's
// samples it covers.
@fragment
fn shape(in: Corner) -> @builtin(sample_mask) u32 {
    let to_eye = frame.eye.xyz - in.place;
    if in.about.x == LEAVES && in.size.x == 1.0 && length(to_eye) < 90.0 {
        // Of a crown's outline only leaves are seen, and the air between them.
        let normal = normalize(in.normal);
        let rim = abs(dot(normalize(to_eye), normal));
        if rim < 0.42 && all_round(in.place, normal, 0.36, 2).g < 1.05 - rim * 2.3 {
            return 0u;
        }
    }
    var shows = out_of_the_way(in.place);
    // A house has so many cells across; of leaves it says that they hang.
    if in.about.x == LEAVES && in.about.y == 1u {
        shows *= smoothstep(GIVES.x, GIVES.y, length(to_eye));
    }
    return samples(shows, in.at);
}
