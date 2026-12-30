//! The sign-up's word on DeadRally's practice, "P - PRACTICE", as the shop's title picture
//! (`SHOPTXT1`) letters its own "F2 - QUICK SAVE": the letters and the dash that has are taken
//! from it 1:1, and the P, the R and the T it lacks are drawn in its style and its shades.

use crate::image::{Image, Palette};

/// "F2 - QUICK SAVE"'s lines, from its shadow down, and where on them the letters are.
const LINES: usize = 7;
const DASH: (usize, usize) = (544, 548);
const A: (usize, usize) = (610, 618);
const C: (usize, usize) = (578, 586);
const E: (usize, usize) = (629, 636);
const I: (usize, usize) = (574, 576);
/// The picture has some of the background of its day round the letters, which is red alone: what
/// has as much green as this is a letter.
const LETTER_GREEN: u8 = 10;
/// The four shades of its F, from the brightest: where to find each, and its mark in the letters
/// drawn here.
const SHADES: [(u8, (usize, usize)); 4] = [
    (b'#', (523, 1)),
    (b'+', (522, 1)),
    (b'o', (528, 1)),
    (b'.', (522, 0)),
];
const P: [&[u8]; LINES] = [
    b"....... ",
    b"+#####o ",
    b"+#o..+#.",
    b"+#. .+#.",
    b"+#####o ",
    b"+#o...  ",
    b"+#.     ",
];
const R: [&[u8]; LINES] = [
    b"....... ",
    b"+#####o ",
    b"+#o..+#.",
    b"+#. .+#.",
    b"+#####o ",
    b"+#..##o ",
    b"+#. o##.",
];
const T: [&[u8]; LINES] = [
    b"........",
    b"########",
    b"...##...",
    b"   ##   ",
    b"   ##   ",
    b"   ##   ",
    b"   ##   ",
];

/// A letter: its place in the shop's picture, or drawn here.
enum Letter {
    Taken((usize, usize)),
    Drawn(&'static [&'static [u8]; LINES]),
}

/// The letters, and the columns left free after each, as the shop's are apart.
const LETTERS: [(Letter, usize); 10] = [
    (Letter::Drawn(&P), 7),
    (Letter::Taken(DASH), 5),
    (Letter::Drawn(&P), 1),
    (Letter::Drawn(&R), 1),
    (Letter::Taken(A), 1),
    (Letter::Taken(C), 1),
    (Letter::Drawn(&T), 2),
    (Letter::Taken(I), 2),
    (Letter::Taken(C), 2),
    (Letter::Taken(E), 0),
];

/// The hint, its 0 bytes clear, from the shop's title picture and the menus' `palette`.
pub(crate) fn practice_hint(shop_title: &Image, palette: &Palette) -> Image {
    let pixel = |x: usize, y: usize| shop_title.pixels[y * shop_title.width as usize + x];
    let taken = |x: usize, y: usize| {
        let green = palette.0[usize::from(pixel(x, y))][1];
        if green >= LETTER_GREEN {
            pixel(x, y)
        } else {
            0
        }
    };
    let drawn = |mark: u8| {
        let shade = SHADES.iter().find(|&&(shade, _)| shade == mark);
        shade.map_or(0, |&(_, (x, y))| pixel(x, y))
    };
    let mut lines = vec![Vec::new(); LINES];
    for (letter, gap) in &LETTERS {
        for (y, line) in lines.iter_mut().enumerate() {
            match *letter {
                Letter::Taken((from, to)) => line.extend((from..to).map(|x| taken(x, y))),
                Letter::Drawn(rows) => line.extend(rows[y].iter().map(|&mark| drawn(mark))),
            }
            line.extend(vec![0; *gap]);
        }
    }
    Image::new(lines[0].len() as u32, LINES as u32, lines.concat())
}
