//! The cars on the track (`drawCarInRace` 0x40D920): first every car's headlights, three
//! triangles ahead of it that turn the track's colours through its `-LIT.TAB`
//! (`sub_43D530`), then the sprites (`sub_43AEC0`), the player's first and the others over it.

use deadrally_gamedata::bpa::Archive;
use deadrally_gamedata::car_pictures::{self, CarPictures, MARK};
use deadrally_gamedata::race::RaceError;

use crate::share::Helping;
use crate::trig::{cos, sin};

use super::buffer::{Buffer, HEIGHT, Layout};
use super::driving::{Car, RADIANS};
use super::hd::{Arm, At, Hd, SCALE, Sheet};
use super::raster::nearest;

/// The cars' sprite files in `ENGINE.BPA` by car (0x445038), `-S` with spikes.
const NAMES: [&str; 7] = [
    "KUPLA", "PICKUP", "SEDAN", "CAMARO", "PORCHE", "LOTUS", "SPECIAL",
];
const SPECIAL: usize = 6;
/// A sprite's side, and a car's sprites: one every 3.75 degrees.
const SIDE: usize = 40;
pub(crate) const FRAME: usize = SIDE * SIDE;
pub(crate) const FRAMES: usize = 96;
const SPRITES: usize = FRAME * FRAMES;
/// The palette entries a car's colour has in its sprites, moved 10 along a driver.
const COLOUR: std::ops::RangeInclusive<u8> = 15..=24;
/// The rocket's flames' side (`ROCKET1.BPK`, `ROCKET2.BPK`: 24 directions), and the timer's
/// ticks between their turns.
const FLAME: usize = 16;
const FLAME_TICKS: u32 = 4;

/// `sub_403050`: every driver's sprites one after another (0x5034FC), their colour's entries
/// moved to the driver's own; on a reversed circuit turned half round (0x40AB40).
pub(crate) fn sprites(
    engine: &Archive,
    cars: &[(usize, bool)],
    reversed: bool,
) -> Result<Vec<u8>, RaceError> {
    let mut all = vec![0; cars.len() * SPRITES];
    for (slot, &look) in cars.iter().enumerate() {
        let decoded = super::hud::decoded(engine, &format!("{}.BPK", sheet_name(look)))?;
        let own = &mut all[slot * SPRITES..(slot + 1) * SPRITES];
        let len = decoded.len().min(SPRITES);
        own[..len].copy_from_slice(&decoded[..len]);
        recolour(own, slot);
        if reversed {
            turn_round(own);
        }
    }
    Ok(all)
}

/// The name of the sheet of a car, with spikes or without.
fn sheet_name((car, spikes): (usize, bool)) -> String {
    let suffix = if spikes && car < SPECIAL { "-S" } else { "" };
    format!("{}{suffix}", NAMES[car])
}

// The player's own pictures are the original's at the HD picture's size.
const _: () = assert!(car_pictures::SIDE == SIDE * SCALE && car_pictures::FRAMES == FRAMES);

/// The entries the mark on the player's car shows in, for the car's colour from dark to light:
/// the greys every track has, up to white. They turn grey, fade and darken as the car's own.
const WHITE: [u8; 10] = [9, 10, 11, 12, 13, 14, 14, 14, 14, 14];

/// The player's own `pictures` for the HD picture, every driver's one after another and made
/// theirs as [`sprites`] makes the original's, the one in place `player` with its mark; empty
/// where the player has none.
pub(super) fn own_pictures(
    pictures: &CarPictures,
    (cars, player): (&[(usize, bool)], usize),
    reversed: bool,
    helpers: &Helping,
) -> Vec<Vec<u8>> {
    let mut all = vec![Vec::new(); cars.len() * FRAMES];
    let drivers = all.chunks_mut(FRAMES).zip(cars).enumerate();
    let frames = drivers.filter_map(|(slot, (own, &look))| {
        let sheet = pictures.frames(&sheet_name(look))?;
        let mut shown: [u8; 256] = std::array::from_fn(|entry| entry as u8);
        mark(&mut shown, slot == player);
        recolour(&mut shown, slot);
        let own = own.iter_mut().enumerate();
        Some(own.map(move |(which, own)| (own, sheet, which, shown)))
    });
    helpers.each(frames.flatten(), |(own, sheet, which, shown)| {
        let size = sheet.len() / FRAMES;
        let show = |&entry: &u8| shown[usize::from(entry)];
        // As `turn_round` has it: the opposite direction's, read backwards.
        let which = if reversed {
            (*which + FRAMES / 2) % FRAMES
        } else {
            *which
        };
        let frame = sheet[which * size..][..size].iter();
        **own = if reversed {
            frame.rev().map(show).collect()
        } else {
            frame.map(show).collect()
        };
    });
    all
}

