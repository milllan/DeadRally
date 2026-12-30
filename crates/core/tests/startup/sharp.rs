//! The intro of an HD game (docs/design/2026-12-30-sharp-films-design.md): the same film at the
//! same ticks, only sharper.

use super::*;

/// The game with the intro's frames cut across by a slope, one `delays` after the other.
fn game(delays: &[u8], hd: bool) -> Game {
    let mut all = assets();
    let slope = |k: usize| {
        let entry = |at: usize| 16 + u8::from(at % 320 > at / 320 * 2 + 20 * k);
        HafFrame {
            palette: palette(&[(16, [4 * k as u8; 3]), (17, [63, 40, 4 * k as u8])]),
            pixels: (0..FRAME_PIXELS).map(entry).collect(),
        }
    };
    let frames = (0..delays.len()).map(slope).collect();
    all.intro = Animation::from_frames(delays.to_vec(), frames);
    let mut game = Game::new(all, common::config());
    game.set_hd_race(hd);
    if hd {
        assert!(game.sharpen_menus().is_some());
    }
    game
}

fn colours(game: &Game) -> Vec<[u8; 4]> {
    let frame = game.frame();
    let mut rgba = vec![0; (frame.width * frame.height * 4) as usize];
    frame.write_rgba(&mut rgba);
    rgba.as_chunks::<4>().0.to_vec()
}

#[test]
fn each_sharp_frame_shows_at_the_original_s_tick_and_f11_shows_the_original_s() {
    // Late by a tick the film would run after its music; and what F11 shows must be the whole
    // frame of now, however long the other one has shown.
    let delays = [4, 2, 5, 1, 3];
    let [mut plain, mut sharp] = [false, true].map(|hd| game(&delays, hd));
    let ends: u32 = delays.iter().map(|&delay| u32::from(delay)).sum();
    for tick in 0..ends {
        let small = colours(&plain);
        sharp.show_original(false);
        let frame = sharp.frame();
        assert_eq!((frame.width, frame.height), (1280, 800), "tick {tick}");
        let large = colours(&sharp);
        // Away from the slope every colour is the original's own.
        for (x, y) in [(5, 41), (300, 41), (5, 158), (315, 158), (5, 190)] {
            assert_eq!(large[(y * 1280 + x) * 4], small[y * 320 + x], "tick {tick}");
        }
        sharp.show_original(true);
        assert!(colours(&sharp) == small, "tick {tick}");
        for game in [&mut plain, &mut sharp] {
            game.tick();
        }
    }
    assert_eq!(shown(&plain), (APOGEE, 0), "the film is over");
    assert_eq!(shown(&sharp), (APOGEE, 0));
}

#[test]
fn a_frame_is_the_same_however_long_it_takes_to_make() {
    // Made in parts over the ticks before it, or at once when it is due in the tick after the
    // last: a seam between the parts would run through the film.
    let shown = |delays: &[u8], ticks| {
        let mut game = game(delays, true);
        run(&mut game, ticks);
        colours(&game)
    };
    let at_once = shown(&[1, 1, 1], 2);
    assert!(shown(&[1, 7, 1], 8) == at_once);
    assert!(shown(&[1, 0, 1], 1) == at_once, "two in one tick");
    // The slope has got colours between its two.
    let middle = &at_once[(41 * 1280) * 4..][..1280];
    let two = [middle[0], middle[1279]];
    assert!(middle.iter().any(|colour| !two.contains(colour)));
}
