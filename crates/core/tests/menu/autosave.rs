//! DeadRally's automatic save (docs/design/2026-12-30-autosave-design.md) on the synthetic
//! assets, whose races do not load: a new game's first round without a race.

use std::collections::BTreeMap;

use deadrally_gamedata::save_game::{AUTOSAVE_SLOT, SaveGame};

use super::*;

/// The slots with the automatic save's row.
const NINE_ROWS: (usize, usize) = (231, 96);
const EIGHT_ROWS: (usize, usize) = (231, 114);
/// The main menu's row that goes on with it, above the others.
const CONTINUE: (usize, usize) = (MAIN.0, MAIN.1 - 28);

/// A game with `file` as its automatic save and the player's own in slot 0, in the main menu.
fn beginning(file: Option<Vec<u8>>) -> Game {
    let mut game = Game::new(assets(), common::config());
    game.set_saved_games(vec![Some(saved_game())]);
    game.save_itself(file);
    run(&mut game, MENU_SHOWN);
    game
}

/// A new game after its first round, in the Start Racing menu, and the file it saved.
fn after_a_round() -> (Game, Vec<u8>) {
    let mut game = beginning(None);
    through_a_new_game(&mut game);
    let (slot, file) = game.take_saved_game().expect("it saved itself");
    assert_eq!(slot, AUTOSAVE_SLOT);
    assert!(game.take_saved_game().is_none(), "once");
    (game, file)
}

/// The fields of the campaign in [`Game::campaign_trace`], but `rand()`'s and the clock's, and
/// but what the next race or sign-up sets afresh.
fn campaign(game: &Game) -> BTreeMap<String, String> {
    let trace = game.campaign_trace().expect("a game is on");
    let campaign = trace.lines().next().unwrap();
    let inside = campaign.strip_prefix("Campaign { ").unwrap();
    let mut fields = vec![String::new()];
    let mut depth = 0;
    for c in inside.strip_suffix(" }").unwrap().chars() {
        depth += i32::from("([{".contains(c)) - i32::from(")]}".contains(c));
        if c == ',' && depth == 0 {
            fields.push(String::new());
        } else {
            fields.last_mut().unwrap().push(c);
        }
    }
    let afresh = ["rand", "clock", "sign_up", "entered_race"];
    let fields = fields.iter().map(|field| field.split_once(": ").unwrap());
    fields
        .map(|(name, value)| (name.trim().to_owned(), value.to_owned()))
        .filter(|(name, _)| !afresh.contains(&name.as_str()))
        .collect()
}

/// The fonts of `rows` rows of the slots at `at`, `apart` lines apart.
fn slot_fonts(game: &Game, (x, y): (usize, usize), rows: usize, apart: usize) -> Vec<u8> {
    (0..rows)
        .map(|row| pixel(game, (x + 33, y + 15 + apart * row)))
        .collect()
}

#[test]
fn a_round_saves_the_game_and_loading_it_goes_on_the_same() {
    // What a player left without saving is there at the next start, from the row under the
    // player's own slots: the same standings and money, and also what a save by hand loses, as
    // the warnings a new game has not shown yet.
    let (game, file) = after_a_round();
    assert_eq!(&SaveGame::decode(&file).name[..9], b"Autosave\0");
    let mut again = beginning(Some(file));
    step(&mut again, Key::Down);
    to_the_slots(&mut again);
    step(&mut again, Key::Up);
    assert_eq!(
        slot_fonts(&again, NINE_ROWS, 9, 27),
        [&[BIG_B; 8][..], &[BIG_A]].concat()
    );
    step(&mut again, Key::Enter);
    step(&mut again, Key::Space);
    run(&mut again, 60);
    assert_eq!(pixel(&again, (300, 95)), common::SHOP, "in the shop");
    assert_eq!(campaign(&again)["warn_hard"], "true");
    assert_eq!(campaign(&again), campaign(&game));
    assert!(again.take_saved_game().is_none(), "nothing new to save");
}

/// The fonts of the main menu's rows from the one for the automatic save on.
fn main_fonts(game: &Game) -> Vec<u8> {
    slot_fonts(game, CONTINUE, 7, 28)
}