/// A car's sprites turned half round, as `calculateCircuitReversed` turns them: all read
/// backwards, then each half's frames in the other order, so that the frame for a direction
/// holds the old frame for the opposite direction upside down. They may be of any size.
fn turn_round(sprites: &mut [u8]) {
    let frame = sprites.len() / FRAMES;
    sprites.reverse();
    for half in sprites.chunks_mut(frame * FRAMES / 2) {
        let mut frames: Vec<Vec<u8>> = half.chunks(frame).map(<[u8]>::to_vec).collect();
        frames.reverse();
        half.copy_from_slice(&frames.concat());
    }
}

/// The mark's entries in the player's own pictures of a car made white on the player's, and the
/// car's colour on the others'.
fn mark(pictures: &mut [u8], players: bool) {
    for byte in pictures.iter_mut().filter(|byte| MARK.contains(byte)) {
        let shade = *byte - MARK.start();
        *byte = if players {
            WHITE[usize::from(shade)]
        } else {
            COLOUR.start() + shade
        };
    }
}

/// The car's colour entries in driver `slot`'s sprites moved to the driver's own ten.
fn recolour(sprites: &mut [u8], slot: usize) {
    for byte in sprites.iter_mut().filter(|byte| COLOUR.contains(byte)) {
        *byte += 10 * slot as u8;
    }
}

/// `sub_43AEC0`: the 40x40 sprite at `offset` in `sprites` centred on (`x`, `y`), its 0
/// bytes left out, rows outside the race's 200 left out whole.
pub(crate) fn draw_sprite(buffer: &mut Buffer, sprites: &[u8], (x, y): (i32, i32), offset: usize) {
    let layout = buffer.layout();
    let stride = layout.stride as i64;
    let mut at = layout.at(x - 20, y - 20);
    for row in sprites[offset..offset + FRAME].chunks(SIDE) {
        if (0..HEIGHT as i64 * stride).contains(&at) {
            buffer.draw(row, SIDE, 1, at);
        }
        at += stride;
    }
}

/// The three triangles of a car's headlights at (`x`, `y`), the car turned `angle` degrees:
/// the middle one from 170 to 190 degrees behind its sprite's up, reaching 40 across and
/// 33.3 down, and one each side to 162 and 198 degrees, reaching 36 and 30 there.
pub(crate) fn headlights(buffer: &mut Buffer, (x, y): (i32, i32), angle: f32, table: &[u8; 256]) {
    const RADIANS: f64 = 0.017_453_292_519_944_444;
    let at = |degrees: f64| degrees * RADIANS;
    let a = f64::from(angle);
    let far = |turn: f64| {
        (
            x - (crate::trig::sin(turn) * -40.0) as i32,
            y - (crate::trig::cos(turn) * -33.333_32) as i32,
        )
    };
    let near = |turn: f64| {
        (
            x - (crate::trig::sin(turn) * -36.0) as i32,
            y - (crate::trig::cos(turn) * -29.999_988) as i32,
        )
    };
    let from_170 = at((a - 10.0) + 180.0);
    let to_190 = at(a + 190.0);
    super::raster::light_triangle(buffer, [(x, y), far(to_190), far(from_170)], table);
    super::raster::light_triangle(buffer, [(x, y), near(at(a + 198.0)), far(to_190)], table);
    let from_162 = at((a - 18.0) + 180.0);
    super::raster::light_triangle(buffer, [(x, y), far(from_170), near(from_162)], table);
}

