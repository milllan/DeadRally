//! What the monkey does, and how a list of it is written down and read back: a line for each, the
//! tick before which it comes and then the act.

use std::fmt;
use std::str::FromStr;

use deadrally_core::Key;

/// The game's files beside `dr.cfg`: the eight slots and the automatic save by their numbers, then
/// these.
pub const PRACTICE: usize = 9;
pub const CUPS: usize = 10;
pub const TODAY: usize = 12;
pub const CONFIG: usize = 13;
pub const FILES: usize = 14;

/// What has become of a file while the game was not running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Harm {
    Gone,
    /// As much of it left, in thousandths.
    Cut(u16),
    /// As an older version, or the original, wrote it.
    Old,
    /// The last whole one put in its place again.
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Key {
        key: Key,
        pressed: bool,
    },
    /// The gamepad: connected or not, a button (0 to 3) up or down, the stick's two axes.
    Pad {
        what: u8,
        value: i16,
    },
    /// The computer takes the wheel of the race under way, to its end.
    Drive,
    /// Escape alone from here on, until the main menu.
    Home,
    /// A frame so far between two ticks, in hundredths.
    Frame(u8),
    /// Every frame of a screen for so many ticks.
    Film(u32),
    /// The window's size.
    Window(u32, u32),
    Day(u32),
    Away(bool),
    /// The game closed and started again, with these settings turned and one file harmed.
    Start {
        settings: u16,
        harm: Option<(usize, Harm)>,
    },
}

/// An act before the tick after so many.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timed {
    pub tick: u32,
    pub act: Act,
}

impl fmt::Display for Timed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", self.tick)?;
        match self.act {
            Act::Key { key, pressed: true } => write!(f, "down {key:?}"),
            Act::Key {
                key,
                pressed: false,
            } => write!(f, "up {key:?}"),
            Act::Pad { what, value } => write!(f, "pad {what} {value}"),
            Act::Drive => write!(f, "drive"),
            Act::Home => write!(f, "home"),
            Act::Frame(hundredths) => write!(f, "frame {hundredths}"),
            Act::Film(ticks) => write!(f, "film {ticks}"),
            Act::Window(width, height) => write!(f, "window {width} {height}"),
            Act::Day(day) => write!(f, "day {day}"),
            Act::Away(away) => write!(f, "away {}", u8::from(away)),
            Act::Start { settings, harm } => {
                write!(f, "start {settings}")?;
                match harm {
                    None => Ok(()),
                    Some((file, Harm::Gone)) => write!(f, " {file} gone"),
                    Some((file, Harm::Cut(left))) => write!(f, " {file} cut {left}"),
                    Some((file, Harm::Old)) => write!(f, " {file} old"),
                    Some((file, Harm::Back)) => write!(f, " {file} back"),
                }
            }
        }
    }
}

impl FromStr for Timed {
    type Err = String;

    fn from_str(line: &str) -> Result<Timed, String> {
        let wrong = || format!("not an act of the monkey's: {line}");
        let number = |word: &str| word.parse::<u32>().map_err(|_| wrong());
        let key = |name: &str| {
            let mut keys = Key::ALL.iter().copied();
            keys.find(|key| format!("{key:?}") == name)
                .ok_or_else(wrong)
        };
        let words: Vec<&str> = line.split_whitespace().collect();
        let (&tick, words) = words.split_first().ok_or_else(wrong)?;
        let act = match *words {
            ["down", name] => Act::Key {
                key: key(name)?,
                pressed: true,
            },
            ["up", name] => Act::Key {
                key: key(name)?,
                pressed: false,
            },
            ["pad", what, value] => Act::Pad {
                what: number(what)? as u8,
                value: value.parse().map_err(|_| wrong())?,
            },
            ["drive"] => Act::Drive,
            ["home"] => Act::Home,
            ["frame", hundredths] => Act::Frame(number(hundredths)? as u8),
            ["film", ticks] => Act::Film(number(ticks)?),
            ["window", width, height] => Act::Window(number(width)?, number(height)?),
            ["day", day] => Act::Day(number(day)?),
            ["away", away] => Act::Away(number(away)? != 0),
            ["start", settings, ref harm @ ..] => {
                let harm = match *harm {
                    [] => None,
                    [file, "gone"] => Some((file, Harm::Gone)),
                    [file, "cut", left] => Some((file, Harm::Cut(number(left)? as u16))),
                    [file, "old"] => Some((file, Harm::Old)),
                    [file, "back"] => Some((file, Harm::Back)),
                    _ => return Err(wrong()),
                };
                let harm = harm.map(|(file, harm)| Ok::<_, String>((number(file)? as usize, harm)));
                let harm = harm.transpose()?;
                if harm.is_some_and(|(file, _)| file >= FILES) {
                    return Err(wrong());
                }
                Act::Start {
                    settings: number(settings)? as u16,
                    harm,
                }
            }
            _ => return Err(wrong()),
        };
        Ok(Timed {
            tick: number(tick)?,
            act,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fault is told by its list of acts: read back as others it could not be looked into.
    #[test]
    fn a_list_reads_back_as_written() {
        let start = |harm| Act::Start {
            settings: 513,
            harm,
        };
        let acts = [
            Act::Key {
                key: Key::KpEnter,
                pressed: true,
            },
            Act::Key {
                key: Key::Digit0,
                pressed: false,
            },
            Act::Pad {
                what: 5,
                value: -32_768,
            },
            Act::Drive,
            Act::Home,
            Act::Frame(99),
            Act::Film(300),
            Act::Window(2560, 1600),
            Act::Day(20_261_231),
            Act::Away(true),
            start(None),
            start(Some((8, Harm::Gone))),
            start(Some((PRACTICE, Harm::Cut(500)))),
            start(Some((CONFIG, Harm::Old))),
            start(Some((0, Harm::Back))),
        ];
        for (tick, act) in (7..).zip(acts) {
            let timed = Timed { tick, act };
            assert_eq!(timed.to_string().parse(), Ok(timed));
        }
        for wrong in [
            "",
            "7",
            "7 jump",
            "x home",
            "7 down Any",
            "7 start 1 14 old",
        ] {
            assert!(wrong.parse::<Timed>().is_err(), "{wrong}");
        }
    }
}
