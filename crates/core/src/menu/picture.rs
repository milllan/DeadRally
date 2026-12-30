//! DeadRally's page of the HD picture (docs/design/2026-12-30-hd-settings-design.md), from
//! Configure of an HD game: a row for each thing a player can set of how the races look, with what
//! it is now. The host's keys set the same ([`crate::Game::set_hd_picture`]) and it is the host
//! that keeps it, so nothing of it is in `dr.cfg`.

use deadrally_gamedata::{HdPicture, LOOK_AHEAD_MOST};

use super::draw::CONFIGURE_MENU;
use super::{MOVE_SOUND, Menu, State, Submenu};

/// Configure's row for it, above the last, so that the others stay where they are.
const ROW_TEXT: &[u8] = b"HD Picture";
pub(super) const PICTURE_ROW: usize = CONFIGURE_MENU.rows - 1;

/// The page's rows.
const SLICK_ROW: usize = 0;
const PANEL_ROW: usize = 1;
const LOOK_AHEAD_ROW: usize = 2;
const SMOOTH_MOTION_ROW: usize = 3;
const KEYS_ROW: usize = 4;
const LAP_TIMES_ROW: usize = 5;
const SHAKE_ROW: usize = 6;
const SETTINGS: usize = 7;

fn rows(picture: &HdPicture) -> [String; SETTINGS] {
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
    rows
}

/// `picture` with the setting of `row` one step on, or back, round and round.
fn turned(picture: HdPicture, row: usize, on: bool) -> HdPicture {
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
        _ => picture.shake = !picture.shake,
    }
    picture
}

impl Menu {
    /// Gives Configure the page's row in an HD game, and takes it away otherwise: the menu is then
    /// the original's.
    pub(super) fn fit_configure_menu(&mut self) {
        let page = self.has_hd_extras();
        let configure = &mut self.submenus[Submenu::Configure.table()];
        let rows = CONFIGURE_MENU.rows + usize::from(page);
        if configure.rows == rows {
            return;
        }
        let last = self.graphics.row(configure.text, configure.rows - 1);
        let last = last.to_vec();
        let lower = if page { configure.row_height } else { 0 };
        configure.rows = rows;
        configure.height = CONFIGURE_MENU.height + lower;
        configure.active[PICTURE_ROW..rows].fill(true);
        configure.selected = configure.selected.min(rows - 1);
        let text = configure.text;
        self.graphics.set_row(text, PICTURE_ROW, ROW_TEXT.to_vec());
        self.graphics.set_row(text, rows - 1, last.clone());
        let page = self.submenus[Submenu::Picture.table()].text;
        self.graphics.set_row(page, SETTINGS, last);
    }

    /// How HD races look from now on, the one under way too.
    pub(crate) fn set_picture(&mut self, picture: HdPicture) {
        let ahead = picture.look_ahead != self.picture.look_ahead;
        self.picture = picture;
        if let Some(race) = &mut self.race {
            if ahead {
                race.look_ahead(picture.look_ahead);
            }
            race.set_slick(picture.slick);
            race.set_shake(picture.shake);
            race.set_panel(picture.panel);
        }
    }

    /// Configure's row.
    pub(super) fn open_picture(&mut self) -> State {
        self.write_settings();
        self.submenu_pass(Submenu::Picture)
    }

    /// The page's rows as the settings are now, and whether that changed any.
    fn write_settings(&mut self) -> bool {
        let page = self.submenus[Submenu::Picture.table()].text;
        let mut changed = false;
        for (row, text) in rows(&self.picture).into_iter().enumerate() {
            if self.graphics.row(page, row) != text.as_bytes() {
                self.graphics.set_row(page, row, text.into_bytes());
                changed = true;
            }
        }
        changed
    }

    /// A pass of the page without a key of its own: drawn anew when one of the host's keys has
    /// changed a setting.
    pub(super) fn picture_pass(&mut self) -> State {
        if self.write_settings() {
            return self.submenu_pass(Submenu::Picture);
        }
        State::Submenu {
            menu: Submenu::Picture,
            second: false,
        }
    }

    /// Left or Right on the page.
    pub(super) fn turn_setting(&mut self, on: bool) -> State {
        let row = self.submenus[Submenu::Picture.table()].selected;
        if row < SETTINGS {
            self.sound(MOVE_SOUND);
            self.set_picture(turned(self.picture, row, on));
        }
        self.picture_pass()
    }

    /// Enter on a setting's row.
    pub(super) fn step_setting(&mut self, row: usize) -> State {
        self.set_picture(turned(self.picture, row, true));
        self.picture_pass()
    }
}
