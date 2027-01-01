//! The cup of an HD game (docs/design/2026-12-31-cup-design.md): whole ones, won and lost, and the
//! campaign that knows nothing of them.

use deadrally_gamedata::cups::{CupKind, CupsWon};

use super::practice::{press, run, seen, without_a_game};
use super::quick_race::{abandon, close_the_box, start, to_the_page};
use super::*;

/// The one the good driver wins most cups with.
const CAR: usize = 3;

fn page(game: &Game) -> Vec<u8> {
    game.frame().pixels.to_vec()
}

/// From the main menu to the cup's page.
pub(super) fn to_the_cup(game: &mut Game) {
    to_the_page(game, CAR);
    press(game, Key::C);
    run(game, 20);
}

/// The next race, driven to its end by somebody who can.
fn race_well(game: &mut Game) {
    start(game);
    game.drive_player();
    for _ in 0..20_000 {
        game.tick();
        let car = seen(game).expect("a race");
        if car.finished || car.damage <= 0 {
            run(game, 700);
            return close_the_box(game);
        }
    }
    panic!("not home");
}

/// The next race given up, and the others home.
pub(super) fn give_up(game: &mut Game) {
    start(game);
    abandon(game);
    run(game, 150);
}

/// Cups driven well until one is won: what is given out to be kept is that one, with its car, once;
/// and as with a Quick Race nothing of the campaign is touched, nor any saved game or lap. Enter
/// alone leads from race to race and from cup to cup.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_cup_won_is_kept_and_nothing_else() {
    std::thread::scope(|scope| {
        for kind in CupKind::ALL {
            scope.spawn(move || a_cup_won_is_kept(kind));
        }
    });
}

fn a_cup_won_is_kept(kind: CupKind) {
    let mut game = without_a_game(None);
    game.set_smart_opponents(true);
    let mut before = CupsWon::default();
    before.won(4);
    // Those of the other kind stay apart.
    game.set_cups_won(kind, before);
    let traced = game.campaign_trace();
    to_the_cup(&mut game);
    if kind == CupKind::FourSeasons {
        press(&mut game, Key::C);
        run(&mut game, 20);
    }
    let won = (0..8).find_map(|_| {
        for race in 0..4 {
            assert!(game.take_cups_won().is_none(), "before race {race}");
            race_well(&mut game);
        }
        let kept = game.take_cups_won();
        press(&mut game, Key::Enter);
        run(&mut game, 20);
        kept
    });
    before.won(CAR);
    let (of, won) = won.expect("one of eight");
    assert_eq!((of, CupsWon::parse(&won)), (kind, Some(before)));
    assert!(game.take_cups_won().is_none(), "once");
    press(&mut game, Key::Escape);
    run(&mut game, 100);
    assert!(game.campaign_trace() == traced);
    assert!(game.take_config().is_none() && game.take_saved_game().is_none());
    assert!(game.take_practice_best().is_none());
}

/// A cup of a player who gives every race up is lost, with a table after each race, and no more is
/// kept than of a race; what comes then is another cup. And one under way is not left by a slip:
/// Escape asks, and only "yes" ends it.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn giving_up_goes_on_and_leaving_is_asked() {
    let mut game = without_a_game(None);
    let traced = game.campaign_trace();
    to_the_cup(&mut game);
    let first = page(&game);
    let colours = |game: &Game| game.frame().palette[64..96].to_vec();
    let mine = colours(&game);
    let mut pages = vec![first.clone()];
    for race in 0..4 {
        give_up(&mut game);
        let after = page(&game);
        assert!(!pages.contains(&after), "race {race}");
        pages.push(after);
    }
    assert!(game.take_cups_won().is_none());
    assert_ne!(colours(&game), mine, "the winner's car");
    press(&mut game, Key::Enter);
    run(&mut game, 20);
    assert_eq!(colours(&game), mine, "the player's again");
    let second = page(&game);
    assert!(!pages.contains(&second), "other circuits");

    give_up(&mut game);
    let table = page(&game);
    // Another car, or the single race, not in the middle of it.
    for key in [Key::Down, Key::C] {
        press(&mut game, key);
        run(&mut game, 20);
        assert!(page(&game) == table);
    }
    let answer = |game: &mut Game, keys: &[Key]| {
        for &key in keys {
            press(game, key);
            run(game, 10);
        }
        page(game)
    };
    assert!(answer(&mut game, &[Key::Escape]) != table, "a question");
    assert!(answer(&mut game, &[Key::Enter]) == table, "no");
    assert!(
        answer(&mut game, &[Key::Escape, Key::Escape]) == table,
        "no"
    );
    let left = answer(&mut game, &[Key::Escape, Key::Y, Key::Enter]);
    assert!(left != table && left != second, "a new one");
    press(&mut game, Key::Escape);
    run(&mut game, 100);
    assert!(game.campaign_trace() == traced);
}
