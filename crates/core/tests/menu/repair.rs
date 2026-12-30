//! DeadRally's key that repairs everything in the shop.

use deadrally_gamedata::save_game::SaveGame;

use super::*;

const DAMAGE: usize = 12;
/// The last line of the description, which the original leaves empty on the repair.
const LAST_LINE: (usize, usize) = (170 + 1, 124 + 16 * 5 + 8);

/// The shop with the highlight on the repair, a car whose ten points cost $45, as the cheapest
/// one's do, and with weapons that and what is left under ten halved.
fn at_the_repair((damage, money, weapons): (i32, i32, bool), windows: bool) -> Game {
    let mut assets = assets();
    assets.menu.texts.campaign.cars[0].repair_price = 45;
    for info in &mut assets.menu.texts.shop.repairs {
        info[5].clear();
    }
    // The repair's sound, the menus' choice's here.
    let effects = &mut assets.menu.effects.instruments;
    let sound = effects[common::CHOOSE_SOUND - 1].clone();
    effects.resize(31, sound);
    let mut file = SaveGame::decode(&saved_game_with(money, &[(DAMAGE, damage)]));
    file.use_weapons = u8::from(weapons);
    let mut game = Game::new(assets, common::config());
    if windows {
        game.as_the_windows_version();
    }
    game.set_saved_games(vec![Some(file.encode(3))]);
    run(&mut game, MENU_SHOWN);
    to_the_slots(&mut game);
    step(&mut game, Key::Enter);
    step(&mut game, Key::Space);
    run(&mut game, 60);
    step(&mut game, Key::Left);
    game
}

/// The player's record after `keys`.
fn after(mut game: Game, keys: &[Key]) -> Vec<u8> {
    for &key in keys {
        step(&mut game, key);
    }
    saved_player(game)
}

#[test]
fn one_key_repairs_as_much_as_enter_pressed_again_and_again() {
    // The same money, damage and worth of the car, whatever the roundings of the single steps, and
    // wherever the money ends: a player must not pay for the convenience, nor save by it.
    for weapons in [false, true] {
        for damage in [100, 96, 30, 10, 9, 1, 0] {
            for money in [0, 1, 20, 45, 100, 240, 10_000] {
                let start = (damage, money, weapons);
                let steps = after(at_the_repair(start, false), &[Key::Enter; 11]);
                let at_once = after(at_the_repair(start, false), &[Key::R]);
                assert!(steps == at_once, "{start:?}");
            }
        }
    }
    let record = after(at_the_repair((96, 10_000, false), false), &[Key::R]);
    assert_eq!(field(&record, DAMAGE), 0);
    assert_eq!(field(&record, MONEY), 10_000 - 9 * 45 - 6 * 4);
}

#[test]
fn it_sounds_once_and_only_where_it_does_something() {
    let sound = |start, windows, key| {
        let mut game = at_the_repair(start, windows);
        run(&mut game, 100);
        game.take_audio(&mut Vec::new());
        step(&mut game, key);
        run(&mut game, 100);
        let mut audio = Vec::new();
        game.take_audio(&mut audio);
        audio
    };
    let wreck = (96, 10_000, true);
    let one_step = sound(wreck, false, Key::Enter);
    assert!(one_step.iter().any(|&sample| sample != 0));
    assert!(sound(wreck, false, Key::R) == one_step);
    // Nothing to repair; and as the Windows version, whose runs are checked against the original.
    for (start, windows) in [((0, 10_000, true), false), (wreck, true)] {
        assert!(sound(start, windows, Key::R).iter().all(|&s| s == 0));
    }
    let record = after(at_the_repair(wreck, true), &[Key::R]);
    assert_eq!(field(&record, DAMAGE), 96);
}

#[test]
fn the_shop_says_so_while_there_is_damage() {
    let line = |damage, windows| {
        let game = at_the_repair((damage, 100, true), windows);
        pixel(&game, LAST_LINE)
    };
    assert!(SMALL.contains(&line(37, false)));
    let empty = line(37, true);
    assert!(!SMALL.contains(&empty));
    assert_eq!(line(0, false), empty);
}

#[test]
fn a_cheat_word_typed_on_the_repair_repairs_nothing() {
    // DRAW gives $1000 there as anywhere in the shop; its R is not the repair's.
    let wreck = (96, 5_000, true);
    let draw = [Key::D, Key::R, Key::A, Key::W];
    let record = after(at_the_repair(wreck, false), &draw);
    assert_eq!((field(&record, DAMAGE), field(&record, MONEY)), (96, 6_000));
    let record = after(
        at_the_repair(wreck, false),
        &[&draw[..], &[Key::R]].concat(),
    );
    assert_eq!(field(&record, DAMAGE), 0);
}
