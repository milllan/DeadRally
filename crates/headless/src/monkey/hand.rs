//! What the monkey presses, from its seed and what it sees: it walks the menus, drives races or
//! has them driven, and now and then does anything at all.

use deadrally_core::Key;

use super::Chance;
use super::act::{Act, FILES, Harm};
use super::host::Host;

/// The keys of the menus, the usual ones more often.
const MENU: [(Key, u32); 21] = [
    (Key::Enter, 30),
    (Key::Down, 18),
    (Key::Up, 8),
    (Key::Left, 8),
    (Key::Right, 8),
    (Key::Escape, 5),
    (Key::Space, 4),
    (Key::P, 3),
    (Key::R, 4),
    (Key::S, 4),
    (Key::C, 3),
    (Key::M, 3),
    (Key::T, 3),
    (Key::N, 3),
    (Key::Y, 3),
    (Key::F2, 2),
    (Key::F3, 1),
    (Key::F1, 1),
    (Key::Tab, 1),
    (Key::Backspace, 1),
    (Key::A, 1),
];
/// Those of the pages of the races outside the campaign, where Enter starts one.
const PAGE: [(Key, u32); 13] = [
    (Key::Enter, 12),
    (Key::Left, 10),
    (Key::Right, 10),
    (Key::Up, 10),
    (Key::Down, 14),
    (Key::R, 14),
    (Key::S, 14),
    (Key::C, 8),
    (Key::M, 5),
    (Key::T, 5),
    (Key::N, 5),
    (Key::P, 1),
    (Key::Escape, 2),
];
/// Those of them without the one that leaves.
const PAGE_ONWARD: usize = 12;
/// The menus' keys that lead on; a car too broken for a race is taken back to the shop and repaired.
const ONWARD: [(Key, u32); 9] = [
    (Key::Enter, 30),
    (Key::Escape, 2),
    (Key::R, 2),
    (Key::Down, 4),
    (Key::Up, 4),
    (Key::Left, 4),
    (Key::Right, 4),
    (Key::Y, 1),
    (Key::A, 1),
];
/// The ways from the main menu to the Quick Race, to the practice and on with a campaign: Escape goes to
/// a menu's last row.
const WAYS: [&[Key]; 3] = [
    &[Key::Escape, Key::Up, Key::Up, Key::Up, Key::Up, Key::Enter],
    &[
        Key::Escape,
        Key::Up,
        Key::Up,
        Key::Up,
        Key::Up,
        Key::Up,
        Key::Enter,
        Key::Escape,
        Key::Up,
        Key::Up,
        Key::Enter,
    ],
    &[
        Key::Escape,
        Key::Up,
        Key::Up,
        Key::Up,
        Key::Up,
        Key::Up,
        Key::Up,
        Key::Enter,
    ],
];
/// The words the original's shop knows.
const WORDS: [&[Key]; 4] = [
    &[Key::D, Key::R, Key::A, Key::W],
    &[Key::D, Key::R, Key::O, Key::O, Key::L],
    &[Key::D, Key::R, Key::I, Key::V, Key::E],
    &[Key::D, Key::R, Key::O, Key::P],
];
/// Those of a race besides the wheel: gun, mines, turbo, horn, and what turns its picture and sound.
const RACE: [Key; 24] = [
    Key::LeftCtrl,
    Key::LeftAlt,
    Key::LeftShift,
    Key::Space,
    Key::RightCtrl,
    Key::RightAlt,
    Key::RightShift,
    Key::Tab,
    Key::F2,
    Key::F3,
    Key::F4,
    Key::F5,
    Key::F6,
    Key::F7,
    Key::F8,
    Key::F9,
    Key::F10,
    Key::F11,
    Key::K,
    Key::M,
    Key::N,
    Key::T,
    Key::G,
    Key::Backspace,
];
/// What a player with the 3D view on may press in a race at any moment, as much as all else.
const WITH_VIEW: [Key; 14] = [
    Key::P,
    Key::F1,
    Key::F4,
    Key::F5,
    Key::F11,
    Key::N,
    Key::M,
    Key::Tab,
    Key::Backspace,
    Key::Escape,
    Key::Enter,
    Key::Space,
    Key::G,
    Key::F7,
];
/// The windows it plays in, some of no use to anybody.
const WINDOWS: [(u32, u32); 12] = [
    (2560, 1600),
    (1920, 1080),
    (1366, 768),
    (1280, 960),
    (1281, 801),
    (640, 480),
    (3440, 1440),
    (5120, 1440),
    (900, 1600),
    (333, 222),
    (1, 1),
    (0, 0),
];

