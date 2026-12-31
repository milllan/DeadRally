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

    fn tell(&mut self, lines: Rc<[Line]>, shown: i32) {
        self.teller.tell(Told::Rules(lines), shown);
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
        } else if let Some(&slot) = new.last() {
            let name = String::from_utf8_lossy(&self.drivers[slot].name);
            let how = if self.cars[slot].out > 0 {
                "OUT"
            } else {
                "WRECKED"
            };
            let line = Line {
                text: format!("{name} {how}"),
                row: UNDER,
                big: false,
                tone: Tone::Same,
            };
            self.rules.tell(Rc::new([line]), OUT_SHOWN);
        } else if self.rules.danger == Some(self.player) {
            let tone = if self.rules.lit() {
                Tone::Slower
            } else {
                Tone::Same
            };
            self.rules
                .tell(on_top("LAST", "OUT AT THE LINE", tone), PULSE);
        } else if self.rules.rules == Rules::LastStanding
            && self.rules.stands(self.player) > TOLD_AFTER
        {
            let lines = on_top("DRIVE ON", "WHO HIDES LOSES HEALTH", Tone::Slower);
            self.rules.tell(lines, PULSE);
        } else if self.rules.rules == Rules::LastStanding {
            let left = WEARS_FROM - self.rules.clock;
            if left % SECOND == 0 && (0..=COUNTED * SECOND).contains(&left) {
                let lines = if left > 0 {
                    let seconds = (left / SECOND).to_string();
                    on_top(&seconds, "UNTIL ALL CARS LOSE HEALTH", Tone::Slower)
                } else {
                    on_top("FIGHT", "ALL CARS LOSE 1% A SECOND", Tone::Slower)
                };
                self.rules
                    .tell(lines, if left > 0 { SECOND } else { OUT_SHOWN });
            }
        }
    }
}
