//! What must hold whatever is pressed: which screens may change the campaign, what a saved game
//! holds, and how large a frame is.

use std::collections::BTreeMap;

use deadrally_core::Frame;
use deadrally_gamedata::dr_cfg::{DrCfg, HEADER_BYTES, PAYLOAD_BYTES};
use deadrally_gamedata::save_game::{AUTOSAVE_SLOT, SAVE_BYTES};

use super::Fault;
use super::act::{CONFIG, PRACTICE};

/// The screens in which money, points and ranks change: those that begin, load or end a game, a race's
/// end, its results or those of the races gone by without one, and the shop, where the original's
/// words for more are typed and a game is loaded with F3, as in the market.
const BOTH: [&str; 11] = [
    "EndFameOut",
    "Difficulty",
    "Main",
    "Submenu",
    "YesNo EndGame",
    "Race",
    "AdversaryOut",
    "NoSignUpFade",
    "ResultsWait",
    "Shop",
    "Market",
];
/// Those in which only the money does: what is bought, and the popups that pay and take.
const MONEY: [&str; 5] = ["CarOffer", "MarketLeave", "PopupWait", "ResultsOut", "Film"];

/// The original's row of 200 lines, and an HD race's.
const RACE_LINES: [u32; 2] = [200, 800];
const MENU_COLUMNS: u32 = 1280;

/// FNV-1a, for telling runs apart.
pub fn sum(text: &str) -> u64 {
    text.bytes().fold(0xCBF2_9CE4_8422_2325, |sum, byte| {
        (sum ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3)
    })
}

/// The same for a picture, eight bytes at a time.
pub fn sum_of(picture: &[u8]) -> u64 {
    let eights = picture.as_chunks::<8>().0.iter();
    eights.fold(0xCBF2_9CE4_8422_2325, |sum, &eight| {
        (sum ^ u64::from_le_bytes(eight))
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .rotate_left(29)
    })
}

/// The name of a screen, without its numbers: of the races outside the campaign with the step in it.
pub fn name(screen: &str) -> String {
    let word = |text: &str| -> String {
        let letters = text.chars().take_while(char::is_ascii_alphanumeric);
        letters.collect()
    };
    let first = word(screen);
    match screen[first.len()..].strip_prefix('(') {
        Some(inside) => format!("{first} {}", word(inside)),
        None if first.is_empty() => "Startup".to_owned(),
        None => match screen.split_once("question: ") {
            Some((_, question)) => format!("{first} {}", word(question)),
            None => first,
        },
    }
}

/// What the Quick Race's page is set to, as the screen's trace ends with it.
pub fn set_to(screen: &str) -> &str {
    let set = screen.rfind(") (").map_or("", |at| &screen[at + 3..]);
    set.trim_end_matches(')')
}

/// Whether the screen is one of the races outside the campaign.
pub fn is_apart(name: &str) -> bool {
    name.starts_with("Practice") || name.starts_with("QuickRace") || name == "YesNo LeaveCup"
}

/// The campaign's fields in [`deadrally_core::Game::campaign_trace`].
pub fn fields(trace: &str) -> BTreeMap<&str, &str> {
    let campaign = trace.lines().next().unwrap_or_default();
    let inside = campaign.strip_prefix("Campaign { ").unwrap_or_default();
    let (mut depth, mut from) = (0, 0);
    let mut fields = BTreeMap::new();
    let mut parts = Vec::new();
    for (at, letter) in inside.char_indices() {
        match letter {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&inside[from..at]);
                from = at + 1;
            }
            _ => {}
        }
    }
    parts.push(inside[from..].trim_end_matches('}'));
    for part in parts {
        if let Some((name, value)) = part.split_once(": ") {
            fields.insert(name.trim(), value.trim());
        }
    }
    fields
}

/// The difficulty in `dr.cfg`, which a [`deadrally_core::Game::campaign_trace`] ends with.
pub fn difficulty(trace: &str) -> Option<u32> {
    let bytes = trace.lines().next_back()?.trim_matches(['[', ']']);
    let bytes = bytes.split(", ").map(|byte| byte.parse().ok());
    let config = DrCfg::parse(&bytes.collect::<Option<Vec<u8>>>()?)?;
    Some(config.difficulty())
}

/// Whether a saved game holds this field of the campaign: every one its drivers are in, and the
/// automatic save all but what the next race or sign-up sets afresh and what is another start's.
pub fn is_saved(field: &str, auto: bool) -> bool {
    const BY_HAND: [&str; 5] = [
        "drivers",
        "player_index",
        "use_weapons",
        "personal_best",
        "started",
    ];
    const AFRESH: [&str; 10] = [
        "rand",
        "clock",
        "sign_up",
        "entered_race",
        "racers",
        "place",
        "hit_victim",
        "hit_victim_name",
        "race_session",
        "still_opponents",
    ];
    if auto {
        !AFRESH.contains(&field)
    } else {
        BY_HAND.contains(&field)
    }
}