/// [`headlights`] into the HD picture, the cone's corners unrounded.
pub(super) fn headlights_in_hd(hd: &mut Hd, car: &Car) {
    let far = |degrees: f64| Arm {
        degrees,
        across: 40.0,
        down: 33.333_32,
    };
    let near = |degrees: f64| Arm {
        degrees,
        across: 36.0,
        down: 29.999_988,
    };
    let slot = car.slot();
    hd.headlight(slot, [far(190.0), far(170.0)]);
    hd.headlight(slot, [near(198.0), far(190.0)]);
    hd.headlight(slot, [far(170.0), near(162.0)]);
}

/// The timer's ticks between a wreck's fire's pictures (`BURN1A.BPK`, eight).
const FIRE_TICKS: u32 = 3;
const FIRES: usize = 8;

/// `sub_43AFC0` from `drawCarInRace`: a wreck's fire over its sprite, centred where the car
/// shows, rows outside the buffer (past 0x19000 in the original's) left out; the next picture
/// once 3 ticks of the timer `now` have passed since the last move.
pub(super) fn draw_fire(buffer: &mut Buffer, car: &mut Car, fire: &[u8], now: u32) {
    fire_picture(buffer, car, fire, car.fire);
    if now >= car.fire_time.wrapping_add(FIRE_TICKS) {
        car.fire = if car.fire + 1 >= FIRES {
            0
        } else {
            car.fire + 1
        };
        car.fire_time = now;
    }
}

/// The fire of a wreck that only a widescreen race shows: its pictures by the timer alone, as
/// the original moves its own on ([`draw_fire`]) only for a wreck in its 4:3 view.
pub(super) fn draw_fire_beside(buffer: &mut Buffer, car: &Car, fire: &[u8], now: u32) {
    fire_picture(buffer, car, fire, (now / FIRE_TICKS) as usize % FIRES);
}

/// The same in an HD race's picture alone, for a wreck that only its view shows as it looks
/// further ahead.
pub(super) fn draw_fire_ahead(hd: &mut Hd, car: &Car, fire: &[u8], now: u32) {
    fire_in_hd(hd, car, fire, (now / FIRE_TICKS) as usize % FIRES);
}

fn fire_in_hd(hd: &mut Hd, car: &Car, fire: &[u8], which: usize) {
    let at = At::Car(car.slot(), Arm::MIDDLE);
    hd.picture(Sheet::Fire, fire, which, at);
}

fn fire_picture(buffer: &mut Buffer, car: &Car, fire: &[u8], which: usize) {
    if let Some(hd) = &mut buffer.hd {
        fire_in_hd(hd, car, fire, which);
    }
    let layout = buffer.layout();
    let end = HEIGHT as i64 * layout.stride as i64;
    let [x, y] = car.screen;
    let picture = fire.get(which * FLAME * FLAME..).unwrap_or(&[]);
    for row in 0..FLAME {
        let at = layout.at(x - 8, y - 8 + row as i32);
        if (0..end).contains(&at) {
            let line = picture.get(row * FLAME..).unwrap_or(&[]);
            buffer.draw(line, FLAME, 1, at);
        }
    }
}

