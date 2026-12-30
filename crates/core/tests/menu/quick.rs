//! DeadRally's quick screens on the fades from the shop to the market: which presses cut them short,
//! and that a press does no more than that. Whole rounds are compared in `deadrally-headless`'s
//! tests, with the game's data.

use super::*;

const A: PadButton = PadButton::A;

/// The shop's way on just taken with Enter, with the key still held when `held`: the fades to the
/// market have begun.
fn on_the_way_to_the_market(prepare: impl FnOnce(&mut Game), held: bool) -> Game {
    let mut config = common::config();
    config.set_use_joystick(1);
    let mut game = Game::new(assets(), config);
    game.set_quick_screens(true);
    prepare(&mut game);
    game.set_saved_games(vec![Some(saved_game_with_money(5_000))]);
    run(&mut game, MENU_SHOWN);
    to_the_slots(&mut game);
    step(&mut game, Key::Enter);
    step(&mut game, Key::Space);
    run(&mut game, 60);
    if held {
        let key = Key::Enter;
        game.input(InputEvent::Key { key, pressed: true });
    } else {
        press(&mut game, Key::Enter);
    }
    run(&mut game, 10);
    game
}

/// The ticks of the original's that `ticks` of ours take `game` on.
fn gone_in(game: &mut Game, ticks: u32) -> u32 {
    let before = game.ticks_gone_by().unwrap();
    run(game, ticks);
    game.ticks_gone_by().unwrap() - before
}

#[test]
fn a_press_ends_the_fades_in_a_few_ticks_and_does_nothing_in_the_market() {
    // The market opens on its way on: an Enter that acted there, held, repeated or a gamepad's
    // button not let go yet, would leave it before the player has seen it.
    for key in [Key::Enter, Key::Space, Key::Escape] {
        for held in [false, true] {
            let mut game = on_the_way_to_the_market(|_| {}, false);
            game.input(InputEvent::Key { key, pressed: true });
            if !held {
                let pressed = false;
                game.input(InputEvent::Key { key, pressed });
            }
            stays_in_the_market(&mut game);
        }
    }
    let mut game = on_the_way_to_the_market(|_| {}, false);
    let (button, pressed) = (A, true);
    game.input(InputEvent::PadButton { button, pressed });
    stays_in_the_market(&mut game);
}

/// Checks that the fades are over at once, and that the market then is as without the press.
fn stays_in_the_market(game: &mut Game) {
    let gone = gone_in(game, 12);
    assert!((80..110).contains(&gone), "{gone}");
    assert_eq!(gone_in(game, 200), 200);
    let mut without = on_the_way_to_the_market(|_| {}, false);
    while without.ticks_gone_by() < game.ticks_gone_by() {
        without.tick();
    }
    assert!(without.frame().pixels == game.frame().pixels);
    assert_eq!(without.campaign_trace(), game.campaign_trace());
    // The next press is the market's.
    for (pressed, ticks) in [(false, 60), (true, 60)] {
        game.input(InputEvent::PadButton { button: A, pressed });
        run(game, ticks);
        run(&mut without, ticks);
        let same = without.frame().pixels == game.frame().pixels;
        assert_eq!(same, !pressed);
    }
}

#[test]
fn a_key_held_since_the_shop_and_other_keys_cut_nothing() {
    let mut game = on_the_way_to_the_market(|_| {}, true);
    assert_eq!(gone_in(&mut game, 80), 80, "repeated since long");
    for key in [Key::Down, Key::P, Key::Tab, Key::LeftCtrl] {
        let mut game = on_the_way_to_the_market(|_| {}, false);
        press(&mut game, key);
        assert_eq!(gone_in(&mut game, 80), 80, "{key:?}");
    }
}

#[test]
fn it_is_off_unless_the_host_asks_and_as_the_windows_version() {
    let off = |game: &mut Game| game.set_quick_screens(false);
    for prepare in [off, Game::as_the_windows_version] {
        let mut game = on_the_way_to_the_market(prepare, false);
        press(&mut game, Key::Enter);
        assert_eq!(gone_in(&mut game, 80), 80);
    }
    // Nobody asked: the original's game, where the Enter acts once the fades are over.
    let mut game = in_shop(saved_game_with_money(5_000));
    press(&mut game, Key::Enter);
    run(&mut game, 10);
    press(&mut game, Key::Enter);
    assert_eq!(gone_in(&mut game, 80), 80);
}
