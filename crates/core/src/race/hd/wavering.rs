//! The HD race's picture wavering while the effect power-up lasts (the original's is
//! [`super::super::waver`]'s): its view in squares, each pulled from a little beside its place, true
//! colours and all. Only the picture is pulled: the light on it and the water stay where they are.

use std::ops::Range;

use super::bands::Band;
use super::boards::BAR;
use super::picture::Picture;
use super::{HEIGHT, Hd, TIMES};
use crate::layer::{Pulled, SIDE, Square, pull};

/// The effect power-up's waves for a frame, right of column `left` of the original's: each
/// square of 2 of the original's pixels by its corner, in the original's pixels, and how far
/// from there it is pulled, in quarters of them; row after row, each from left to right. Between two
/// ticks they go with the status bar's edge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::race) struct Waves {
    pub(in crate::race) left: i32,
    pub(in crate::race) squares: Vec<((i32, i32), (i32, i32))>,
}

const _: () = assert!(SIDE == 2 * TIMES as usize);

impl Hd {
    /// The picture painted shown wavering. What no square goes to shows as it is; of the status bar,
    /// which stays from picture to picture, only the rows that have changed are taken anew.
    pub(super) fn waver(&mut self, waves: &Waves) {
        let view = self.left..self.width as i32;
        let slid = view.start - waves.left * TIMES;
        self.paints();
        self.as_painted = false;
        self.picture.layer.settle_rain(&self.helpers);
        self.shown.layer.begin_in_light_of(&self.picture.layer);
        let has_bar = view.start == BAR as i32;
        let changed = self.changed_since_wavering.take().filter(|_| has_bar);
        let first = if changed.is_some() { BAR } else { 0 };
        let picture = &self.picture;
        let layer = Pulled::new(&picture.layer);
        let inside = |(x, y): (i32, i32)| {
            let side = SIDE as i32;
            let across = x >= view.start && x + side <= view.end;
            (across && y >= 0 && y + side <= HEIGHT as i32).then_some((x as usize, y as usize))
        };
        self.helpers.each(self.shown.bands(), |band| {
            band.layer.empty(&(view.start as usize..picture.width));
            let rows = band.its_rows();
            for changed in changed.iter().flatten() {
                for y in changed.start.max(rows.start)..changed.end.min(rows.end) {
                    band.take_row((0, y), picture, y, 0..BAR);
                }
            }
            let mut pulled = Vec::with_capacity(picture.width / SIDE);
            for y in rows.step_by(SIDE) {
                let row_of = |at: i32| (at * TIMES) as usize;
                let squares = &waves.squares;
                let above = squares.partition_point(|&((_, at), _)| row_of(at) < y);
                let of_row = squares[above..].iter();
                pulled.clear();
                let mut done = first;
                for &((x, at), (dx, dy)) in of_row.take_while(|((_, at), _)| row_of(*at) == y) {
                    let (x, at) = (x * TIMES + slid, at * TIMES);
                    if x >= view.end {
                        break;
                    }
                    let to = x as usize;
                    // At the right side a square may be cut off as they slide.
                    let count = SIDE.min(picture.width - to);
                    band.stay(picture, y, done..to);
                    done = to + count;
                    match inside((x + dx, at + dy)) {
                        Some(from) => pulled.push(Square { x: to, count, from }),
                        None => band.blacken_part(y, to..done),
                    }
                }
                band.stay(picture, y, done..picture.width);
                band.pull((picture, &layer), y, &pulled);
            }
        });
        self.changed_since_wavering = has_bar.then(|| {
            let mut changed = changed.unwrap_or_default();
            changed.clear();
            changed
        });
    }
}

/// [`SIDE`] rows from row `y` of the picture on; the layer is empty where squares go.
impl Band<'_> {
    /// `columns` as `picture` has them.
    fn stay(&mut self, picture: &Picture, y: usize, columns: Range<usize>) {
        if columns.is_empty() {
            return;
        }
        for y in y..y + SIDE {
            self.take_row((columns.start, y), picture, y, columns.clone());
        }
    }

    /// `columns` black.
    fn blacken_part(&mut self, y: usize, columns: Range<usize>) {
        for y in y - self.top..y - self.top + SIDE {
            self.pixels[y * self.width..][columns.clone()].fill(0);
            self.layer.cover(y, columns.clone());
        }
    }

    /// These `squares` of `picture`, whose layer is `layer`, from left to right.
    fn pull(&mut self, (picture, layer): (&Picture, &Pulled), y: usize, squares: &[Square]) {
        let y = y - self.top;
        let to = &mut self.pixels[y * self.width..];
        pull(to, &picture.pixels, self.width, squares);
        self.layer.pull(y, squares, layer);
    }
}

