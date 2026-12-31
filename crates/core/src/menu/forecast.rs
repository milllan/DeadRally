//! The sky of a race without a campaign (docs/design/2026-12-31-wet-road-design.md): what S chooses on
//! the Quick Race's page, and how that page and the Four Seasons Cup's say it, in words and with a
//! small picture. And the setting that gives each race of the campaign another sky, as a look alone.

use deadrally_gamedata::Sky;

use super::Menu;
use super::personal_best::STEP_SOUND;
use crate::canvas::{Canvas, at};
use crate::race::mixed;

/// What a Quick Race is to have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Forecast {
    Is(Sky),
    /// One of the four, another each time.
    Surprise,
}

impl Default for Forecast {
    fn default() -> Forecast {
        Forecast::Is(Sky::Day)
    }
}

impl Forecast {
    /// The one after it, round and round.
    pub(super) fn next(self) -> Forecast {
        match self {
            Forecast::Is(Sky::Storm) => Forecast::Surprise,
            Forecast::Is(sky) => Forecast::Is(sky.next()),
            Forecast::Surprise => Forecast::default(),
        }
    }

    /// In a line.
    pub(super) fn text(self) -> &'static [u8] {
        match self {
            Forecast::Is(Sky::Day) => b"BY DAY",
            Forecast::Is(Sky::Night) => b"BY NIGHT",
            Forecast::Is(Sky::Rain) => b"RAIN, WET ROAD",
            Forecast::Is(Sky::Storm) => b"STORM, WET ROAD",
            Forecast::Surprise => b"SURPRISE SKY",
        }
    }

    /// Whether the road is known to be wet.
    pub(super) fn is_wet(self) -> bool {
        matches!(self, Forecast::Is(sky) if sky.is_wet())
    }
}

/// The name of `sky` in the menus' large letters.
pub(super) fn large_name(sky: Sky) -> &'static [u8] {
    match sky {
        Sky::Day => b"Day",
        Sky::Night => b"Night",
        Sky::Rain => b"Rain",
        Sky::Storm => b"Storm",
    }
}

/// The road under `sky`, as the cup says it.
pub(super) fn road(sky: Sky) -> &'static [u8] {
    if sky.is_wet() {
        b"WET ROAD"
    } else {
        b"DRY ROAD"
    }
}

/// The small pictures' size.
const ACROSS: usize = 17;
const DOWN: usize = 15;
/// Their colours in the menus' palette: `o` and `O` the sun's, `w` and `g` white and grey, `b` water.
fn entry(letter: u8) -> Option<u8> {
    Some(match letter {
        b'o' => 244,
        b'O' => 253,
        b'w' => 14,
        b'g' => 9,
        b'b' => 46,
        _ => return None,
    })
}

const SUN: [&[u8; ACROSS]; DOWN] = [
    b"........o........",
    b"........o........",
    b"..o...........o..",
    b"...o...ooo...o...",
    b".....ooOOOoo.....",
    b".....oOOOOOo.....",
    b"....oOOOOOOOo....",
    b"oo..oOOOOOOOo..oo",
    b"....oOOOOOOOo....",
    b".....oOOOOOo.....",
    b".....ooOOOoo.....",
    b"...o...ooo...o...",
    b"..o...........o..",
    b"........o........",
    b"........o........",
];
const MOON: [&[u8; ACROSS]; DOWN] = [
    b".......wwww......",
    b".....wwww........",
    b"....wwww......w..",
    b"...wwww..........",
    b"...wwww..........",
    b"..wwww......w....",
    b"..wwww...........",
    b"..wwww...........",
    b"..wwwww.........w",
    b"..wwwww..........",
    b"...wwwwww.....w..",
    b"...wwwwwwwwwww...",
    b"....wwwwwwwww....",
    b"......wwwww......",
    b".................",
];
const CLOUD: [&[u8; ACROSS]; 8] = [
    b"......wwww.......",
    b"....wwwwwwww.....",
    b"...wwwwwwwwwww...",
    b"..wwwwwwwwwwwww..",
    b".wwwwwwwwwwwwwww.",
    b".wwwwwwwwwwwwwww.",
    b"ggwwwwwwwwwwwwwgg",
    b".ggggggggggggggg.",
];
const DROPS: [&[u8; ACROSS]; 7] = [
    b".................",
    b"...b....b....b...",
    b"...b....b....b...",
    b"..b....b....b....",
    b".....b....b......",
    b".....b....b......",
    b"....b....b.......",
];
const BOLT: [&[u8; ACROSS]; 7] = [
    b"........OOO......",
    b"..b....OOO...b...",
    b"..b...OOOOO..b...",
    b".b......OO..b....",
    b"....b..OO........",
    b"....b.OO...b.....",
    b"...b..O....b.....",
];

