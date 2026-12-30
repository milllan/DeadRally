//! The ghost of a practice race (DeadRally's, docs/design/2026-12-28-practice-design.md): the best
//! practice lap's drive, a see-through car that is at each tick of the lap under way where that
//! lap was after as many, and the lap under way as it is driven, which may become the next ghost.
//! It is a picture and nothing else: no car, so nothing can touch it.

use deadrally_gamedata::car_pictures::{LAMP, SHADOW};
use deadrally_gamedata::drive::{Drive, MARKS, MOST_TICKS, Place};
use deadrally_gamedata::image::Palette;

use super::buffer::{Buffer, HEIGHT};
use super::cars::FRAME;
use super::driving::{Car, direction_of};
use super::laps::Time;

/// The colour it is seen in, a pale ice blue no track and no driver has, and the entries it has
/// for that: the second driver's, who is not in a practice, so the headlights and the shadows turn
/// them as they turn a car's.
pub(super) const COLOUR: [u8; 3] = [20, 46, 62];
const RAMP: std::ops::RangeInclusive<u8> = 25..=34;
/// The entries of the car it is made from: the first driver's colour, and black.
const PAINT: std::ops::RangeInclusive<u8> = 15..=24;

/// It comes in so many ticks as a lap starts, and is gone so many after its own lap is over,
/// rolling on as it was.
const COMES: i32 = 10;
const GOES: i32 = 30;

/// The zone of the circuit's `zones` where place `mark` for a gap is: a quarter of the way round,
/// the half and three quarters. The zones are as good as evenly spaced on every circuit, and the
/// last one's start is the finish line.
fn zone_of(mark: usize, zones: i32) -> i32 {
    ((mark as i32 + 1) * zones + 2) / 4
}

/// The lap under way, as it is driven.
#[derive(Debug, Default)]
pub(super) struct Lap {
    places: Vec<Place>,
    marks: [Option<u16>; MARKS],
}

impl Lap {
    /// Where `car` is after `tick` ticks of the lap.
    pub(super) fn at(&mut self, tick: i32, car: &Car) {
        let place = [car.x, car.y, car.angle];
        // One past what is kept says that the lap is too long.
        let tick = usize::try_from(tick).unwrap_or(0).min(MOST_TICKS + 1);
        if self.places.len() <= tick {
            // The clock runs on in the help, where the car stands.
            let stood = self.places.last().copied().unwrap_or(place);
            self.places.resize(tick + 1, stood);
        }
        self.places[tick] = place;
    }

    /// The place for a gap that `car` has just come to after `tick` ticks, for the first time in
    /// the lap, if it has.
    pub(super) fn mark(&mut self, tick: i32, car: &Car, zones: i32) -> Option<usize> {
        let mark = self.marks.iter().position(Option::is_none)?;
        (car.zone >= zone_of(mark, zones)).then(|| {
            self.marks[mark] = Some(u16::try_from(tick).unwrap_or(u16::MAX));
            mark
        })
    }

    /// The drive of the lap, which is over, and nothing driven of the next.
    pub(super) fn finish(&mut self) -> Option<Drive> {
        let lap = std::mem::take(self);
        Drive::new(&lap.places, lap.marks.map(Option::unwrap_or_default))
    }
}

/// The best practice lap, driven again.
#[derive(Debug)]
pub(super) struct Ghost {
    pub(super) time: Time,
    /// The lap's ticks to each of the places for a gap.
    pub(super) marks: [u16; MARKS],
    places: Vec<Place>,
}

impl Ghost {
    pub(super) fn new(time: Time, drive: &Drive) -> Ghost {
        Ghost {
            time,
            marks: drive.marks(),
            places: drive.places(),
        }
    }