#[cfg(test)]
mod tests {
    use deadrally_gamedata::image::{Image, Palette};
    use deadrally_gamedata::{RacePanel, Sky};

    use super::super::screens::tests::painted;
    use super::super::tests::{all_of, bar, car, frame, shown, smooth_or_not};
    use super::*;
    use crate::Frame;
    use crate::layer::{DAY, GROUND, Glow, OBJECT, Shading};
    use crate::race::buffer::Buffer;
    use crate::race::waver;
    use crate::share::Helping;
    use crate::share::tests::backwards;

    /// `picture` with its light and its drops worked out.
    fn settled(picture: &Picture) -> Picture {
        let mut picture = picture.clone();
        picture.layer.settle(&Helping::default());
        picture
    }

    /// The picture painted with its squares pulled one by one, each row of each by itself, over all
    /// of it: what the player sees, whichever way it is made.
    fn one_by_one(hd: &Hd, waves: &Waves) -> Picture {
        let picture = settled(&hd.picture);
        let mut shown = picture.clone();
        shown.left = hd.shown.left;
        let (width, height) = (hd.width as i32, HEIGHT as i32);
        let side = 2 * TIMES;
        for &((x, y), (dx, dy)) in &waves.squares {
            let (x, y) = (x * TIMES + hd.left - waves.left * TIMES, y * TIMES);
            if x >= width {
                continue;
            }
            let (from_x, from_y) = (x + dx, y + dy);
            let across = from_x >= hd.left && from_x + side <= width;
            let count = side.min(width - x) as usize;
            if across && from_y >= 0 && from_y + side <= height {
                let from = (from_x as usize, from_y as usize);
                shown.paint_part((&picture, from, (count, side as usize)), (x, y));
                continue;
            }
            for y in y as usize..(y + side) as usize {
                let columns = x as usize..x as usize + count;
                shown.pixels[y * hd.width..][columns.clone()].fill(0);
                shown.layer.cover(y, columns);
            }
        }
        shown
    }

    /// Walls with light and shade on them, lamps' light on the ground, shadows, soft edges and a map
    /// over the race's picture painted, all elsewhere each `tick`.
    fn paint_a_town(picture: &mut Picture, tick: usize) {
        for band in picture.bands() {
            let (top, strip) = (band.top, band.layer);
            strip.paint_evenly(Shading::new(-90.0, 0.05, 0.3));
            let shading = Shading::new(-40.0, 0.06, 0.5);
            for y in (0..band.pixels.len() / band.width).filter(|y| (top + y + tick) % 170 < 90) {
                let first = 270 + (3 * tick + y) % 300;
                strip.shade(y, first..first + 333, &shading);
            }
        }
        let layer = &mut picture.layer;
        layer.paint_as(OBJECT);
        for y in 0..HEIGHT {
            for (glow, x) in [(Glow::Fire, 300 + y / 3), (Glow::Lamps, 900 - y / 2)] {
                if (y + 5 * tick) % 130 < 40 {
                    layer.glow(glow, y, x..x + 70, |x, much| much.fill((x + y) as u8));
                }
            }
            layer.darken((y, 400 + (y + tick) % 90), &[1, 1, 0, 7, 1, 1, 1], 1, 99);
            layer.replace((1000 - y, y), &[[9, 70, 70], [0; 3], [8, 200, 120]]);
        }
        layer.paint_as(DAY);
        for y in 600..760 {
            layer.change(y, 1100..1240, |x, over| {
                over.fill([14, (x + y) as u8 & 127, 130]);
            });
        }
        // The last thing painted is another one from race to race.
        layer.paint_as([DAY, OBJECT, GROUND][tick % 3]);
    }

    /// The bar of the next frame, which is there, shows this speed.
    fn at_speed(hd: &mut Hd, speed: usize) {
        hd.next.pieces.pop();
        let mut now = shown();
        now.instruments.speed = speed;
        let original = bar(&now);
        hd.status_bar(now, original);
    }