/// Where two traces part, with a little of both.
pub fn difference(one: &str, other: &str) -> String {
    let mut letters = one.bytes().zip(other.bytes());
    let at = letters.position(|(one, other)| one != other);
    let at = at.unwrap_or(one.len().min(other.len()));
    let near = |text: &str| -> String {
        let from = at.saturating_sub(60);
        text.chars().skip(from).take(120).collect()
    };
    format!("...{}... then ...{}...", near(one), near(other))
}

/// Each driver's money, points and rank.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing(Vec<[i32; 3]>);

impl Standing {
    /// Of a [`deadrally_core::Game::campaign_trace`].
    pub fn of(trace: &str) -> Option<Standing> {
        let drivers = *fields(trace).get("drivers")?;
        let number = |driver: &str, name: &str| -> Option<i32> {
            let (_, after) = driver.split_once(name)?;
            after.split([',', ' ', '}']).next()?.parse().ok()
        };
        let of = |driver: &str| {
            let numbers = [" money: ", " points: ", " rank: "].map(|name| number(driver, name));
            Some([numbers[0]?, numbers[1]?, numbers[2]?])
        };
        let drivers = drivers.split("Driver {").skip(1).map(of);
        drivers.collect::<Option<_>>().map(Standing)
    }

    /// That what has become of it is something `screen` may do.
    pub fn check(&self, now: &Standing, screen: &str) -> Result<(), Fault> {
        let of = |standing: &Standing, from: usize, to: usize| -> Vec<Vec<i32>> {
            let drivers = standing.0.iter();
            drivers.map(|driver| driver[from..to].to_vec()).collect()
        };
        let parts = [("money", 0..1, &MONEY[..]), ("points", 1..3, &[])];
        for (what, part, screens) in parts {
            let (was, is) = (
                of(self, part.start, part.end),
                of(now, part.start, part.end),
            );
            if was != is && !BOTH.contains(&screen) && !screens.contains(&screen) {
                let told = format!("{was:?} then {is:?}");
                return Err(Fault::new(format!("{screen} changes the {what}"), &told));
            }
        }
        Ok(())
    }
}

/// The file as an older version, or the original, would have written it; none where it had none.
pub fn older(at: usize, file: &[u8]) -> Option<Vec<u8>> {
    /// The original's part of `dr.cfg`.
    const ORIGINAL_CONFIG: usize = HEADER_BYTES + PAYLOAD_BYTES;
    /// The best laps' first file: a tag and those of the six cars of the player's own on 19 circuits,
    /// which are the first six of twelve now.
    const CIRCUITS: usize = 19;
    match at {
        CONFIG => Some(file[..file.len().min(ORIGINAL_CONFIG)].to_vec()),
        PRACTICE => {
            let laps = file.get(4..4 + 4 * CIRCUITS * 12)?;
            let own = laps.chunks(4 * 12).flat_map(|circuit| &circuit[..4 * 6]);
            Some(b"DRPL".iter().chain(own).copied().collect())
        }
        0..=AUTOSAVE_SLOT => Some(file[..file.len().min(SAVE_BYTES)].to_vec()),
        _ => None,
    }
}

/// That the frame has all its pixels, and the shape of a race with so many `columns` or of the
/// menus on a window for such a race.
pub fn check_size(frame: &Frame, columns: u32, racing: bool) -> Result<(), Fault> {
    let (width, height) = (frame.width, frame.height);
    let all = width as usize * height as usize;
    let whole = match (frame.film, frame.sides) {
        (Some(film), _) => film.len() == all,
        (None, Some(sides)) => {
            let beside = 2 * sides.columns as usize * height as usize;
            frame.pixels.len() + beside == all && sides.pixels.len() >= beside
        }
        (None, None) => frame.pixels.len() == all,
    };
    let shape = if racing {
        RACE_LINES.contains(&height) && width == columns * height / RACE_LINES[0]
    } else {
        match height {
            200 => width == 320,
            480 => width == 640,
            800 => width == MENU_COLUMNS,
            // As wide as a race's, but for a screen that has nothing at its sides.
            960 => width == MENU_COLUMNS || width == 4 * columns,
            _ => false,
        }
    };
    if whole && shape {
        return Ok(());
    }
    let told = format!(
        "{width}x{height}, {} pixels, race of {columns}",
        frame.pixels.len()
    );
    Err(Fault::new("a frame of a wrong size", &told))
}