    /// Where it is after `tick` ticks of a lap, and how much of it shows, from 0 to 1.
    pub(super) fn at(&self, tick: i32) -> Option<(Place, f32)> {
        let last = self.places.len() as i32 - 1;
        let over = tick - last;
        if over <= 0 {
            let place = self.places.get(usize::try_from(tick).ok()?)?;
            return Some((*place, ((tick + 1) as f32 / COMES as f32).min(1.0)));
        }
        let end = *self.places.last()?;
        let before = self.places[usize::try_from(last - 1).unwrap_or(0)];
        let on = |axis: usize| end[axis] + (end[axis] - before[axis]) * over as f32;
        (over < GOES).then(|| ([on(0), on(1), end[2]], 1.0 - over as f32 / GOES as f32))
    }
}

/// How the colours of the player's car, and of the ground in the original's picture, show as the
/// ghost's.
#[derive(Clone, Debug)]
pub(super) struct Look {
    /// For each entry of a car's picture the ghost's; 0 for what is clear and for the shadow.
    pub(super) shades: [u8; 256],
    /// How bright each entry of the palette is, and for each brightness the ghost's entry nearest
    /// to it.
    bright: [u8; 256],
    nearest: [u8; 256],
}

impl Look {
    pub(super) fn new(palette: &Palette) -> Look {
        let bright = palette.0.map(|[r, g, b]| {
            let parts = 30 * u32::from(r) + 59 * u32::from(g) + 11 * u32::from(b);
            (parts * 255 / 6_300).min(255) as u8
        });
        let nearest = std::array::from_fn(|light| {
            let off = |entry: &u8| usize::from(bright[usize::from(*entry)]).abs_diff(light);
            RAMP.min_by_key(off).unwrap_or(*RAMP.start())
        });
        let shades = std::array::from_fn(|entry| match entry as u8 {
            0 | SHADOW => 0,
            LAMP => *RAMP.start(),
            paint if PAINT.contains(&paint) => paint - PAINT.start() + RAMP.start(),
            _ => nearest[usize::from(bright[entry])],
        });
        Look {
            shades,
            bright,
            nearest,
        }
    }

