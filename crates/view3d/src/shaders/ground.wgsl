// The track's ground, and what goes on past it.
struct Corner {
    @builtin(position) place: vec4<f32>,
    @location(0) at: vec3<f32>,
}

// How far past the track its picture still shows, in the mirror and more and more blurred, in metres.
const ENDS: f32 = 26.0;
// How much lighter the dark is than it is painted: the shadows are for a view from high above, and
// from down here the car drives in them.
const LIFT: f32 = 0.86;

@vertex
fn corner(@location(0) at: vec3<f32>) -> Corner {
    var out: Corner;
    out.place = frame.seen * vec4<f32>(at, 1.0);
    out.at = at;
    return out;
}

@fragment
fn pixel(in: Corner) -> @location(0) vec4<f32> {
    let size = frame.track.xy;
    let past = length(max(abs(in.at.xz - size * 0.5) - size * 0.5, vec2<f32>(0.0)));
    let painted = textureSampleBias(first, soft, in.at.xz / size, min(past * 0.35, 6.0)).rgb;
    let bright = max(dot(painted, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0001);
    let lifted = painted * pow(bright, LIFT - 1.0);
    let colour = mix(lifted, frame.beyond.rgb, smoothstep(0.0, ENDS, past));
    return vec4<f32>(through_air(colour, in.at), 1.0);
}