/// How a race is driven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wheel {
    /// By the computer to its end, or until the player gives up.
    Computer,
    /// By keys held at random, the car mostly going on.
    Random,
    /// By nobody.
    Nobody,
}

pub struct Hand {
    chance: Chance,
    /// Whether it plays things through: races, cups and campaigns to their ends, and seldom anything
    /// else.
    calm: bool,
    /// The keys down and when each comes up.
    down: Vec<(Key, u32)>,
    /// The next key of the walk through the menus, and how long the hand waits between two.
    next: u32,
    pace: u32,
    /// What is left of a word being typed.
    word: &'static [Key],
    race: Option<(Wheel, u32)>,
    /// Whether V shows something.
    views: bool,
}

impl Hand {
    pub fn new(seed: u32, views: bool) -> Hand {
        Hand {
            chance: Chance::new(u64::from(seed) << 8 | 1),
            calm: super::is_calm(seed),
            down: Vec::new(),
            next: 0,
            pace: 12,
            word: &[],
            race: None,
            views,
        }
    }

    /// The acts before the next tick.
    pub fn acts(&mut self, host: &Host) -> Vec<Act> {
        let tick = host.tick;
        let mut acts = Vec::new();
        self.down.retain(|&(key, until)| {
            if until <= tick {
                acts.push(Act::Key {
                    key,
                    pressed: false,
                });
            }
            until > tick
        });
        if host.home.is_none() {
            if host.game.is_racing() {
                if self.views {
                    self.view(tick, &mut acts);
                }
                self.drive(host, &mut acts);
            } else {
                self.race = None;
                self.walk(tick, &host.screen, &mut acts);
            }
            self.anything(tick, &mut acts);
        }
        self.look(&mut acts);
        acts
    }

    fn one(&mut self, count: u32) -> bool {
        self.chance.below(count) == 0
    }

    fn press(&mut self, key: Key, tick: u32, ticks: u32, acts: &mut Vec<Act>) {
        self.down.retain(|&(down, _)| down != key);
        self.down.push((key, tick + ticks));
        acts.push(Act::Key { key, pressed: true });
    }

    /// One of `keys` by their weights.
    fn one_of(&mut self, keys: &[(Key, u32)]) -> Key {
        let mut at = self
            .chance
            .below(keys.iter().map(|(_, weight)| weight).sum());
        let key = keys.iter().find(|&&(_, weight)| {
            let here = at < weight;
            at = at.saturating_sub(weight);
            here
        });
        key.expect("within the sum").0
    }

    /// Through the menus, a key at a time and now and then two in one tick.
    fn walk(&mut self, tick: u32, screen: &str, acts: &mut Vec<Act>) {
        if tick < self.next {
            return;
        }
        if let Some((&key, rest)) = self.word.split_first() {
            (self.word, self.next) = (rest, tick + 5);
            return self.press(key, tick, 2, acts);
        }
        if self.one(40) {
            self.pace = [3, 6, 12, 25, 60][self.chance.below(5) as usize];
        }
        self.next = tick + 1 + self.chance.below(2 * self.pace);
        if screen.starts_with("Shop") && self.one(50) {
            self.word = WORDS[self.chance.below(4) as usize];
        }
        if screen.starts_with("Main") && self.one(if self.calm { 2 } else { 10 }) {
            self.word = WAYS[self.chance.below(3) as usize];
        }
        let page = screen.starts_with("QuickRace") || screen.starts_with("Practice");
        let keys = match (self.calm, page) {
            (false, false) => &MENU[..],
            (false, true) => &PAGE,
            (true, false) => &ONWARD,
            (true, true) => &PAGE[..PAGE_ONWARD],
        };
        for _ in 0..1 + u32::from(self.one(20)) {
            let key = self.one_of(keys);
            let held = if self.one(25) {
                40 + self.chance.below(120)
            } else {
                1 + self.chance.below(6)
            };
            self.press(key, tick, held, acts);
        }
    }

