//! What falls on a picture's row in the dark ([`super::dark`]): the light, and in the rain the puddles
//! and the spray on it.

use super::dark::AHEAD;
use super::sky::{Colour, DAY, GROUND, PUDDLE};
use super::used::BLOCK;

// All of this is written so that the compiler does many pixels at once: 16-bit sums that never are
// past their bits, whose checks would keep it from that.

/// `light` on `rgba`, which are as dark as the air has them: as much of their `own` colours more,
/// by what each `takes`.
pub(super) fn shine(
    rgba: &mut [Colour],
    own: &[Colour],
    light: &[[u8; 4]],
    takes: &[u8],
    wet: bool,
) {
    let whole = rgba.len() / BLOCK * BLOCK;
    let (blocks, rest) = rgba.as_chunks_mut::<BLOCK>();
    let parts = own.as_chunks::<BLOCK>().0.iter();
    let parts = parts.zip(light.as_chunks::<BLOCK>().0);
    let parts = parts.zip(takes.as_chunks::<BLOCK>().0);
    for (rgba, ((own, light), takes)) in blocks.iter_mut().zip(parts) {
        shine_block(rgba, own, light, takes, wet);
    }
    if !rest.is_empty() {
        let (mut all, on, take) = whole_block(rest, &light[whole..], &takes[whole..]);
        let mut of = [[0; 4]; BLOCK];
        of[..rest.len()].copy_from_slice(&own[whole..]);
        shine_block(&mut all, &of, &on, &take, wet);
        rest.copy_from_slice(&all[..rest.len()]);
    }
}

#[inline]
fn shine_block(
    rgba: &mut [Colour; BLOCK],
    own: &[Colour; BLOCK],
    light: &[[u8; 4]; BLOCK],
    takes: &[u8; BLOCK],
    wet: bool,
) {
    if *takes == [GROUND; BLOCK] {
        return add_light(rgba, own, light, wet);
    }
    if *takes == [0; BLOCK] {
        return;
    }
    // What shows its own colours needs less, and what is as by day none.
    let (mut part, mut most) = ([0; BLOCK], 0);
    for (part, &takes) in part.iter_mut().zip(takes) {
        most = if takes > most { takes } else { most };
        let some = if takes > GROUND { GROUND / 2 } else { takes };
        *part = if takes == DAY { 0 } else { some };
    }
    if most > GROUND {
        shine_by_themselves(rgba, own, takes);
    }
    let part = spread(&part);
    let mut falls = [[0; 4]; BLOCK];
    let of = light.as_flattened().iter().zip(part.as_flattened());
    for (falls, (&light, &part)) in falls.as_flattened_mut().iter_mut().zip(of) {
        *falls = (u16::from(light).wrapping_mul(u16::from(part)) >> 7) as u8;
    }
    add_light(rgba, own, &falls, wet);
}

/// As much of their `own` colours more as light `falls` on them.
#[inline]
fn add_light(
    rgba: &mut [Colour; BLOCK],
    own: &[Colour; BLOCK],
    falls: &[[u8; 4]; BLOCK],
    wet: bool,
) {
    // A wet road gives back more of the light as it is, whatever colour the road has.
    let gloss = if wet { 3 } else { 4 };
    let of = own.as_flattened().iter().zip(falls.as_flattened());
    for (channel, (&own, &falls)) in rgba.as_flattened_mut().iter_mut().zip(of) {
        let falls = u16::from(falls);
        let sum = (u16::from(own).wrapping_mul(falls) >> 6)
            .wrapping_add(u16::from(*channel))
            .wrapping_add(falls >> gloss) as i16;
        *channel = if sum > 255 { 255 } else { sum as u8 };
    }
}

/// What takes more than [`GROUND`] towards its day's colours.
fn shine_by_themselves(rgba: &mut [Colour; BLOCK], own: &[Colour; BLOCK], takes: &[u8; BLOCK]) {
    let mut parts = [0; BLOCK];
    for (part, &takes) in parts.iter_mut().zip(takes) {
        *part = takes.saturating_sub(GROUND);
    }
    let parts = spread(&parts);
    let channels = rgba.as_flattened_mut().iter_mut().zip(own.as_flattened());
    for ((channel, &own), &more) in channels.zip(parts.as_flattened()) {
        let more = u16::from(more);
        let part = more.wrapping_mul(2).wrapping_add(more >> 6 << 1);
        let sum = u16::from(*channel)
            .wrapping_mul(256u16.wrapping_sub(part))
            .wrapping_add(u16::from(own).wrapping_mul(part))
            .wrapping_add(255);
        *channel = (sum >> 8) as u8;
    }
}

/// Three times each, for the red, green and blue of a pixel, whose alpha stays.
#[inline]
fn spread(values: &[u8; BLOCK]) -> [[u8; 4]; BLOCK] {
    let mut spread = [[0; 4]; BLOCK];
    for (spread, &value) in spread.iter_mut().zip(values) {
        *spread = u32::from(value).wrapping_mul(0x0001_0101).to_le_bytes();
    }
    spread
}