#[test]
fn the_main_menu_goes_on_with_the_automatic_save_at_once() {
    // One key from the menu to the shop of the last game, without a box to close; it is the game
    // that "Load Game" gives.
    let (game, file) = after_a_round();
    let mut again = beginning(Some(file));
    assert_eq!(
        main_fonts(&again),
        [BIG_A, BIG_B, BIG_D, BIG_B, BIG_B, BIG_B, BIG_B]
    );
    assert_eq!(sound_after(&mut again, Key::Enter), CHOOSE);
    run(&mut again, 60);
    assert_eq!(pixel(&again, (300, 95)), common::SHOP, "in the shop");
    assert_eq!(campaign(&again), campaign(&game));
    assert!(again.take_saved_game().is_none(), "nothing new to save");
    // With the game on the menu is the original's, "Continue Racing" its first row.
    step(&mut again, Key::Escape);
    run(&mut again, 60);
    step(&mut again, Key::Escape);
    assert_eq!(selected(&again), 0);
    assert_eq!(main_fonts(&again)[0], BACKGROUND, "no row above it");
    // Without one, after "End Current Game", the last game is there to go on with again.
    for key in [Key::Enter, Key::Down, Key::Enter, Key::Enter, Key::Escape] {
        step(&mut again, key);
    }
    assert_eq!(
        main_fonts(&again),
        [BIG_B, BIG_A, BIG_D, BIG_B, BIG_B, BIG_B, BIG_B]
    );
    step(&mut again, Key::Up);
    step(&mut again, Key::Enter);
    run(&mut again, 60);
    assert_eq!(pixel(&again, (300, 95)), common::SHOP, "in the shop");
}

#[test]
fn a_quick_save_key_held_on_the_way_into_the_shop_does_nothing() {
    // F2 would put the automatic save in the place of the player's quicksave, F3 load that.
    let (_, file) = after_a_round();
    for key in [Key::F2, Key::F3] {
        let mut game = beginning(Some(file.clone()));
        game.input(InputEvent::Key { key, pressed: true });
        step(&mut game, Key::Enter);
        run(&mut game, 100);
        assert_eq!(pixel(&game, (300, 95)), common::SHOP, "in the shop");
        assert!(game.take_saved_game().is_none(), "{key:?}");
        let mut plain = beginning(Some(file.clone()));
        step(&mut plain, Key::Enter);
        run(&mut plain, 100);
        assert!(game.frame().pixels == plain.frame().pixels, "{key:?}");
    }
}

#[test]
fn the_other_rows_do_what_they_did_and_nothing_is_left_of_the_new_one() {
    // Every screen the main menu leads to, beside the same without an automatic save.
    let (_, file) = after_a_round();
    let same = |downs: usize, keys: &[(Key, u32)]| {
        let mut games = [Some(file.clone()), None].map(beginning);
        step(&mut games[0], Key::Down);
        run(&mut games[1], 4);
        for game in &mut games {
            for key in vec![(Key::Down, 0); downs].iter().chain(keys) {
                step(game, key.0);
                run(game, key.1);
            }
        }
        let [with, without] = games.each_ref().map(|game| game.frame().pixels);
        assert!(with == without, "{downs} rows down, then {keys:?}");
    };
    // The Hall of Fame and its records.
    same(2, &[(Key::Enter, 60)]);
    same(2, &[(Key::Enter, 60), (Key::Space, 60)]);
    // The credits, and the end screen.
    same(3, &[(Key::Enter, 60)]);
    same(4, &[(Key::Enter, 0), (Key::Left, 0), (Key::Enter, 60)]);
    // A new game's sign-up.
    let licence = [Key::Enter, Key::Enter, Key::A, Key::Enter, Key::Enter];
    let mut new_game = licence.map(|key| (key, 0)).to_vec();
    new_game.push((Key::Enter, 90));
    same(0, &new_game);
}

#[test]
fn saving_itself_changes_nothing_else() {
    // The game with it and without must stay the same one: the same drivers, races and sound
    // on the same keys, rand() included, and the same menus while there is no automatic save.
    let mut games = [true, false].map(|on| {
        let mut game = Game::new(assets(), common::config());
        if on {
            game.save_itself(None);
        }
        game
    });
    let [saving, plain] = games.each_mut().map(|game| {
        run(game, MENU_SHOWN);
        to_the_slots(game);
        let slots = game.frame().pixels.to_vec();
        // Back to the main menu, the Start Racing menu on its first row again.
        for key in [Key::Escape, Key::Up, Key::Escape] {
            step(game, key);
        }
        through_a_new_game(game);
        let mut sound = Vec::new();
        game.take_audio(&mut sound);
        (slots, sound, game.campaign_trace())
    });
    assert!(saving == plain, "another game");
    let [saving, plain] = games.each_mut().map(Game::take_saved_game);
    assert!(saving.is_some() && plain.is_none());
}

