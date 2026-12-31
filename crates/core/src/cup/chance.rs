//! What wins a cup before its last race, in words: worked out from all the ways that race can end, by
//! the cup's own table.

use super::{Cup, DRIVERS, Places, RACES};

/// What a driver who comes in a place needs of the others there: of the ones on these places on the
/// grid, to come in these places in the race or not to. There is no other need in any cup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Need {
    Nothing,
    Comes(usize, i32),
    Both([(usize, i32); 2]),
    Not(usize, i32),
}

/// What it begins with, while it is open.
const SAYS: &str = "FOR THE CUP: ";
const ORDINALS: [&str; DRIVERS] = ["1ST", "2ND", "3RD", "4TH"];

fn ordinal(place: i32) -> &'static str {
    ORDINALS[place as usize - 1]
}

/// All 24 ways a race can end.
fn ends() -> impl Iterator<Item = Places> {
    let all = (0..DRIVERS.pow(DRIVERS as u32)).map(|number| {
        std::array::from_fn(|slot| (number / DRIVERS.pow(slot as u32) % DRIVERS) as i32 + 1)
    });
    all.filter(|places: &Places| (1..=DRIVERS as i32).all(|place| places.contains(&place)))
}

impl Need {
    /// The words for it of a driver who comes in `place`, the shortest first.
    fn words(self, place: i32, name: &impl Fn(usize) -> String) -> Vec<String> {
        let with = |(other, at): (usize, i32)| format!("{} {}", name(other), ordinal(at));
        let (short, long) = match self {
            Need::Nothing => (None, String::new()),
            Need::Comes(other, at) => {
                let short = match (place, at) {
                    (2, 1) => Some(format!(" BEHIND {}", name(other))),
                    (3, 4) => Some(format!(" AHEAD OF {}", name(other))),
                    _ => None,
                };
                (short, format!(" WITH {}", with((other, at))))
            }
            Need::Both([one, two]) => (None, format!(" WITH {} AND {}", with(one), with(two))),
            Need::Not(other, at) => {
                let ahead = (place, at) == (2, 1);
                let short = ahead.then(|| format!(" AHEAD OF {}", name(other)));
                (short, format!(" WITH {} NOT {}", name(other), ordinal(at)))
            }
        };
        short.into_iter().chain([long]).collect()
    }
}

impl Cup {
    /// Whether the driver on the grid's place `slot` wins the cup when its last race ends so.
    fn won_with(&self, slot: usize, places: Places) -> bool {
        let mut cup = self.clone();
        cup.race_over(places);
        cup.table()[0] == slot
    }

    /// What the driver on the grid's place `slot` needs if they come in `place`; none if they lose
    /// the cup then however the others come.
    fn need(&self, slot: usize, place: i32) -> Option<Need> {
        let own: Vec<Places> = ends().filter(|end| end[slot] == place).collect();
        let mut won = own.clone();
        won.retain(|&end| self.won_with(slot, end));
        let others = (0..DRIVERS).filter(|&other| other != slot);
        // Each of the others in each place left, the best place first.
        let places = (1..=DRIVERS as i32).filter(|&at| at != place);
        let pairs: Vec<(usize, i32)> = places
            .flat_map(|at| others.clone().map(move |other| (other, at)))
            .collect();
        let always = pairs
            .iter()
            .filter(|(other, at)| won.iter().all(|end| end[*other] == *at));
        let always: Vec<_> = always.copied().collect();
        match always[..] {
            _ if won.is_empty() => None,
            _ if won.len() == own.len() => Some(Need::Nothing),
            // Who comes between the first and the last of the three follows.
            [first, _, last] => Some(Need::Both([first, last])),
            [(other, at), ..] => Some(Need::Comes(other, at)),
            [] => {
                let never = |(other, at): &&(usize, i32)| won.iter().all(|end| end[*other] != *at);
                let (other, at) = *pairs.iter().find(never)?;
                Some(Need::Not(other, at))
            }
        }
    }

