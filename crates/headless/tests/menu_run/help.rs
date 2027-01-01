//! The page an HD race's help has besides the original's
//! (docs/design/2026-12-31-easy-to-find-design.md).

use super::practice::{self, PAGE, game_on, hold, run, to_the_page};
use super::*;

/// The lines of the page: the first one's row in the HD picture, how far they are apart, and one
/// more than there are at most.
const FIRST: usize = 20 * 4;
const STEP: usize = 6 * 4;
const LINES: usize = 12;
const HORN: usize = 7;

/// The help's pages in a practice with the horn on scancode `horn`, one after the other to its end.
fn pages(horn: Option<u32>, hd: bool, asked: bool) -> Vec<Vec<u8>> {
    let mut game = game_on(|config| {
        if let Some(horn) = horn {
            config.set_key(HORN, horn);
        }
    });
    game.set_hd_help(asked);
    to_the_page(&mut game, PAGE);
    game.set_hd_race(hd);
    practice::start(&mut game);
    run(&mut game, 300);
    let frame = |game: &Game| practice::seen(game).expect("a race").frame;
    let tap = |game: &mut Game, key: Key| {
        hold(game, key, true);
        run(game, 3);
        hold(game, key, false);
        run(game, 130);
    };
    tap(&mut game, Key::F1);
    let stood = frame(&game);
    let mut pages = Vec::new();
    while frame(&game) == stood {
        pages.push(game.frame().pixels.to_vec());
        tap(&mut game, Key::Enter);
    }
    pages
}

/// A race seen in 3D goes dark as F1 opens the help and comes back from there, as the one from above does
/// by its palette: in full light it stood behind a status bar that went black.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_race_in_3d_fades_with_the_help() {
    let mut game = game_on(|_| {});
    to_the_page(&mut game, PAGE);
    practice::start(&mut game);
    // A tick, and the frame after it as the game has it.
    let light = |game: &mut Game| {
        run(game, 1);
        game.prepare_world(true);
        game.show_world(true);
        game.draw_between(0.0);
        game.world().map(|shown| shown.light)
    };
    let ready = (0..600).filter_map(|_| light(&mut game)).last();
    assert_eq!(ready, Some(1.0));
    let mut lights = Vec::new();
    for done in 0..900 {
        hold(&mut game, Key::F1, done < 3);
        // Page after page, as soon as each is there.
        hold(&mut game, Key::Enter, done > 10 && done % 8 < 4);
        lights.push(light(&mut game));
    }
    let pages = lights.iter().position(Option::is_none).expect("its pages");
    let back = lights.iter().rposition(Option::is_none).expect("its pages") + 1;
    let out: Vec<f32> = lights[..pages].iter().flatten().copied().collect();
    let into: Vec<f32> = lights[back..].iter().flatten().copied().collect();
    assert!(
        out.is_sorted_by(|a, b| a >= b) && out.last() < Some(&0.05),
        "{out:?}"
    );
    assert!(into.is_sorted() && into[0] < 0.05, "{into:?}");
    assert_eq!(into.last(), Some(&1.0));
}

/// Which of the page's lines are not the same on both.
fn differ(one: &[u8], other: &[u8]) -> Vec<usize> {
    let across = one.len() / (200 * 4);
    let line = |page: &[u8], line: usize| {
        let first = FIRST + STEP * line;
        // Without the outlines of the letters above and below.
        page[(first + 4) * across..(first + STEP - 4) * across].to_vec()
    };
    (0..LINES)
        .filter(|&at| line(one, at) != line(other, at))
        .collect()
}

/// The page comes in between the original's, in an HD race that is asked for it, and names the keys
/// that work: the list's other key where K drives, and nothing in the place of a key that does.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_help_names_the_hd_keys_that_work() {
    const K: u32 = 0x25;
    const M: u32 = 0x32;
    let original = pages(None, true, false);
    let with_it = pages(None, true, true);
    assert_eq!((original.len(), with_it.len()), (2, 3));
    assert!(with_it[0] == original[0] && with_it[2] == original[1]);
    assert!(with_it[1] != original[0]);
    assert_eq!(pages(None, false, true).len(), 2, "without HD");
    // Backspace, G and K, then the map: eleven lines, and ten without it.
    let k_drives = pages(Some(K), true, true);
    assert_eq!(differ(&with_it[1], &k_drives[1]), [2]);
    let m_drives = pages(Some(M), true, true);
    assert_eq!(differ(&with_it[1], &m_drives[1]), [3, 4, 5, 6, 7, 8, 9, 10]);
}