/// The rows of the picture of `sky`.
fn picture(sky: Sky) -> impl Iterator<Item = &'static [u8; ACROSS]> {
    let (above, below): (&[&[u8; ACROSS]], &[&[u8; ACROSS]]) = match sky {
        Sky::Day => (&SUN, &[]),
        Sky::Night => (&MOON, &[]),
        Sky::Rain => (&CLOUD, &DROPS),
        Sky::Storm => (&CLOUD, &BOLT),
    };
    above.iter().chain(below).copied()
}

/// The picture of `sky` with its middle at (`x`, `y`).
pub(super) fn draw(canvas: &mut Canvas, sky: Sky, (x, y): (usize, usize)) {
    let (left, top) = (x - ACROSS / 2, y - DOWN / 2);
    for (down, row) in picture(sky).enumerate() {
        for (across, &letter) in row.iter().enumerate() {
            if let Some(entry) = entry(letter) {
                canvas.fill(at(left + across, top + down), 1, 1, entry);
            }
        }
    }
}

impl Menu {
    /// The next sky, S on the Quick Race's page.
    pub(super) fn step_sky(&mut self) {
        self.quick_race.sky = self.quick_race.sky.next();
        // What the page has of the last race was one under another.
        self.quick_race.result.clear();
        self.sound(STEP_SOUND);
    }

    /// What the page says of the sky: after its race also what a surprise turned out to be, as the
    /// next one is another.
    pub(super) fn quick_forecast(&self) -> Vec<u8> {
        let raced = self.quick_race.raced_under;
        let raced = raced.filter(|_| !self.quick_race.result.is_empty());
        match (self.quick_race.sky, raced) {
            (Forecast::Surprise, Some(sky)) => {
                [b"SURPRISE: ", &large_name(sky).to_ascii_uppercase()[..]].concat()
            }
            (chosen, _) => chosen.text().to_vec(),
        }
    }

    /// The sky of the race that starts now: a cup's own, if it has one, or the page's. None is the one
    /// the player has set for all races, as an ordinary cup's.
    pub(super) fn sky_of_quick_race(&mut self) -> Option<Sky> {
        if self.cup.shows {
            let cup = self.cup.cup.as_ref()?;
            return cup.sky(cup.raced());
        }
        let sky = match self.quick_race.sky {
            Forecast::Is(sky) => sky,
            Forecast::Surprise => {
                let seed = self.campaign.rand.state() ^ self.ticks;
                let number = self.quick_race.rand(seed).next();
                Sky::ALL[number as usize % Sky::ALL.len()]
            }
        };
        self.quick_race.raced_under = Some(sky);
        Some(sky)
    }

    /// The sky of the campaign's next race on `circuit` when each is to have its own: any but the
    /// last one's. The campaign's `rand()` is only looked at. None is the one the player has set.
    pub(super) fn sky_of_campaign_race(&mut self, circuit: usize) -> Option<Sky> {
        if !(self.changes_sky && self.has_hd_extras()) {
            return None;
        }
        let mut left = Sky::ALL.to_vec();
        left.retain(|&sky| Some(sky) != self.last_sky);
        let number = mixed(self.campaign.rand.state() as i32, circuit as i32);
        let sky = left[number as usize % left.len()];
        self.last_sky = Some(sky);
        Some(sky)
    }
}