    /// Before the last race, what makes the driver on the grid's place `slot` the cup's winner, the
    /// others by their `name`.
    pub(crate) fn what_wins(&self, slot: usize, name: impl Fn(usize) -> String) -> Option<String> {
        if self.raced() + 1 != RACES {
            return None;
        }
        // The places with the same words together.
        let mut ways: Vec<(Vec<i32>, String)> = Vec::new();
        for place in 1..=DRIVERS as i32 {
            let Some(need) = self.need(slot, place) else {
                continue;
            };
            let mut words = need.words(place, &name);
            match ways.last_mut() {
                Some((places, before)) if words.contains(before) => places.push(place),
                _ => ways.push((vec![place], words.swap_remove(0))),
            }
        }
        match &ways[..] {
            [] => return Some("THE CUP IS OUT OF REACH".to_owned()),
            [(places, words)] if places.len() == DRIVERS && words.is_empty() => {
                return Some("THE CUP IS YOURS ALREADY".to_owned());
            }
            _ => {}
        }
        let ways = ways.iter().map(|(places, words)| {
            let [first, last] = [places[0], places[places.len() - 1]];
            let place = match (first, last) {
                (1, 1) => return format!("WIN{words}"),
                (1, 3) => "3RD OR BETTER".to_owned(),
                (first, last) if first == last => ordinal(first).to_owned(),
                (first, last) => format!("{} OR {}", ordinal(first), ordinal(last)),
            };
            format!("{place}{words}")
        });
        let ways = ways.collect::<Vec<_>>().join(", OR ");
        // "Win, or come 2nd"; but "1st or 2nd".
        let ways = ways.replacen(", OR ", ", OR COME ", usize::from(ways.starts_with("WIN")));
        Some(format!("{SAYS}{ways}"))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::cup::Cup;

    const NAMES: [&str; DRIVERS] = ["GREG PECK", "DARK RYDER", "LEE VICE", "THE PLAYER"];
    const PLAYER: usize = 3;

    /// Whether a race that ends so is one of those `said`, read as a player reads it.
    fn is_said(said: &str, places: Places) -> bool {
        let place = |word: &str| ORDINALS.iter().position(|&ordinal| ordinal == word);
        let place = |word: &str| place(word).expect("a place") as i32 + 1;
        let own = places[PLAYER];
        let of = |name: &str| places[NAMES.iter().position(|&one| one == name).expect("a name")];
        match said {
            "THE CUP IS OUT OF REACH" => return false,
            "THE CUP IS YOURS ALREADY" => return true,
            _ => {}
        }
        let said = said.strip_prefix(SAYS).expect("what for");
        said.split(", OR ").any(|way| {
            let way = way.strip_prefix("COME ").unwrap_or(way);
            let at = [" WITH ", " AHEAD OF ", " BEHIND "]
                .iter()
                .find_map(|word| way.find(word));
            let (come, needs) = way.split_at(at.unwrap_or(way.len()));
            let comes = match come.split_once(" OR ") {
                None if come == "WIN" => own == 1,
                None => own == place(come),
                Some((last, "BETTER")) => own <= place(last),
                Some((one, other)) => own == place(one) || own == place(other),
            };
            comes
                && if let Some(other) = needs.strip_prefix(" AHEAD OF ") {
                    own < of(other)
                } else if let Some(other) = needs.strip_prefix(" BEHIND ") {
                    own > of(other)
                } else if let Some(needs) = needs.strip_prefix(" WITH ") {
                    needs.split(" AND ").all(|need| {
                        let (who, at) = need.rsplit_once(' ').expect("who comes where");
                        match who.strip_suffix(" NOT") {
                            Some(who) => of(who) != place(at),
                            None => of(who) == place(at),
                        }
                    })
                } else {
                    true
                }
        })
    }

    /// All cups there can be before their last race, one for each four numbers of points.
    fn cups() -> BTreeMap<[i32; DRIVERS], Cup> {
        let mut cups = BTreeMap::new();
        for first in ends() {
            for second in ends() {
                for third in ends() {
                    let cup = Cup {
                        circuits: [0; RACES],
                        seasons: false,
                        raced: vec![first, second, third],
                    };
                    cups.entry(std::array::from_fn(|slot| cup.points(slot)))
                        .or_insert(cup);
                }
            }
        }
        cups
    }

    /// Who does what the line says has the cup, and who does not has not: in every cup, for each of
    /// the 24 ways its last race can end, by the cup's own table.
    #[test]
    fn what_wins_the_cup_is_true_however_the_last_race_ends() {
        assert_eq!(ends().count(), 24);
        let name = |slot: usize| NAMES[slot].to_owned();
        let mut all = std::collections::BTreeSet::new();
        for (points, cup) in cups() {
            let said = cup.what_wins(PLAYER, name).expect("a last race");
            for end in ends() {
                let mut over = cup.clone();
                over.race_over(end);
                let won = over.table()[0] == PLAYER;
                assert_eq!(is_said(&said, end), won, "{points:?}, {end:?}: {said}");
            }
            all.insert(said);
        }
        for said in [
            "THE CUP IS OUT OF REACH",
            "THE CUP IS YOURS ALREADY",
            "FOR THE CUP: WIN, OR COME 2ND AHEAD OF LEE VICE",
        ] {
            assert!(all.contains(said), "{said}");
        }
    }

    /// Only the last race is there to win it with.
    #[test]
    fn it_is_said_before_the_last_race_alone() {
        let mut cup = Cup {
            circuits: [0; RACES],
            seasons: true,
            raced: Vec::new(),
        };
        for race in 0..=RACES {
            let said = cup.what_wins(PLAYER, |_| String::new());
            assert_eq!(said.is_some(), race == RACES - 1, "after {race}");
            cup.race_over([1, 2, 3, 4]);
        }
    }
}