    /// The palette's blue is `blue`.
    fn palette(blue: u8) -> Palette {
        Palette(std::array::from_fn(|entry| {
            [entry as u8 % 64, entry as u8 / 4, blue]
        }))
    }

    /// What a player sees of `picture` in this palette.
    fn seen(picture: &Picture, palette: &Palette) -> Vec<u8> {
        let mut rgba = vec![0; picture.pixels.len() * 4];
        let frame = Frame {
            width: picture.width as u32,
            height: HEIGHT as u32,
            pixels: &picture.pixels,
            palette: &palette.0,
            aspect: (16, 10),
            layer: Some(&picture.layer),
            painting: None,
            film: None,
            sides: None,
        };
        frame.write_rgba(&mut rgba);
        rgba
    }

    /// A race under this sky, on ground the weather knows.
    fn hd_under(sky: Sky, slick: bool) -> Hd {
        let mut hd = smooth_or_not(320, true);
        let all = |entry: u8| Image {
            width: 400,
            height: 300,
            pixels: vec![entry; 400 * 300],
        };
        hd.set_ground((&all(60), &all(5), &Palette::BLACK), Vec::new(), None);
        hd.set_slick(slick);
        hd.set_sky(sky);
        hd
    }

    /// As long as the waves take to come round, in both looks, whoever pulls which rows first, and
    /// while the status bar slides, the picture is the one whose squares are pulled one by one.
    fn all_waves_are_as_one_by_one(sky: Sky) {
        for slick in [false, true] {
            let mut hd = hd_under(sky, slick);
            let mut buffer = Buffer::default();
            let mut screen = vec![0; 320 * 200];
            let mut phase = 0;
            for tick in 0..120 {
                let left = [64, 64, 58, 62, 0][tick / 8 % 5];
                let at = (150.0 + tick as f32, 140.0);
                frame(&mut hd, car(at, 3.0 * tick as f32), |hd| {
                    hd.next.view.left = left;
                });
                at_speed(&mut hd, 3 * tick);
                buffer.hd = Some(Box::new(hd));
                let table = waver::Waves::default();
                waver::show(&mut screen, &mut buffer, &table, &mut phase, left);
                hd = *buffer.hd.take().expect("put there");
                let waves = hd.waves.take().expect("it wavers");
                hd.weather_goes_on();
                hd.draw_between(tick as f64 % 7.0 / 7.0);
                paint_a_town(&mut hd.picture, tick);
                let mut turned = hd.clone();
                turned.helpers = backwards();
                turned.shown = Picture::beside(BAR, hd.width, HEIGHT);
                turned.changed_since_wavering = None;
                hd.helpers = Helping::default();
                hd.waver(&waves);
                turned.waver(&waves);
                let of = format!("{sky:?}, slick {slick}, tick {tick}");
                assert!(hd.shown == turned.shown, "{of}: with helpers");
                let before = one_by_one(&hd, &waves);
                assert!(settled(&hd.shown) == before, "{of}");
                assert!(
                    seen(&hd.shown, &palette(9)) == seen(&before, &palette(9)),
                    "{of}: its colours"
                );
                assert!(hd.shown.pixels != hd.picture.pixels, "{of}: it wavers");
            }
            assert_eq!(phase, 0, "all of them");
        }
    }

    #[test]
    fn all_waves_by_day_are_as_one_by_one() {
        all_waves_are_as_one_by_one(Sky::Day);
    }

    #[test]
    fn all_waves_by_night_are_as_one_by_one() {
        all_waves_are_as_one_by_one(Sky::Night);
    }

    #[test]
    fn all_waves_in_rain_are_as_one_by_one() {
        all_waves_are_as_one_by_one(Sky::Rain);
    }

    #[test]
    fn all_waves_in_a_storm_are_as_one_by_one() {
        all_waves_are_as_one_by_one(Sky::Storm);
    }

