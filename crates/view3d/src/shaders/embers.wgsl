// The embers far below the Arena's road. The ground is whole there, for all that is on it: they are drawn on
// it, where the way from the eye to them goes through it, so that they move as what is so deep does.
struct Corner {
    @builtin(position) place: vec4f,
    @location(0) at: vec3f,
    @location(1) on: vec2f,
    // Where that way goes through the ground.
    @location(2) through: vec3f,
}

@vertex
fn corner(@location(0) at: vec3f, @location(1) on: vec2f) -> Corner {
    let eye = frame.eye.xyz;
    var out: Corner;
    out.at = at;
    out.on = on;
    out.through = eye + (at - eye) * eye.y / (eye.y - at.y);
    out.place = frame.seen * vec4f(out.through, 1.0);
    // Nearer to the eye than the ground by a 500th of the way.
    out.place.z += (frame.seen * vec4f(eye, 1.0)).z * 0.002;
    return out;
}

@fragment
fn pixel(in: Corner) -> @location(0) vec4f {
    // Past the track's side as in a mirror (`goes_on` in `signs.rs`).
    let picture = textureSample(first, soft, 1.0 - abs(1.0 - abs(in.on)));
    let size = frame.track.xy;
    let on = in.through.xz / size;
    let ground = textureSample(ground_land, held, (1.0 - abs(1.0 - abs(on))) * frame.share.xy).a;
    // And they go out there, where land begins again.
    let past = length(max(max(-in.through.xz, in.through.xz - size), vec2f(0.0)));
    let shows = picture.a * (1.0 - ground) * (1.0 - smoothstep(0.0, 6.0, past));
    // They have their own light.
    let light = picture.rgb / max(picture.a, 0.004) * 1.5;
    return vec4f(unbanded(through_air(light, in.at), in.place.xy) * shows, shows);
}
