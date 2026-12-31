//! What the race's rules say to the player: at its start what they are, who is in danger, who is out
//! and how it ended for the player, and the last car standing's countdown.

use std::rc::Rc;

use super::super::Race;
use super::super::told::{Line, Told, Tone};
use super::{Referee, Rules, SECOND, TOLD_AFTER, WEARS_FROM, runs};

/// The rows of what the rules say: at the view's top, the larger line first, and under a lap's
/// time; and how long an end and a car's end are told.
const TOP: [i32; 2] = [8, 21];
const UNDER: i32 = 31;
const END_SHOWN: i32 = 1000;
const OUT_SHOWN: i32 = 210;
/// How long the driver in danger is shown so, and then not, in ticks.
const PULSE: i32 = 12;
/// How long it is told that every car loses its health now.
const DRAIN_SHOWN: i32 = 210;
/// The seconds counted down before the cars wear out.
const COUNTED: i32 = 10;

impl Rules {
    /// What the race's start says of them, and of a `wet` road, short enough to end before the start's
    /// lights.
    pub(in crate::race) fn opening(self, wet: bool) -> Option<Rc<[Line]>> {
        let (name, how) = match self {
            Rules::Laps => return wet.then(wet_road),
            Rules::Knockout => ("KNOCKOUT", "LAST CAR IS OUT"),
            Rules::MineRun => ("MINE RUN", "SIX MINES, NO GUNS"),
            Rules::LastStanding => ("LAST CAR", "STILL RUNNING WINS"),
        };
        let lines = on_top(name, how, Tone::Same);
        if !wet {
            return Some(lines);
        }
        let wet = Line {
            text: if self == Rules::Knockout {
                "WET ROAD, TWO MINES EACH".to_owned()
            } else {
                "WET ROAD".to_owned()
            },
            row: UNDER,
            big: false,
            tone: Tone::Same,
        };
        Some(lines.iter().cloned().chain([wet]).collect())
    }
}

/// What is said of a wet road.
pub(in crate::race) fn wet_road() -> Rc<[Line]> {
    on_top("WET ROAD", "KEEP OUT OF THE PUDDLES", Tone::Same)
}

/// A large line at the view's top and a small one under it.
fn on_top(large: &str, small: &str, tone: Tone) -> Rc<[Line]> {
    let line = |text: &str, row: i32, big: bool| Line {
        text: text.to_owned(),
        row,
        big,
        tone: if big { tone } else { Tone::Same },
    };
    Rc::new([line(large, TOP[0], true), line(small, TOP[1], false)])
}

impl Referee {
    /// Who is in danger, while that is lit.
    pub(in crate::race) fn alarmed(&self) -> Option<usize> {
        self.danger.filter(|_| self.lit())
    }

    fn lit(&self) -> bool {
        self.clock / PULSE % 2 == 0
    }

    /// Whether what they say is where a lap's time shows.
    pub(in crate::race) fn on_top(&self) -> bool {
        let telling = self.teller.telling();
        matches!(telling, Some(Told::Rules(lines)) if lines[0].row < UNDER)
    }

    /// Whether every car loses its health and the player has not been told so for long enough.
    fn drain_to_tell(&self) -> bool {
        self.rules == Rules::LastStanding
            && self.clock >= WEARS_FROM
            && (self.drain_told).is_none_or(|at| self.clock - at < DRAIN_SHOWN)
    }

    fn tell(&mut self, lines: Rc<[Line]>, shown: i32) {
        self.teller.tell(Told::Rules(lines), shown);
    }
}