    /// The ghost at (`x`, `y`) of the original's picture, facing as `place` says: two fifths of
    /// the car's brightness and three of the ground's, in the ghost's colour. `sprites` are the
    /// player's car's.
    pub(super) fn draw(&self, buffer: &mut Buffer, sprites: &[u8], (x, y): (i32, i32), angle: f32) {
        const SIDE: usize = 40;
        let layout = buffer.layout();
        let picture = usize::try_from(direction_of(f64::from(angle))).unwrap_or(0);
        let picture = sprites.get(picture * FRAME..).unwrap_or(&[]);
        for (row, line) in (y - 20..).zip(picture.chunks(SIDE).take(SIDE)) {
            if !(0..HEIGHT as i32).contains(&row) {
                continue;
            }
            for (column, &pixel) in (x - 20..).zip(line) {
                let shade = usize::from(self.shades[usize::from(pixel)]);
                if shade != 0 {
                    buffer.change(layout.at(column, row), |ground| {
                        let of = |entry: usize| u32::from(self.bright[entry]);
                        let light = (3 * of(usize::from(ground)) + 2 * of(shade)) / 5;
                        self.nearest[light as usize]
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::buffer::Layout;
    use super::super::hd::tests::car;
    use super::*;

    /// A lap straight down in `ticks`, 3 pixels a tick, over the line at the last.
    fn lap(ticks: i32) -> Lap {
        let mut lap = Lap::default();
        for tick in 0..=ticks {
            lap.at(tick, &car((200.0, 100.0 + 3.0 * tick as f32), 180.0));
        }
        lap
    }

    fn ghost(ticks: i32) -> Ghost {
        Ghost::new([0, 1, 0], &lap(ticks).finish().unwrap())
    }

    /// The ghost is the race against the clock made visible: a tick of the best lap for a tick of
    /// this one. After its line it rolls on and fades, it does not stop dead or vanish.
    #[test]
    fn the_ghost_is_where_the_lap_was_after_as_many_ticks() {
        let ghost = ghost(70);
        for tick in [COMES, 40, 70] {
            let place = [200.0, 100.0 + 3.0 * tick as f32, 180.0];
            assert_eq!(ghost.at(tick), Some((place, 1.0)));
        }
        let shows = |tick| ghost.at(tick).map_or(0.0, |(_, shows)| shows);
        assert!((0..COMES).all(|tick| shows(tick) > 0.0 && shows(tick) <= shows(tick + 1)));
        assert!((70..70 + GOES).all(|tick| shows(tick) > shows(tick + 1)));
        assert_eq!(ghost.at(80).unwrap().0, [200.0, 340.0, 180.0], "rolls on");
        assert_eq!(ghost.at(70 + GOES), None);
    }

    /// In the help the car stands and the lap's clock runs on: the drive has to stand as long, or
    /// the ghost would be home before its time.
    #[test]
    fn a_drive_is_as_long_as_its_time() {
        let mut lap = lap(10);
        lap.at(500, &car((200.0, 133.0), 180.0));
        let places = lap.finish().unwrap().places();
        assert_eq!(places.len(), 501);
        assert_eq!((places[10], places[499]), (places[11], places[10]));
        assert_eq!(places[500], [200.0, 133.0, 180.0]);
        assert!(lap.places.is_empty(), "the next lap begins with nothing");
        lap.at(i32::MAX, &car((200.0, 133.0), 180.0));
        assert_eq!(lap.finish(), None, "too long to keep");
    }

    /// Three places a lap on every circuit, none at the line, each told once: also when the car
    /// has gone back over one and comes to it again.
    #[test]
    fn a_lap_has_three_places_for_a_gap() {
        // As many zones as the tracks have.
        for zones in [17, 20, 21, 22, 24, 28, 30, 31] {
            let mut lap = Lap::default();
            let mut car = car((200.0, 100.0), 0.0);
            let mut told = Vec::new();
            for zone in (0..zones).chain(zones / 4..zones) {
                car.zone = zone;
                told.extend(lap.mark(zone * 50, &car, zones).map(|mark| (mark, zone)));
            }
            assert_eq!(told.len(), 3, "{told:?}");
            for (mark, zone) in told {
                let off = zone as f32 / zones as f32 - (mark + 1) as f32 / 4.0;
                assert!(off.abs() < 0.03, "{mark} of {zones} at {zone}");
            }
        }
    }

    /// In the original's picture the ground still shows through it, by its brightness, and it is
    /// in its own colour, whatever the ground's is; its shadow and what is clear are not there.
    #[test]
    fn the_original_s_picture_shows_the_ground_through_it() {
        let mut palette = Palette::BLACK;
        for (entry, colour) in palette.0.iter_mut().enumerate() {
            *colour = [(entry / 4) as u8; 3];
        }
        for (step, entry) in RAMP.enumerate() {
            palette.0[usize::from(entry)] = [2 * step as u8, 5 * step as u8, 7 * step as u8];
        }
        let look = Look::new(&palette);
        assert_eq!((look.shades[0], look.shades[usize::from(SHADOW)]), (0, 0));
        assert_eq!((look.shades[15], look.shades[24]), (25, 34));
        // The first picture: paint, but for a shadow in its first row.
        let mut sprite = vec![20; FRAME];
        sprite[..40].fill(SHADOW);
        let mut buffer = Buffer::new(Layout::ORIGINAL);
        for y in 0..200 {
            let ground: Vec<u8> = (0..320).map(|x| if x < 200 { 60 } else { 220 }).collect();
            buffer.copy(Layout::ORIGINAL.at(0, y), &ground);
        }
        look.draw(&mut buffer, &sprite, (200, 100), 0.0);
        assert_eq!(
            [(180, 80), (180, 120)].map(|(x, y)| buffer.pixel(x, y)),
            [60, 60]
        );
        let (dark, light) = (buffer.pixel(190, 100), buffer.pixel(210, 100));
        assert!(RAMP.contains(&dark) && RAMP.contains(&light) && dark < light);
    }
}
