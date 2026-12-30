//! DeadRally's quick start (docs/design/2026-12-30-quick-start-design.md): one Escape to the main
//! menu, and the intro at the player's volumes.

use common::{BACKGROUND, BIG_A};

use super::*;

const TITLE_SHOWN: u32 = INTRO_END + 2 * LOGO + FADE_IN;
/// The main menu's fade-in, and that of the screen Escape was pressed at out before it.
const MENU_IN: u32 = 50;
const OUT: u32 = 26;

fn tap(game: &mut Game, key: Key) {
    for pressed in [true, false] {
        game.input(InputEvent::Key { key, pressed });
    }
}

fn quick(assets: Assets) -> Game {
    let mut game = Game::new(assets, common::config());
    game.quick_start();
    game
}

/// Whether the main menu shows in full, its first row highlighted.
fn in_the_menu(game: &Game) -> bool {
    let frame = game.frame();
    let at = |x: usize, y: usize| frame.pixels.get(y * 640 + x).copied();
    let bright = frame.palette[usize::from(BACKGROUND)] == [62, 62, 62];
    bright && at(5, 5) == Some(BACKGROUND) && at(178, 139) == Some(BIG_A)
}

#[test]
fn one_escape_leads_to_the_main_menu_from_everywhere_before_it() {
    // In the intro; at a logo as it fades in, while it stands and as it fades out; at the title,
    // and as it gives way to the menu. Nothing else shows on the way, and nothing lights up again.
    let hold = INTRO_END + FADE_IN + 50;
    let out = INTRO_END + FADE_IN + HOLD + 10;
    let remedy = INTRO_END + LOGO + FADE_IN + 50;
    let title = INTRO_END + 2 * LOGO + 10;
    for at in [
        0,
        5,
        INTRO_END + 10,
        hold,
        out,
        remedy,
        title,
        TITLE_SHOWN + 5,
    ] {
        let mut game = quick(assets());
        run(&mut game, at);
        // The intro is cut, as by any key.
        let mut before = if at < INTRO_END {
            (TITLE, 0)
        } else {
            shown(&game)
        };
        tap(&mut game, Key::Escape);
        let mut waits = 0;
        while !in_the_menu(&game) {
            game.tick();
            waits += 1;
            assert!(waits <= OUT + 1 + MENU_IN, "Escape at tick {at}");
            let now = shown(&game);
            if game.frame().width == 640 && now.0 == BACKGROUND {
                continue;
            }
            // A step of the fade may be the next of the way in, or the first of the way out.
            let same = now.0 == before.0 && now.1 <= before.1 + 3;
            assert!(same || now.1 == 0, "{before:?} to {now:?} after {at}");
            before = now;
        }
        if at < INTRO_END {
            assert_eq!(waits, 2 + MENU_IN);
        }
    }
}

#[test]
fn an_escape_too_many_does_not_move_the_highlight() {
    // Whoever is used to the original's presses it again and again: the menu would open on "Exit",
    // and Enter ask whether to leave.
    let mut game = quick(assets());
    for _ in 0..8 {
        tap(&mut game, Key::Escape);
        run(&mut game, 6);
    }
    run(&mut game, 60);
    assert!(in_the_menu(&game));
    // Once the menu is there it is a key as ever.
    tap(&mut game, Key::Escape);
    run(&mut game, 4);
    assert!(!in_the_menu(&game));
}

#[test]
fn an_escape_held_too_long_does_not_either() {
    // The keyboard repeats a key that is held, and a gamepad's button is there until it is let go.
    let key = |pressed| InputEvent::Key {
        key: Key::Escape,
        pressed,
    };
    let button = |pressed| InputEvent::PadButton {
        button: PadButton::ALL[1],
        pressed,
    };
    for press in [&key as &dyn Fn(bool) -> InputEvent, &button] {
        let mut config = common::config();
        config.set_use_joystick(1);
        let mut game = Game::new(assets(), config);
        game.quick_start();
        game.input(InputEvent::PadConnected { connected: true });
        run(&mut game, 5);
        game.input(press(true));
        run(&mut game, 300);
        assert!(in_the_menu(&game), "still held");
        // Let go and pressed anew it is a key as ever.
        game.input(press(false));
        run(&mut game, 30);
        assert!(in_the_menu(&game));
        game.input(press(true));
        run(&mut game, 4);
        assert!(!in_the_menu(&game));
    }
}

#[test]
fn other_keys_and_the_original_s_escape_go_one_screen_on() {
    // A player who wants to see the logos still can, and the runs checked against the original
    // press Escape too.
    let frames = |key: Key, set: fn(&mut Game)| {
        let mut game = Game::new(assets(), common::config());
        set(&mut game);
        let mut frames = Vec::new();
        for at in 0..TITLE_SHOWN {
            if [2, INTRO_END + 5, INTRO_END + 100].contains(&at) {
                tap(&mut game, key);
            }
            game.tick();
            frames.push(shown(&game));
        }
        frames
    };
    let original = frames(Key::Space, |_| ());
    assert!(original.iter().any(|&(picture, _)| picture == REMEDY));
    assert!(frames(Key::Space, Game::quick_start) == original);
    assert!(frames(Key::Escape, |_| ()) == original);
    let windows = |game: &mut Game| {
        game.quick_start();
        game.as_the_windows_version();
    };
    assert!(frames(Key::Escape, windows) == original);
}

#[test]
fn the_intro_sounds_at_the_player_s_volumes() {
    // Whoever turned the music down to play at night is not to be woken by the intro; and the menu
    // after an Escape is as loud as after the whole way.
    let tones = || {
        let mut tone = music(true);
        tone.orders = vec![0; 46];
        Assets {
            intro_music: tone.clone(),
            menu_music: tone,
            ..assets()
        }
    };
    let levels = |set: fn(&mut Game)| {
        let mut game = Game::new(tones(), common::config());
        set(&mut game);
        let intro = loudness(&mut game, INTRO_END - 1)[2];
        run(&mut game, TITLE_SHOWN);
        (intro, loudness(&mut game, 5)[4])
    };
    let (full, menu) = levels(|_| ());
    assert!(full > menu, "{full} and {menu}");
    assert_eq!(levels(Game::quick_start), (menu, menu));
    let windows = |game: &mut Game| {
        game.as_the_windows_version();
        game.quick_start();
    };
    assert_eq!(levels(windows), (full, menu));
    let mut left = Game::new(tones(), common::config());
    left.quick_start();
    tap(&mut left, Key::Escape);
    run(&mut left, 100);
    assert!(in_the_menu(&left));
    assert_eq!(loudness(&mut left, 5)[4], menu);

    let level = |volume: u32, set: fn(&mut Game)| {
        let mut config = common::config();
        config.set_effects_volume(volume);
        let mut hum = assets();
        hum.intro.effects = vec![1, 0, 0];
        let mut game = Game::new(hum, config);
        set(&mut game);
        i32::from(loudness(&mut game, 6)[5])
    };
    let full = level(0x8000, |_| ());
    let half = level(0x8000, Game::quick_start);
    assert!((half * 2 - full).abs() <= full / 50, "{half} of {full}");
    assert_eq!(level(0, Game::quick_start), 0);
}