    fn drive(&mut self, host: &Host, acts: &mut Vec<Act>) {
        let tick = host.tick;
        let practice = host.screen.starts_with("Practice");
        if self.race.is_none() {
            let wheel = match self.chance.below(10) {
                _ if self.calm => Wheel::Computer,
                0..5 => Wheel::Computer,
                9 => Wheel::Nobody,
                _ => Wheel::Random,
            };
            if wheel == Wheel::Computer {
                acts.push(Act::Drive);
            }
            // Most of those driven come home; the others are given up some time.
            let whole = wheel == Wheel::Computer && (self.calm || !self.one(6));
            let gives_up = if practice {
                tick + 500 + self.chance.below(9_000)
            } else if whole {
                u32::MAX
            } else {
                tick + 100 + self.chance.below(5_000)
            };
            self.race = Some((wheel, gives_up));
        }
        let Some((wheel, gives_up)) = self.race else {
            return;
        };
        if host.game.track_view().is_none() {
            // Under a box, in the help, the intro or the end.
            if self.one(30) {
                let keys = [Key::Enter, Key::Space, Key::Enter, Key::N, Key::Y, Key::F1];
                let key = keys[self.chance.below(if self.calm { 4 } else { 6 }) as usize];
                self.press(key, tick, 5, acts);
            }
            return;
        }
        if tick >= gives_up && self.one(40) {
            self.press(Key::Escape, tick, 4, acts);
        }
        if wheel == Wheel::Random && self.one(12) {
            let key = match self.chance.below(10) {
                0..5 => Key::Up,
                5 => Key::Down,
                6 | 7 => Key::Left,
                _ => Key::Right,
            };
            let ticks = 5 + self.chance.below(if key == Key::Up { 200 } else { 30 });
            self.press(key, tick, ticks, acts);
        }
        if self.one(if self.calm { 600 } else { 60 }) {
            let key = RACE[self.chance.below(RACE.len() as u32) as usize];
            let ticks = 1 + self.chance.below(50);
            self.press(key, tick, ticks, acts);
        }
    }

    /// V, at any moment and again while the camera flies, films of what comes after it and after the keys
    /// that stop a race or turn its look, and of a race's start.
    fn view(&mut self, tick: u32, acts: &mut Vec<Act>) {
        if self.race.is_none() {
            let film = if self.one(3) { 700 } else { 60 };
            acts.push(Act::Film(film));
        }
        if self.one(300) {
            for _ in 0..1 + self.chance.below(3) / 2 {
                self.press(Key::V, tick, 3, acts);
            }
            acts.push(Act::Film(20 + self.chance.below(200)));
        }
        if self.one(500) {
            let key = WITH_VIEW[self.chance.below(WITH_VIEW.len() as u32) as usize];
            self.press(key, tick, 3, acts);
            acts.push(Act::Film(20 + self.chance.below(200)));
        }
    }

    /// Whatever there is, at any moment. V is left out but in a word, as [`Hand::view`] has it.
    fn anything(&mut self, tick: u32, acts: &mut Vec<Act>) {
        if self.calm && !self.one(12) {
            return;
        }
        if self.one(250) {
            for _ in 0..1 + self.chance.below(2) {
                let key = Key::ALL[self.chance.below(Key::ALL.len() as u32) as usize];
                if key != Key::V {
                    let ticks = self.chance.below(80);
                    self.press(key, tick, ticks, acts);
                }
            }
        }
        if self.one(600) {
            let what = self.chance.below(7) as u8;
            let value = match what {
                4 | 5 => [i16::MIN, -13_000, 0, 13_000, i16::MAX][self.chance.below(5) as usize],
                _ => self.chance.below(2) as i16,
            };
            acts.push(Act::Pad { what, value });
        }
        if self.one(1_500) {
            acts.push(Act::Away(self.one(4)));
        }
        if self.one(1_500) {
            let (width, height) = WINDOWS[self.chance.below(WINDOWS.len() as u32) as usize];
            acts.push(Act::Window(width, height));
        }
        if self.one(6_000) {
            acts.push(Act::Day(20_261_231 + self.chance.below(3)));
        }
        if self.one(12_000) {
            acts.push(Act::Home);
        }
        if self.one(5_000) {
            let harm = match self.chance.below(6) {
                0 => None,
                1 => Some(Harm::Gone),
                2 => Some(Harm::Old),
                3 => Some(Harm::Back),
                _ => Some(Harm::Cut(self.chance.below(1_000) as u16)),
            };
            // The slots of the quick and the automatic save are those most used.
            let file = match self.chance.below(3) {
                0 => 7 + self.chance.below(2),
                _ => self.chance.below(FILES as u32),
            };
            let harm = harm.map(|harm| (file as usize, harm));
            // One or two settings, seldom any others.
            let bits = |hand: &mut Hand| 1u16 << hand.chance.below(14);
            let settings = bits(self) | bits(self);
            acts.push(Act::Start { settings, harm });
        }
    }

    /// A frame now and then, and some right after a key.
    fn look(&mut self, acts: &mut Vec<Act>) {
        let pressed = acts.iter().any(|act| {
            matches!(
                act,
                Act::Key { pressed: true, .. } | Act::Window(..) | Act::Start { .. }
            )
        });
        if self.one(if pressed { 6 } else { 60 }) {
            for _ in 0..1 + self.chance.below(2) {
                acts.push(Act::Frame(self.chance.below(100) as u8));
            }
        }
    }
}