/// `sub_40F450` for each car after the guns' flashes: a car whose rocket burned since the
/// last frame, with turbo left, shows the rocket's flame 2.3 car sizes behind it, both
/// offsets rounded half up; the flames' `phase` (0x456AFC), which all cars share, turns
/// when a flame is drawn 4 ticks of the timer `now` after the car's last turn. The burn is
/// forgotten every frame. A flame that only a widescreen race shows takes its picture from the
/// timer and leaves the phase alone: the original does not turn it for a flame out of view.
pub(super) fn draw_flame(
    buffer: &mut Buffer,
    car: &mut Car,
    flames: &[Vec<u8>; 2],
    phase: &mut usize,
    now: u32,
) {
    let h = &car.handling;
    if h.rocket_used && h.turbo > 0 && h.rocket != 0 {
        let r = (f64::from(car.angle) + 180.0) * RADIANS;
        let behind = f64::from(h.size) * -2.3;
        let (across, down) = (sin(r) * behind, cos(r) * behind * 0.833_333);
        let (bx, by) = (nearest(across), nearest(down));
        let x = car.screen[0] + bx - 8;
        let y = car.screen[1] + by - 8;
        let side = FLAME as i32;
        let layout = buffer.layout();
        let in_original = Layout::ORIGINAL.shows(x - car.shift, y, side);
        let direction = usize::try_from(car.direction / 4).unwrap_or(0);
        let which = if in_original {
            *phase
        } else {
            (now / FLAME_TICKS) as usize % flames.len()
        };
        if layout.shows(x, y, side) {
            let start = direction * FLAME * FLAME;
            let picture = flames[which].get(start..).unwrap_or(&[]);
            buffer.draw(picture, FLAME, FLAME, layout.at(x, y));
        }
        if let Some(hd) = &mut buffer.hd {
            let arm = Arm {
                degrees: 180.0,
                across: behind,
                down: behind * 0.833_333,
            };
            let at = At::Car(car.slot(), arm);
            hd.picture(Sheet::Flames(which), &flames[which], direction, at);
        }
        if in_original && now >= car.fire_time.wrapping_add(FLAME_TICKS) {
            *phase = if *phase + 1 > 1 { 0 } else { *phase + 1 };
            car.fire_time = now;
        }
    }
    car.handling.rocket_used = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On a reversed circuit a car's frame for a direction shows the old frame for the
    /// opposite direction (48 steps round) turned upside down, so the cars still face the way
    /// they drive.
    #[test]
    fn reversed_sprites_face_the_other_way() {
        let mut sprites: Vec<u8> = (0..FRAMES)
            .flat_map(|frame| (0..FRAME).map(move |i| (frame * 7 + i % 5) as u8))
            .collect();
        let old = sprites.clone();
        turn_round(&mut sprites);
        for frame in [0, 10, 47, 48, 95] {
            let was = (frame + 48) % FRAMES;
            let mut expected = old[was * FRAME..(was + 1) * FRAME].to_vec();
            expected.reverse();
            assert_eq!(
                &sprites[frame * FRAME..(frame + 1) * FRAME],
                &expected[..],
                "{frame}"
            );
        }
    }

    /// Each driver's car shows in their own colour: the sprites' ten colour entries move ten
    /// along a place on the grid, and nothing else in them moves.
    #[test]
    fn a_drivers_sprites_take_their_own_colour_entries() {
        let mut sprites = vec![14, 15, 24, 25, 0];
        recolour(&mut sprites, 2);
        assert_eq!(sprites, [14, 35, 44, 25, 0]);
    }

    /// A sheet of the player's own: in each picture its number, and in two corners the ends of
    /// the car's colour, so that the picture's way up and its colour can be told.
    fn own_sheet() -> Vec<u8> {
        use car_pictures::{HEIGHT, SIDE, WIDTH};
        let mut sheet = vec![0; WIDTH * HEIGHT];
        for frame in 0..FRAMES {
            let corner = frame / 16 * SIDE * WIDTH + frame % 16 * SIDE;
            sheet[corner] = 15;
            sheet[corner + SIDE - 1] = 24;
            sheet[corner + 80 * WIDTH + 80] = 100 + frame as u8;
        }
        sheet
    }

    /// The player's own pictures show as the original's do: for the car and its spikes, in the
    /// driver's own colour, and on a reversed circuit the picture for the opposite direction
    /// upside down. A car without pictures of its own keeps the original's.
    #[test]
    fn the_player_s_own_pictures_are_coloured_and_turned_as_the_original_s() {
        const SIDE: usize = car_pictures::SIDE;
        let mut pictures = CarPictures::default();
        pictures.insert("SEDAN-S", &own_sheet());
        pictures.insert("SPECIAL", &own_sheet());
        // On the grid's third place a sedan with spikes, on the fourth the Adversary's car,
        // which has one sheet with spikes or without.
        let cars = [(2, false), (0, true), (2, true), (6, true)];
        for reversed in [false, true] {
            let all = own_pictures(&pictures, (&cars, 0), reversed, &Helping::default());
            assert_eq!(all.len(), 4 * FRAMES);
            assert!(all[..2 * FRAMES].iter().all(Vec::is_empty));
            for (slot, frame) in [2, 3]
                .into_iter()
                .flat_map(|s| (0..FRAMES).map(move |f| (s, f)))
            {
                let picture = &all[slot * FRAMES + frame];
                let mut expected = vec![0; SIDE * SIDE];
                let shows = if reversed {
                    (frame + 48) % FRAMES
                } else {
                    frame
                };
                expected[0] = 15 + 10 * slot as u8;
                expected[SIDE - 1] = 24 + 10 * slot as u8;
                expected[80 * SIDE + 80] = 100 + shows as u8;
                if reversed {
                    expected.reverse();
                }
                assert!(picture == &expected, "{slot} {frame} {reversed}");
            }
        }
    }

    /// Only the player's car has the white mark, whichever place they start from; an opponent in
    /// the same car has their own paint there, or two cars in a pack would be the player's.
    #[test]
    fn only_the_player_s_car_has_the_mark() {
        let mut sheet = own_sheet();
        for (pixel, index) in sheet[10..].iter_mut().zip(MARK) {
            *pixel = index;
        }
        let mut pictures = CarPictures::default();
        pictures.insert("SEDAN", &sheet);
        for player in [0, 2] {
            let all = own_pictures(
                &pictures,
                (&[(2, false); 3], player),
                false,
                &Helping::default(),
            );
            for slot in 0..3 {
                let shown = &all[slot * FRAMES][10..20];
                let paint = Vec::from_iter(15 + 10 * slot as u8..25 + 10 * slot as u8);
                assert_eq!(shown, if slot == player { &WHITE[..] } else { &paint });
            }
        }
    }

    /// Every file a player can give is some car's: a name spelled otherwise here would never show.
    #[test]
    fn every_sheet_of_the_player_s_is_a_car_s() {
        let names: std::collections::BTreeSet<String> = (0..NAMES.len())
            .flat_map(|car| [false, true].map(|spikes| sheet_name((car, spikes))))
            .collect();
        assert_eq!(names, car_pictures::SHEETS.map(String::from).into());
    }

    /// A car half off the top of the view shows its lower rows, and its sprite's 0 bytes let
    /// the track show through.
    #[test]
    fn a_car_off_the_top_shows_its_lower_rows() {
        let mut sprites = vec![7; FRAME];
        sprites[39 * SIDE + 20] = 0;
        let mut buffer = Buffer::default();
        draw_sprite(&mut buffer, &sprites, (100, 5), 0);
        // Its rows 15 to 39 show on rows 0 to 24, columns 80 to 119.
        assert_eq!(buffer.pixel(80, 0), 7);
        assert_eq!(buffer.pixel(79, 0), 0);
        assert_eq!(buffer.pixel(101, 24), 7);
        assert_eq!(buffer.pixel(100, 24), 0);
        assert_eq!(buffer.pixel(101, 25), 0);
    }

    fn rocket_car() -> super::super::driving::Car {
        let handling = super::super::driving::Handling {
            car: 1,
            engine: 2.5,
            engine_backup: 2.5,
            tires: 0.5,
            size: 9.0,
            steering: 2.5,
            damage: 0x1_0000,
            armour: 400,
            rocket: 1,
            weapons_bar: 102_400,
            turbo: 102_400,
            rocket_used: true,
            mines: 0,
            money: 0,
            weapons: true,
            guns: Default::default(),
        };
        let mut car = super::super::driving::Car::new((300.0, 200.0, 0), 0, handling, 0);
        car.screen = [150, 100];
        car
    }

    /// A car whose rocket burned this frame shows its flame behind it (facing angle 0, 17
    /// pixels down): the first picture, then the second once 4 ticks of the timer have passed
    /// since the last turn, a phase all cars share; the burn is then forgotten, so a car
    /// that lets go of the turbo shows no flame.
    #[test]
    fn a_burning_rocket_shows_its_flame_and_the_flames_take_turns() {
        let flames = [vec![3; FLAME * FLAME * 24], vec![4; FLAME * FLAME * 24]];
        let mut car = rocket_car();
        let mut phase = 0;
        let mut buffer = Buffer::default();
        draw_flame(&mut buffer, &mut car, &flames, &mut phase, 100);
        assert_eq!(buffer.pixel(142, 109), 3);
        assert_eq!(buffer.pixel(141, 109), 0);
        assert_eq!(buffer.pixel(142, 108), 0);
        assert_eq!((phase, car.fire_time), (1, 100));
        assert!(!car.handling.rocket_used);

        let mut buffer = Buffer::default();
        draw_flame(&mut buffer, &mut car, &flames, &mut phase, 102);
        assert_eq!(buffer.pixel(142, 109), 0);
        car.handling.rocket_used = true;
        draw_flame(&mut buffer, &mut car, &flames, &mut phase, 103);
        assert_eq!(buffer.pixel(142, 109), 4);
        assert_eq!(phase, 1);
        car.handling.rocket_used = true;
        draw_flame(&mut buffer, &mut car, &flames, &mut phase, 104);
        assert_eq!((phase, car.fire_time), (0, 104));
    }

    /// In a widescreen race a rocket burning in the columns the original does not show still
    /// has its flame, but the phase all cars share must not turn for it: the next race starts
    /// from that phase, and the same race would leave another one than in 4:3.
    #[test]
    fn a_flame_beside_the_original_s_view_shows_and_leaves_the_phase() {
        let flames = [vec![3; FLAME * FLAME * 24], vec![4; FLAME * FLAME * 24]];
        let mut car = rocket_car();
        (car.screen, car.shift) = ([400, 100], 52);
        let mut phase = 0;
        let mut buffer = Buffer::new(Layout::new(424));
        draw_flame(&mut buffer, &mut car, &flames, &mut phase, 100);
        assert_eq!(buffer.pixel(392, 109), 4, "its picture by the timer");
        assert_eq!((phase, car.fire_time), (0, 0));
        // A little further left the original's view has it whole.
        car.screen = [370, 100];
        car.handling.rocket_used = true;
        draw_flame(&mut buffer, &mut car, &flames, &mut phase, 100);
        assert_eq!(phase, 0, "310 to 326: over the edge in the original");
        car.screen = [350, 100];
        car.handling.rocket_used = true;
        draw_flame(&mut buffer, &mut car, &flames, &mut phase, 100);
        assert_eq!((phase, car.fire_time), (1, 100));
    }

    /// A wreck burning beside the original's view flickers there, and its fire waits where the
    /// original leaves it.
    #[test]
    fn a_fire_beside_the_original_s_view_burns_by_the_timer() {
        let fire: Vec<u8> = (0..8u8).flat_map(|k| [k + 1; FLAME * FLAME]).collect();
        let mut car = rocket_car();
        car.screen = [400, 100];
        let mut buffer = Buffer::new(Layout::new(424));
        let mut shown = Vec::new();
        for now in [0, 3, 6, 24] {
            draw_fire_beside(&mut buffer, &car, &fire, now);
            shown.push(buffer.pixel(392, 92));
        }
        assert_eq!(shown, [1, 2, 3, 1]);
        assert_eq!((car.fire, car.fire_time), (0, 0));
    }

    /// A wreck burns over its sprite: the fire's pictures one after another, the next 3 ticks
    /// of the timer after the last move, round again after the eighth.
    #[test]
    fn a_wreck_burns_through_its_fires_pictures() {
        let fire: Vec<u8> = (0..8u8).flat_map(|k| [k + 1; FLAME * FLAME]).collect();
        let mut car = rocket_car();
        let mut buffer = Buffer::default();
        draw_fire(&mut buffer, &mut car, &fire, 100);
        assert_eq!(buffer.pixel(142, 92), 1);
        assert_eq!(buffer.pixel(157, 107), 1);
        assert_eq!(buffer.pixel(158, 107), 0);
        assert_eq!((car.fire, car.fire_time), (1, 100));
        draw_fire(&mut buffer, &mut car, &fire, 102);
        assert_eq!((car.fire, buffer.pixel(142, 92)), (1, 2));
        let mut pictures = Vec::new();
        for now in 103..130 {
            draw_fire(&mut buffer, &mut car, &fire, now);
            pictures.push(car.fire);
        }
        assert_eq!(&pictures[..1], &[2]);
        assert!(pictures.contains(&7) && pictures.contains(&0));
        assert!(pictures.iter().all(|&k| k < 8));
    }
}
