//! Places, ways and colours as plain numbers, three of each, for what is worked out in thousands and goes to
//! the chip as it is; [`crate::maths`] has the same with a type of its own.

pub type V3 = [f32; 3];

pub fn add(a: V3, b: V3) -> V3 {
    std::array::from_fn(|k| a[k] + b[k])
}

pub fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|k| a[k] - b[k])
}

pub fn times(a: V3, by: f32) -> V3 {
    a.map(|part| part * by)
}

pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn length(a: V3) -> f32 {
    dot(a, a).sqrt()
}

/// 0 up to `from`, 1 from `to` on, and smoothly between; the other way round if `to` is less.
pub fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let part = ((at - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}