/// The puddles on the ground: they darken it, and have the sky's `sheen` and the `light` that falls
/// on them in them, most at the edge on the side the sky's light comes from, the left.
pub(super) fn lay_puddles(
    rgba: &mut [Colour],
    (water, light, takes): (&[u8], &[[u8; 4]], &[u8]),
    sheen: [u8; 3],
) {
    let whole = rgba.len() / BLOCK * BLOCK;
    let (blocks, rest) = rgba.as_chunks_mut::<BLOCK>();
    let parts = takes.as_chunks::<BLOCK>().0.iter();
    let parts = parts.zip(light.as_chunks::<BLOCK>().0);
    let parts = parts.zip(water.windows(BLOCK + AHEAD).step_by(BLOCK));
    for (rgba, ((takes, light), water)) in blocks.iter_mut().zip(parts) {
        if let Some(water) = water.first_chunk() {
            lay_puddle(rgba, (water, light, takes), sheen);
        }
    }
    if !rest.is_empty() {
        let (mut all, on, take) = whole_block(rest, &light[whole..], &takes[whole..]);
        let mut deep = [0; BLOCK + AHEAD];
        deep[..rest.len() + AHEAD].copy_from_slice(&water[whole..][..rest.len() + AHEAD]);
        lay_puddle(&mut all, (&deep, &on, &take), sheen);
        rest.copy_from_slice(&all[..rest.len()]);
    }
}

/// The last pixels of a row, fewer than a block, their light and what they take, made one.
fn whole_block(
    rest: &[Colour],
    light: &[[u8; 4]],
    takes: &[u8],
) -> ([Colour; BLOCK], [[u8; 4]; BLOCK], [u8; BLOCK]) {
    let (mut all, mut on, mut take) = ([[0; 4]; BLOCK], [[0; 4]; BLOCK], [0; BLOCK]);
    all[..rest.len()].copy_from_slice(rest);
    on[..rest.len()].copy_from_slice(&light[..rest.len()]);
    take[..rest.len()].copy_from_slice(&takes[..rest.len()]);
    (all, on, take)
}

/// The `spray` over the ground, in half the `drops`' colour and the light that is on it. What
/// stands on the ground is not hidden by it.
pub(super) fn lay_spray(
    rgba: &mut [Colour],
    (spray, light, takes): (&[u8], &[[u8; 4]], &[u8]),
    drops: [u8; 3],
) {
    let whole = rgba.len() / BLOCK * BLOCK;
    let (blocks, rest) = rgba.as_chunks_mut::<BLOCK>();
    let parts = takes.as_chunks::<BLOCK>().0.iter();
    let parts = parts.zip(light.as_chunks::<BLOCK>().0);
    let parts = parts.zip(spray.as_chunks::<BLOCK>().0);
    for (rgba, ((takes, light), spray)) in blocks.iter_mut().zip(parts) {
        spray_block(rgba, (spray, light, takes), drops);
    }
    if !rest.is_empty() {
        let (mut all, on, take) = whole_block(rest, &light[whole..], &takes[whole..]);
        let mut hangs = [0; BLOCK];
        hangs[..rest.len()].copy_from_slice(&spray[whole..][..rest.len()]);
        spray_block(&mut all, (&hangs, &on, &take), drops);
        rest.copy_from_slice(&all[..rest.len()]);
    }
}

fn spray_block(
    rgba: &mut [Colour; BLOCK],
    (spray, light, takes): (&[u8; BLOCK], &[[u8; 4]; BLOCK], &[u8; BLOCK]),
    [r, g, b]: [u8; 3],
) {
    let mut much = [0; BLOCK];
    for (much, (&spray, &takes)) in much.iter_mut().zip(spray.iter().zip(takes)) {
        *much = if takes == GROUND { spray } else { 0 };
    }
    if much == [0; BLOCK] {
        return;
    }
    let much = spread(&much);
    let own = [[r / 2, g / 2, b / 2, 0]; BLOCK];
    let parts = light.as_flattened().iter().zip(own.as_flattened());
    let parts = parts.zip(much.as_flattened());
    for (channel, ((&light, &own), &much)) in rgba.as_flattened_mut().iter_mut().zip(parts) {
        let light = u16::from(light);
        let there = u16::from(own).wrapping_add(light).wrapping_add(light >> 1) as i16;
        let there = if there > 255 { 255 } else { there } as u16;
        let much = u16::from(much);
        let sum = (u16::from(*channel).wrapping_mul(255u16.wrapping_sub(much)))
            .wrapping_add(there.wrapping_mul(much))
            .wrapping_add(255);
        *channel = (sum >> 8) as u8;
    }
}