    /// The status bar stays from picture to picture while the view wavers too, and so do its colours.
    /// Both are the bar's as it is now when the waves begin and end, after another screen, in another
    /// palette and as the sky or the panel changes: else it would show an old speed, or half of that screen.
    #[test]
    fn the_bar_beside_the_waves_is_as_it_is_now() {
        for sky in Sky::ALL {
            let mut hd = hd_under(sky, true);
            for tick in 0..30_usize {
                let wavers = tick % 10 > 4;
                frame(&mut hd, car((200.0, 150.0), 0.0), |_| {});
                at_speed(&mut hd, 7 * tick);
                let squares = vec![((100, 50), (3, -5))];
                hd.show(wavers.then_some(Waves { left: 64, squares }));
                let of = format!("{sky:?}, tick {tick}");
                let palette = palette(tick as u8 / 14);
                match tick {
                    // While it wavers: N, and another panel.
                    8 => hd.set_sky(sky.next()),
                    26 => hd.set_panel(RacePanel::Original),
                    _ => {}
                }
                for fraction in [0.2, 0.8] {
                    hd.draw_between(fraction);
                    if tick % 7 == 3 {
                        hd.show_tilted(45.0, false);
                        // Nobody asks for them while that shows.
                        hd.work_ahead(&palette);
                        hd.show_painted();
                    }
                    hd.work_ahead(&palette);
                    let on_screen = hd.on_screen();
                    let ahead = on_screen.layer.ahead(&palette.0).is_some();
                    assert!(ahead || tick % 14 == 0, "{of}: worked out");
                    // A copy has nothing that was worked out ahead.
                    let anew = seen(&on_screen.clone(), &palette);
                    assert!(seen(on_screen, &palette) == anew, "{of}: its colours");
                    if let Some(waves) = &hd.waves {
                        assert!(settled(&hd.shown) == one_by_one(&hd, waves), "{of}");
                    }
                }
            }
        }
    }

    /// While the effect power-up lasts, still waves show the picture as it is, a square pulled
    /// from outside is black, and nothing left of the view moves.
    #[test]
    fn the_wavering_view_pulls_its_squares_from_the_picture() {
        let mut hd = painted();
        let squares = vec![
            ((64, 0), (0, -1)),
            ((100, 50), (0, 0)),
            ((102, 50), (3, -5)),
        ];
        hd.left = 64 * TIMES;
        hd.waver(&Waves { left: 64, squares });
        let at = |picture: &[u8], x: usize, y: usize| picture[y * 1280 + x];
        assert_eq!(
            at(&hd.shown.pixels, 401, 201),
            at(&hd.picture.pixels, 401, 201)
        );
        assert_eq!(
            at(&hd.shown.pixels, 409, 201),
            at(&hd.picture.pixels, 412, 196)
        );
        assert_eq!(at(&hd.shown.pixels, 257, 1), 0);
        assert_eq!(at(&hd.shown.pixels, 255, 1), at(&hd.picture.pixels, 255, 1));
    }

    /// While the status bar slides, in or out, the waves begin at its edge as it is drawn: nothing
    /// of the bar wavers and nothing beside it stands still. Each square here is pulled from 4
    /// pixels to its left, so the first two columns of them are black.
    #[test]
    fn the_waves_go_with_the_sliding_bar_s_edge() {
        for (from, to) in [(56, 60), (64, 62), (2, 0), (0, 4)] {
            let mut hd = smooth_or_not(320, true);
            all_of(&mut hd, 1);
            let slide = |hd: &mut Hd, left: i32| {
                frame(hd, car((200.0, 150.0), 0.0), |hd| hd.next.view.left = left);
            };
            slide(&mut hd, from);
            let rows = (0..200).step_by(2);
            let squares = rows.flat_map(|y| (from..320).step_by(2).map(move |x| (x, y)));
            let squares = squares.map(|at| (at, (-4 * TIMES, 0))).collect();
            hd.show(Some(Waves {
                left: from,
                squares,
            }));
            slide(&mut hd, to);
            for fraction in [0.0, 0.3, 0.7, 1.0] {
                hd.draw_between(fraction);
                let edge = hd.left as u16;
                for y in [0, 333, 799] {
                    for x in 0..edge {
                        assert_eq!(hd.shown.pixel((x, y)), hd.picture.pixel((x, y)));
                    }
                    let beside = (edge..edge + 40).map(|x| hd.shown.pixel((x, y)).0);
                    let black = beside.take_while(|&entry| entry == 0).count();
                    assert_eq!(black, 16, "{from} to {to}, {fraction}");
                }
            }
        }
    }
}
