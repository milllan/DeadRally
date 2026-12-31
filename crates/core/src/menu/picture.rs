//! DeadRally's page of the HD picture (docs/design/2026-12-30-hd-settings-design.md), from
//! Configure of an HD game: a row for each thing a player can set of how the races look, with what
//! it is now ([`super::pages`]). The host's keys set the same ([`crate::Game::set_hd_picture`]) and it is the host
//! that keeps it, so nothing of it is in `dr.cfg`.

use deadrally_gamedata::{HdPicture, LOOK_AHEAD_MOST, RacePanel};

use super::Menu;

/// The page's rows.
const SLICK_ROW: usize = 0;
const PANEL_ROW: usize = 1;
const LOOK_AHEAD_ROW: usize = 2;
const SMOOTH_MOTION_ROW: usize = 3;
const KEYS_ROW: usize = 4;
const LAP_TIMES_ROW: usize = 5;
const SHAKE_ROW: usize = 6;
const MAP_ROW: usize = 7;
const SETTINGS: usize = 8;

/// What the rows say.
pub(super) fn rows(picture: &HdPicture) -> [String; SETTINGS] {
    let on = |on: bool| if on { "On" } else { "Off" };
    let panel = picture.panel.name();
    let (first, rest) = panel.split_at(1);
    let ahead = match picture.look_ahead {
        0 => "Off".to_owned(),
        strength => format!("{strength} of {LOOK_AHEAD_MOST}"),
    };
    let mut rows = [const { String::new() }; SETTINGS];
    rows[SLICK_ROW] = format!("Slick Look: {}", on(picture.slick));
    rows[PANEL_ROW] = format!("Status Bar: {}{rest}", first.to_uppercase());
    rows[LOOK_AHEAD_ROW] = format!("Look Ahead: {ahead}");
    rows[SMOOTH_MOTION_ROW] = format!("Smooth Motion: {}", on(picture.smooth_motion));
    rows[KEYS_ROW] = format!("List of Keys: {}", on(picture.keys));
    rows[LAP_TIMES_ROW] = format!("Lap Times: {}", on(picture.lap_times));
    rows[SHAKE_ROW] = format!("Shake: {}", on(picture.shake));
    rows[MAP_ROW] = format!("Map: {}", on(picture.map));
    rows
}

/// `picture` with the setting of `row` one step on, or back, round and round.
pub(super) fn turned(picture: HdPicture, row: usize, on: bool) -> HdPicture {
    let mut picture = picture;
    match row {
        SLICK_ROW => picture.slick = !picture.slick,
        PANEL_ROW if on => picture.panel = picture.panel.next(),
        PANEL_ROW => picture.panel = picture.panel.previous(),
        LOOK_AHEAD_ROW => {
            let step = if on { 1 } else { LOOK_AHEAD_MOST };
            picture.look_ahead = (picture.look_ahead + step) % (LOOK_AHEAD_MOST + 1);
        }
        SMOOTH_MOTION_ROW => picture.smooth_motion = !picture.smooth_motion,
        KEYS_ROW => picture.keys = !picture.keys,
        LAP_TIMES_ROW => picture.lap_times = !picture.lap_times,
        SHAKE_ROW => picture.shake = !picture.shake,
        _ => picture.map = !picture.map,
    }
    picture
}

impl Menu {
    /// How HD races look from now on, the one under way too.
    pub(crate) fn set_picture(&mut self, picture: HdPicture) {
        let ahead = picture.look_ahead != self.picture.look_ahead;
        // Else the race keeps the one it was given.
        let sky = picture.sky != self.picture.sky;
        self.picture = picture;
        if let Some(race) = &mut self.race {
            if ahead {
                race.look_ahead(picture.look_ahead);
            }
            race.set_slick(picture.slick);
            race.set_shake(picture.shake);
            race.set_map(picture.map);
            race.set_panel(picture.panel);
            if sky {
                race.set_sky(picture.sky);
            }
        }
    }
}

impl Menu {
    /// The player may have turned the sky of the race under way with its key, which is then every
    /// race's, unless this one was given a sky of its own.
    pub(super) fn keep_sky(&mut self) {
        let turned = self.race.as_mut();
        let Some((sky, alone)) = turned.and_then(crate::race::Race::take_sky_turned) else {
            return;
        };
        self.sky_turned = Some(sky);
        if !alone {
            self.picture.sky = sky;
        }
    }

    /// The sky the key has given a race since the last call, for the host to say so.
    pub(crate) fn take_sky_turned(&mut self) -> Option<deadrally_gamedata::Sky> {
        self.sky_turned.take()
    }

    /// The race under way may have turned the map with its key.
    pub(super) fn keep_map(&mut self) {
        if let Some(on) = self.race.as_ref().and_then(crate::race::Race::map) {
            self.picture.map = on;
        }
    }
}

/// What the page's row `row` does as it is now, for the foot of the screen; none for the last,
/// which is the original's. M is a key of a race when it does not drive.
pub(super) fn explained(picture: &HdPicture, row: usize, m_drives: bool) -> Option<&'static str> {
    let (on, off) = match row {
        SLICK_ROW => (
            "Glowing fire, light and shade, thin smoke. F7 in a race.",
            "Fire, smoke and light as in the original. F7 in a race.",
        ),
        PANEL_ROW => {
            return Some(match picture.panel {
                RacePanel::Original => "The original's bar, pixel by pixel. F8 in a race.",
                RacePanel::Sharp => "The original's bar without rough edges. F8 in a race.",
                RacePanel::New => "A new bar, all in the same places. F8 in a race.",
            });
        }
        LOOK_AHEAD_ROW => {
            return Some(match picture.look_ahead {
                0 => "You see as far ahead as in the original. F10 in a race.",
                1 => "You see a little further ahead at speed. F10 in a race.",
                2 => "You see further ahead at speed. F10 in a race.",
                _ => "You see much further ahead at speed. F10 in a race.",
            });
        }
        SMOOTH_MOTION_ROW => (
            "Races move as smoothly as your screen can show.",
            "Races move in small steps, as in the original.",
        ),
        KEYS_ROW => (
            "A race begins with a list of its keys. K or F6 shows it.",
            "A race begins without a list of keys. K or F6 shows it.",
        ),
        LAP_TIMES_ROW => (
            "Each lap ends with its time and the gap to your best.",
            "Laps end without a word on their time.",
        ),
        SHAKE_ROW => (
            "Blasts and hard crashes shake the view.",
            "The view stays still in blasts and crashes.",
        ),
        MAP_ROW => (
            "Races show a small map of the circuit. M in a race.",
            "Races show no map of the circuit. M in a race.",
        ),
        _ => return None,
    };
    let is_on = match row {
        SLICK_ROW => picture.slick,
        SMOOTH_MOTION_ROW => picture.smooth_motion,
        KEYS_ROW => picture.keys,
        LAP_TIMES_ROW => picture.lap_times,
        SHAKE_ROW => picture.shake,
        _ => picture.map,
    };
    let text = if is_on { on } else { off };
    let no_key = text.strip_suffix(" M in a race.");
    Some(no_key.filter(|_| m_drives).unwrap_or(text))
}