fn lay_puddle(
    rgba: &mut [Colour; BLOCK],
    (water, light, takes): (&[u8; BLOCK + AHEAD], &[[u8; 4]; BLOCK], &[u8; BLOCK]),
    sheen: [u8; 3],
) {
    let (mut deep, mut falling) = ([0; BLOCK], [0; BLOCK]);
    for (deep, (&water, &takes)) in deep.iter_mut().zip(water.iter().zip(takes)) {
        let above = water.saturating_sub(PUDDLE);
        // Ten times as much, at most all: in sums, as there are no products of bytes.
        let twice = above.saturating_add(above);
        let four = twice.saturating_add(twice);
        let ten = four.saturating_add(four).saturating_add(twice);
        *deep = if takes == GROUND { ten } else { 0 };
    }
    if deep == [0; BLOCK] {
        return;
    }
    for (falling, (&here, &there)) in falling.iter_mut().zip(water.iter().zip(&water[AHEAD..])) {
        let down = there.saturating_sub(here);
        let down = if down > 25 { 25 } else { down };
        *falling = down.wrapping_shl(3).wrapping_add(down.wrapping_shl(1));
    }
    // How much is left of what is there, how much there is of the sky's light and of the lamps', and
    // how much that hides: the same for a pixel's three channels, so one after another.
    let (mut left, mut sky) = ([0; BLOCK], [0; BLOCK]);
    let (mut lamps, mut much) = ([0; BLOCK], [0; BLOCK]);
    let to = left.iter_mut().zip(&mut sky);
    let to = to.zip(lamps.iter_mut().zip(&mut much));
    for (((left, sky), (lamps, much)), (&deep, &falling)) in to.zip(deep.iter().zip(&falling)) {
        let deep = u16::from(deep);
        let edge = deep.wrapping_mul(255u16.wrapping_sub(deep)) >> 8;
        let edge = edge.wrapping_mul(u16::from(falling).wrapping_add(40)) >> 6;
        *left = 256u16.wrapping_sub(deep >> 1);
        // By half of it, as the whole of a flash on a steep edge is more than 16 bits hold.
        *sky = edge.wrapping_add(84) >> 1;
        *lamps = edge.wrapping_add(96) >> 1;
        *much = deep;
    }
    let (mut from, mut of_light, mut to) = ([0; BLOCK], [0; BLOCK], [0; BLOCK]);
    for ((from, to), rgba) in from.iter_mut().zip(&mut to).zip(&*rgba) {
        *from = u32::from_le_bytes(*rgba);
        *to = *from & 0xFF00_0000;
    }
    for (to, light) in of_light.iter_mut().zip(light) {
        *to = u32::from_le_bytes(*light);
    }
    for (sheen, bits) in sheen.into_iter().zip([0, 8, 16]) {
        let (mut there, mut falls) = ([0; BLOCK], [0; BLOCK]);
        for (there, &from) in there.iter_mut().zip(&from) {
            *there = u16::from((from >> bits) as u8);
        }
        for (falls, &light) in falls.iter_mut().zip(&of_light) {
            *falls = u16::from((light >> bits) as u8);
        }
        let parts = left.iter().zip(&much).zip(sky.iter().zip(&lamps));
        for ((there, &falls), ((&left, &much), (&sky, &lamps))) in
            there.iter_mut().zip(&falls).zip(parts)
        {
            let shines = (u16::from(sheen).wrapping_mul(sky) >> 7)
                .wrapping_add(falls.wrapping_mul(lamps) >> 7) as i16;
            let shines = if shines > 255 { 255 } else { shines } as u16;
            let sum = (there.wrapping_mul(left) >> 8).wrapping_add(shines.wrapping_mul(much) >> 8);
            let sum = sum as i16;
            *there = if sum > 255 { 255 } else { sum } as u16;
        }
        for (to, &there) in to.iter_mut().zip(&there) {
            *to |= u32::from(there) << bits;
        }
    }
    for (rgba, to) in rgba.iter_mut().zip(to) {
        *rgba = to.to_le_bytes();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flash lights a puddle: whatever its depth and its edge, more light never makes it darker.
    #[test]
    fn a_puddle_is_never_darker_for_more_light() {
        for deep in (PUDDLE..=255).step_by(3) {
            for falls in [0, 8, 25] {
                let mut water = [deep; BLOCK + AHEAD];
                water[AHEAD..].fill(deep.saturating_add(falls));
                water[..AHEAD].fill(deep);
                for lamp in [0, 90, 255] {
                    let mut last = 0;
                    for sheen in 0..=255 {
                        let mut rgba = [[80; 4]; BLOCK];
                        let light = [[lamp; 4]; BLOCK];
                        lay_puddle(&mut rgba, (&water, &light, &[GROUND; BLOCK]), [sheen; 3]);
                        assert!(rgba[0][0] >= last, "{deep} {falls} {lamp} {sheen}");
                        last = rgba[0][0];
                    }
                }
            }
        }
    }
}
