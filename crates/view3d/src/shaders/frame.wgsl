// The numbers of a frame, which every shader gets (`frame.rs` writes them). Colours are light.
struct Frame {
    // From the world to the picture.
    seen: mat4x4f,
    // Where the camera is; the weather's clock in seconds.
    eye: vec4f,
    // The middle of the player's car, and how far round the line to it nothing is in the way.
    car: vec4f,
    // The road before it, which nothing is to be in the way of either; and so many metres before the eye that
    // count for nothing in what is less to be seen the further off it is.
    before: vec4f,
    // The camera's right, up and ahead. The first two of length 1, each with how far the picture goes
    // that way at a distance of 1; the third with how large a pixel is there.
    right: vec4f,
    up: vec4f,
    ahead: vec4f,
    // How the player's car goes, in metres a second; how hard it rains, 0 for not at all.
    goes: vec4f,
    // The track's size in metres; what kind of place it is (`Place` in `place.rs`), and its number.
    track: vec4f,
    // Other cars and mines near the player's car, each with how far round the line to it nothing is in the
    // way; 0 for none.
    others: array<vec4f, 4>,
    // How much its ground has of stones, pebbles and cracks; and how much the picture is one from above, by
    // whatever sky.
    grains: vec4f,
    // The sky overhead; how much of a night it is.
    zenith: vec4f,
    // The sky far away, over the ground; how wet the road is.
    far: vec4f,
    // Where the sun went down, or the moon; how narrow that is. And the way there; lightning.
    glow: vec4f,
    towards: vec4f,
    // Light from above; how much the lamps painted on the track shine.
    above: vec4f,
    // Light from below; how much of the sky is clouds.
    below: vec4f,
    // Light from one side; how bright the stars are.
    key: vec4f,
    // The way to that; how thick the air is, a metre.
    sun: vec4f,
    // Light on the ground's picture; how bright the road of that usually is.
    ground: vec4f,
    // The ground's colour past its picture; how much brighter than painted the road is, so that it is as
    // bright on every track.
    beyond: vec4f,
    // The light on what hangs in the air: smoke, dust; and how much the picture has the original's own dark and
    // light, as the one from above. What a drop of water looks like; and how much the ground has those.
    air: vec4f,
    drops: vec4f,
    // The picture of the lamps' and the fires' light (`lamps`): its first corner on the ground, and one
    // through its side. And 1 if walls have windows, doors and signs, 0 if the player has them off.
    lit: vec4f,
    // How much of the ground's pictures the track takes across and down: they go on past it to whole tiles.
    // And the columns and rows of the largest of them.
    share: vec4f,
}

@group(0) @binding(0) var<uniform> frame: Frame;