#[test]
fn the_automatic_save_cannot_be_saved_into() {
    // Its row is only for loading: with it chosen there last, "Save Game" still has the eight
    // slots, the first chosen, and a save by hand goes into the player's own.
    let (_, file) = after_a_round();
    let mut game = beginning(Some(file.clone()));
    step(&mut game, Key::Down);
    to_the_slots(&mut game);
    step(&mut game, Key::Up);
    step(&mut game, Key::Enter);
    step(&mut game, Key::Space);
    run(&mut game, 60);
    step(&mut game, Key::Escape);
    run(&mut game, 60);
    step(&mut game, Key::Down);
    step(&mut game, Key::Enter);
    assert_eq!(
        slot_fonts(&game, EIGHT_ROWS, 8, 28),
        [&[BIG_A][..], &[BIG_B; 7]].concat()
    );
    step(&mut game, Key::Enter);
    step(&mut game, Key::Q);
    step(&mut game, Key::Enter);
    let (slot, by_hand) = game.take_saved_game().expect("saved by hand");
    assert_eq!(slot, 0);
    assert!(by_hand.len() < file.len(), "a saved game as ever");
}

#[test]
fn a_damaged_automatic_save_or_the_windows_version_s_has_no_row() {
    // Half a file, one changed into numbers no game holds, or a saved game that is none of
    // DeadRally's automatic ones must not stop the game nor load half of it: the main menu and the
    // slots are then the original's. So they are as the Windows version, whose runs are checked
    // against it.
    let (_, file) = after_a_round();
    let mut wild = file.clone();
    // The player's record.
    wild[2_080..2_170].fill(0x5A);
    let cut = file[..file.len() - 1].to_vec();
    for damaged in [cut, wild, file[1..].to_vec(), saved_game(), Vec::new()] {
        let mut game = beginning(Some(damaged));
        assert_eq!(selected(&game), 0);
        to_the_slots(&mut game);
        step(&mut game, Key::Up);
        assert_eq!(
            slot_fonts(&game, EIGHT_ROWS, 8, 28),
            [&[BIG_B; 7][..], &[BIG_A]].concat()
        );
    }
    let mut windows = Game::new(assets(), common::config());
    windows.save_itself(Some(file));
    windows.as_the_windows_version();
    run(&mut windows, MENU_SHOWN);
    to_the_slots(&mut windows);
    step(&mut windows, Key::Up);
    assert_eq!(slot_fonts(&windows, EIGHT_ROWS, 8, 28)[7], BIG_A);
    let mut windows = Game::new(assets(), common::config());
    windows.save_itself(None);
    windows.as_the_windows_version();
    run(&mut windows, MENU_SHOWN);
    through_a_new_game(&mut windows);
    assert!(windows.take_saved_game().is_none(), "nor does it save");
}

#[test]
fn a_quick_save_in_the_same_moment_keeps_both() {
    // F2 already held as the shop comes back saves a tick after the automatic save, and a
    // frontend that runs both ticks before it writes must get both files.
    let mut game = beginning(None);
    game.input(InputEvent::Key {
        key: Key::F2,
        pressed: true,
    });
    through_a_new_game(&mut game);
    let slots: Vec<usize> = std::iter::from_fn(|| game.take_saved_game())
        .map(|(slot, _)| slot)
        .collect();
    assert_eq!(slots[..2], [AUTOSAVE_SLOT, 7]);
}

#[test]
fn a_game_that_is_over_is_not_saved() {
    // The shop after the races tells a player without the money for a repair that this is the
    // end of the road, and ends the game: saved, it would come back only to be over. A player who
    // goes on is saved after the same round, Escape on the Adversary's screen.
    const DAMAGE: usize = 12;
    const POINTS: usize = 68;
    let saves = |money: i32| {
        let mut game = Game::new(assets(), common::config());
        let file = saved_game_with(money, &[(DAMAGE, 96), (POINTS, 10)]);
        game.set_saved_games(vec![Some(file)]);
        game.save_itself(None);
        run(&mut game, MENU_SHOWN);
        to_the_slots(&mut game);
        step(&mut game, Key::Enter);
        step(&mut game, Key::Space);
        run(&mut game, 60);
        step(&mut game, Key::Enter);
        run(&mut game, MARKET_FADES);
        step(&mut game, Key::Enter);
        run(&mut game, 60);
        step(&mut game, Key::Escape);
        assert!(game.take_saved_game().is_none(), "not before the results");
        for _ in 0..20 {
            run(&mut game, 60);
            step(&mut game, Key::Escape);
        }
        let started = campaign(&game)["started"].clone();
        (game.take_saved_game().is_some(), started)
    };
    assert_eq!(saves(5_000), (true, "true".to_owned()));
    assert_eq!(saves(0), (false, "false".to_owned()));
}
