//! What "Continue" in an HD game's main menu goes on with (docs/design/2026-12-31-today-design.md):
//! a line at the foot from the very save that row loads. The driver's name is on the row itself.

use deadrally_gamedata::save_game::SaveGame;

use super::Menu;
use super::slots::player_of;
use crate::campaign::{DRIVER_BYTES, DRIVERS, Driver};

/// The player's car, their place and wins, and how their points stand to the best other driver's;
/// none when `game` has numbers there that no game comes to.
fn line(game: &SaveGame, cars: &[Vec<u8>]) -> Option<String> {
    let player = player_of(game)?;
    let car = cars.get(usize::try_from(player.car).ok()?)?;
    let (rank, wins) = (player.rank, player.wins);
    if !(1..=DRIVERS as i32).contains(&rank) || !(0..10_000).contains(&wins) {
        return None;
    }
    let records = game
        .drivers
        .as_chunks::<DRIVER_BYTES>()
        .0
        .iter()
        .enumerate();
    let others = records.filter(|(at, _)| *at != usize::from(game.driver_id));
    let best = others.map(|(_, record)| Driver::from_bytes(record).points);
    let ahead = i64::from(player.points) - i64::from(best.max()?);
    if ahead.abs() >= 10_000 {
        return None;
    }
    let points = |points: i64| if points == 1 { "point" } else { "points" };
    let stands = match ahead {
        0 => "level with the leader".to_owned(),
        1.. => format!("{ahead} {} ahead", points(ahead)),
        _ => format!("{} {} to the leader", -ahead, points(-ahead)),
    };
    let races = if wins == 1 { "race" } else { "races" };
    let car = String::from_utf8_lossy(car);
    Some(format!("{car}, rank {rank}, {wins} {races} won, {stands}."))
}

impl Menu {
    /// That line, while the highlight is on the row and the game shows what is at stake.
    pub(super) fn continue_explained(&self) -> Option<String> {
        let chosen = self.continues() && self.main.selected == 0 && self.shows_stakes();
        let game = SaveGame::decode(self.autosave_file().filter(|_| chosen)?);
        line(&game, &self.assets.menu.texts.hall_of_fame.cars)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadrally_gamedata::save_game::NAME_BYTES;

    /// A game whose player is driver 2 of three with these points, the other 17 with none.
    fn game(points: [i32; 3], (rank, wins): (i32, i32)) -> SaveGame {
        let mut drivers = [Driver::default(); DRIVERS];
        for (driver, points) in drivers.iter_mut().zip(points) {
            driver.points = points;
        }
        (drivers[2].car, drivers[2].rank, drivers[2].wins) = (1, rank, wins);
        SaveGame {
            driver_id: 2,
            use_weapons: 1,
            difficulty: 0,
            name: [0; NAME_BYTES],
            drivers: drivers
                .iter()
                .flat_map(|driver| driver.to_bytes())
                .collect(),
        }
    }

    /// Who comes back the day after reads how their own game stands, and nothing it does not say:
    /// a damaged one has no line, and stops nothing.
    #[test]
    fn the_line_says_how_the_saved_game_stands() {
        let cars = [b"Vagabond".to_vec(), b"Dervish".to_vec()];
        let line = |points, place| line(&game(points, place), &cars);
        let says = |points, place, text: &str| assert_eq!(line(points, place).unwrap(), text);
        says(
            [90, 100, 77],
            (3, 12),
            "Dervish, rank 3, 12 races won, 23 points to the leader.",
        );
        says(
            [99, 100, 99],
            (2, 1),
            "Dervish, rank 2, 1 race won, 1 point to the leader.",
        );
        says(
            [100, 3, 100],
            (1, 0),
            "Dervish, rank 1, 0 races won, level with the leader.",
        );
        says(
            [90, 100, 104],
            (1, 30),
            "Dervish, rank 1, 30 races won, 4 points ahead.",
        );
        assert_eq!(line([90, 100, 77], (0, 12)), None);
        assert_eq!(line([90, 100, 77], (3, -1)), None);
        assert_eq!(line([90, 100, i32::MIN], (3, 1)), None);
    }
}