impl Referee {
    /// What a `player` still in the race is told: whose car has just gone out, else what they are in
    /// for themselves.
    fn tell_running(&mut self, gone: Option<String>, player: usize) {
        if let Some(text) = gone {
            if self.drain_to_tell() {
                // This has its place, so all of it comes again after.
                self.drain_told = None;
            }
            let line = Line {
                text,
                row: UNDER,
                big: false,
                tone: Tone::Same,
            };
            self.tell(Rc::new([line]), OUT_SHOWN);
        } else if self.danger == Some(player) {
            let tone = if self.lit() { Tone::Slower } else { Tone::Same };
            self.tell(on_top("LAST", "OUT AT THE LINE", tone), PULSE);
        } else if self.drain_to_tell() {
            if self.drain_told.is_none() && self.teller.telling().is_none() {
                self.drain_told = Some(self.clock);
                let lines = on_top("FIGHT", "HEALTH DRAINS", Tone::Slower);
                self.tell(lines, DRAIN_SHOWN);
            }
        } else if self.rules != Rules::LastStanding {
            // The others have no clock.
        } else if self.stands(player) > TOLD_AFTER {
            let lines = on_top("DRIVE ON", "WHO HIDES LOSES HEALTH", Tone::Slower);
            self.tell(lines, PULSE);
        } else {
            let left = WEARS_FROM - self.clock;
            if left % SECOND == 0 && (1..=COUNTED * SECOND).contains(&left) {
                let seconds = (left / SECOND).to_string();
                let lines = on_top(&seconds, "UNTIL HEALTH DRAINS", Tone::Slower);
                self.tell(lines, SECOND);
            }
        }
    }
}

impl Race {
    /// Who is out, that the player is, has won or is last, and how long until the cars wear out.
    pub(super) fn tell_rules(&mut self) {
        let new: Vec<usize> = self.wrecks.iter().skip(self.rules.told).copied().collect();
        self.rules.told = self.wrecks.len();
        let player = &self.cars[self.player];
        // Of the last two wrecked at once one is the first.
        if new.contains(&self.player) && player.place > 1 {
            let place = ["1ST", "2ND", "3RD", "4TH"][(player.place - 1).clamp(0, 3) as usize];
            let lines = on_top("YOU ARE OUT", &format!("YOU CAME {place}"), Tone::Slower);
            self.rules.tell(lines, END_SHOWN);
        } else if !runs(player) {
            // They know how it ended for them.
            if player.place == 1 && !new.is_empty() {
                let lines = on_top("YOU WIN", "ALL OTHERS ARE OUT", Tone::Faster);
                self.rules.tell(lines, END_SHOWN);
            }
        } else {
            let gone = new.last().map(|&slot| {
                let name = String::from_utf8_lossy(&self.drivers[slot].name);
                let out = self.cars[slot].out > 0;
                format!("{name} {}", if out { "OUT" } else { "WRECKED" })
            });
            self.rules.tell_running(gone, self.player);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRAINS: &str = "HEALTH DRAINS";

    /// What a last car standing says in the ticks from a second before its cars wear out, with
    /// somebody wrecked at each of `wrecks`, in ticks from then, and a player who gets no further
    /// when they hide.
    fn said(wrecks: &[i32], hides: bool) -> Vec<String> {
        let mut rules = Referee {
            rules: Rules::LastStanding,
            clock: WEARS_FROM - SECOND - 1,
            gone: vec![(0, 0)],
            ..Referee::default()
        };
        let ticks = -SECOND..1000;
        let said = ticks.map(|tick| {
            rules.teller.wait(1);
            rules.clock += 1;
            if !hides {
                rules.gone[0].1 = rules.clock;
            }
            let gone = wrecks
                .contains(&tick)
                .then(|| "LEE VICE WRECKED".to_owned());
            rules.tell_running(gone, 0);
            match rules.teller.telling() {
                Some(Told::Rules(lines)) => lines[lines.len() - 1].text.clone(),
                _ => String::new(),
            }
        });
        said.collect()
    }

    /// Whoever is wrecked as the cars begin to wear out, or while that is said, and whether the player
    /// is told to drive on: they learn that their health drains, for as long as ever, and at once
    /// when nothing else is said.
    #[test]
    fn that_the_health_drains_is_always_said() {
        let at = |said: &[String]| said.iter().position(|text| text == DRAINS);
        let begins = SECOND as usize;
        assert_eq!(at(&said(&[], false)), Some(begins));
        for hides in [false, true] {
            for wrecks in [&[][..], &[0], &[-60], &[1], &[-1, 100], &[100, 400], &[209]] {
                let said = said(wrecks, hides);
                let whole = said
                    .chunk_by(|a, b| a == b)
                    .filter(|same| same[0] == DRAINS && same.len() == DRAIN_SHOWN as usize);
                assert_eq!(whole.count(), 1, "{wrecks:?}, hides: {hides}");
                let last = wrecks.iter().fold(0, |last, &wreck| last.max(wreck)) as usize;
                assert!(
                    at(&said) <= Some(begins + last + OUT_SHOWN as usize),
                    "{wrecks:?}"
                );
            }
        }
    }
}
