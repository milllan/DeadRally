//! What Continue goes on with, and today's drive (docs/design/2026-12-31-today-design.md), on the
//! synthetic assets, whose races do not load: the host's file stands in for a lap driven.

use deadrally_core::medals::{Goals, Medal};
use deadrally_gamedata::practice::{AS_SOLD, PracticeBest};
use deadrally_gamedata::today::TodaysDrive;

use super::game_page::foot;
use super::*;

const DAY: u32 = 20_261_231;

/// A lap that wins `medal` on `circuit` with `car` as it is sold, and no better one.
fn keep(best: &mut PracticeBest, circuit: usize, car: usize, medal: Medal) {
    let time = Goals::of(circuit, car, 0, 0).time(medal);
    best.keep_lap(circuit, AS_SOLD + car, time, None);
}

/// A game on `day` with these laps and the drive kept from before, on the practice's page.
fn practising(day: Option<u32>, best: &PracticeBest, kept: Option<TodaysDrive>) -> Game {
    let mut game = Game::new(assets(), common::config());
    game.set_hd_race(true);
    game.set_free_races(true);
    game.set_practice_best(best.clone());
    game.set_today(day);
    game.set_todays_drive(kept);
    run(&mut game, MENU_SHOWN);
    to_the_practice(&mut game);
    game
}

fn to_the_practice(game: &mut Game) {
    for key in [Key::Enter, Key::Up, Key::Up, Key::Enter] {
        step(game, key);
    }
    run(game, 120);
}

fn drive(game: &mut Game) -> Option<TodaysDrive> {
    TodaysDrive::parse(&game.take_todays_drive()?)
}

/// The place T leads to on the page with all medals.
fn t_goes_to(game: &mut Game) -> (usize, usize) {
    step(game, Key::M);
    step(game, Key::T);
    let place = chosen(game);
    step(game, Key::Escape);
    run(game, 20);
    place
}

/// The box at the top left of the practice's page and the line under it.
fn word(game: &Game) -> Vec<u8> {
    let rows = game.frame().pixels.chunks(640).skip(90).take(38);
    rows.flat_map(|row| row[40..302].to_vec()).collect()
}

/// The drive's place there.
fn place(drive: TodaysDrive) -> (usize, usize) {
    let order = assets().menu.texts.hall_of_fame.circuit_order.clone();
    let page = order
        .iter()
        .position(|&circuit| usize::from(circuit) == drive.circuit);
    (page.unwrap_or(order.len()), drive.car)
}

#[test]
fn continue_says_what_it_goes_on_with_in_hd_while_it_is_chosen() {
    // The line is there from the start, where the row is chosen, and goes with it; without HD or
    // with the stakes off the panel is the original's.
    let game_with = |hd: bool, stakes: bool| {
        let mut game = Game::new(assets(), common::config());
        game.save_itself(Some(autosaved()));
        game.set_stakes(stakes);
        game.set_hd_race(hd);
        run(&mut game, MENU_SHOWN);
        game
    };
    let mut game = game_with(true, true);
    assert!(foot(&game) > 1, "the save's line");
    step(&mut game, Key::Down);
    assert_eq!(foot(&game), 1, "the original's word");
    step(&mut game, Key::Up);
    assert!(foot(&game) > 1);
    for (hd, stakes) in [(false, true), (true, false)] {
        assert_eq!(foot(&game_with(hd, stakes)), 1);
    }
}

/// The test game as the automatic save of an earlier start.
fn autosaved() -> Vec<u8> {
    [saved_game(), b"DRAS".to_vec(), vec![0; 15]].concat()
}

#[test]
fn todays_drive_stays_the_same_until_it_is_won_and_the_next_day_has_another() {
    let mut best = PracticeBest::default();
    let mut game = practising(Some(DAY), &best, None);
    let todays = drive(&mut game).expect("one for the day");
    assert_eq!(todays.day, DAY);
    assert!(drive(&mut game).is_none(), "written once");
    let without = game.frame().pixels.to_vec();
    step(&mut game, Key::T);
    run(&mut game, 20);
    let there = game.frame().pixels.to_vec();
    let (at_it, away) = (word(&game), without[..].chunks(640).skip(90).take(38));
    let away: Vec<u8> = away.flat_map(|row| row[40..302].to_vec()).collect();
    assert_ne!(at_it, away);
    // The word is the shown page's, however the player leaves the place and comes to it.
    for (key, back) in [(Key::Left, Key::Right), (Key::Down, Key::Up)] {
        step(&mut game, key);
        assert!(word(&game) == away, "{key:?} leaves it");
        step(&mut game, back);
        assert!(word(&game) == at_it, "{back:?} comes back");
    }
    step(&mut game, Key::M);
    assert_eq!(chosen(&game), place(todays), "where T on the page led");
    step(&mut game, Key::Escape);
    run(&mut game, 20);

    // Other medals won and a new start: another choice now, but the day has its drive.
    for circuit in 0..19 {
        if circuit != todays.circuit {
            keep(&mut best, circuit, todays.car, Medal::Bronze);
        }
    }
    let mut again = practising(Some(DAY), &best, Some(todays));
    assert!(drive(&mut again).is_none());
    assert_eq!(t_goes_to(&mut again), place(todays));

    // Won: T is no key any more, and the page says something else.
    keep(&mut best, todays.circuit, todays.car, Medal::Bronze);
    let mut won = practising(Some(DAY), &best, Some(todays));
    assert!(drive(&mut won).is_none(), "none after it the same day");
    let done = won.frame().pixels.to_vec();
    assert!(done != without && done != there);
    step(&mut won, Key::T);
    run(&mut won, 20);
    assert!(won.frame().pixels == done);

    // Past midnight the page stays as it is; the next time it opens there is another drive.
    won.set_today(Some(DAY + 1));
    run(&mut won, 5);
    assert!(drive(&mut won).is_none());
    step(&mut won, Key::Escape);
    run(&mut won, 120);
    step(&mut won, Key::Enter);
    run(&mut won, 120);
    let next = drive(&mut won).expect("the next day's");
    assert_eq!(next.day, DAY + 1);
    assert_ne!(place(next), place(todays));
}

#[test]
fn without_a_day_or_a_gold_to_win_the_pages_have_no_drive() {
    // As the core starts, and for who has won everything: the pages as they were before there was
    // one, and T no key on either.
    let mut all = PracticeBest::default();
    for circuit in 0..19 {
        for car in 0..6 {
            keep(&mut all, circuit, car, Medal::Gold);
        }
    }
    let yesterdays = TodaysDrive {
        day: DAY - 1,
        circuit: 3,
        car: 2,
        medal: 0,
    };
    let mut with = practising(Some(DAY), &all, Some(yesterdays));
    let mut without = practising(None, &all, None);
    for key in [Key::T, Key::M, Key::T] {
        assert!(with.frame().pixels == without.frame().pixels, "{key:?}");
        for game in [&mut with, &mut without] {
            step(game, key);
            assert!(drive(game).is_none());
        }
    }
    assert!(with.frame().pixels == without.frame().pixels);
}
