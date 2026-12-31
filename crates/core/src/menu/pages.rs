//! DeadRally's pages in Configure of an HD game: the HD picture ([`super::picture`]) and the game
//! ([`super::game_page`]). Each has a row for each of its settings, with what that is now. Left and
//! Right turn it, Enter goes on, and it holds at once; the host keeps it.

use super::draw::{CONFIGURE_MENU, MenuTable};
use super::{MOVE_SOUND, Menu, State, Submenu, game_page, picture};

/// Configure's rows for them, above the last. The menu begins a row higher for the second and ends
/// where it did with the first alone: lower there is no room.
const PICTURE_TEXT: &[u8] = b"HD Picture";
const GAME_TEXT: &[u8] = b"Game";
pub(super) const PICTURE_ROW: usize = CONFIGURE_MENU.rows - 1;
pub(super) const GAME_ROW: usize = PICTURE_ROW + 1;
const WITH_PAGES: MenuTable = MenuTable {
    rows: CONFIGURE_MENU.rows + 2,
    y: CONFIGURE_MENU.y - CONFIGURE_MENU.row_height,
    height: CONFIGURE_MENU.height + 2 * CONFIGURE_MENU.row_height,
    active: [true, true, true, true, true, true, true, true, false],
    ..CONFIGURE_MENU
};

impl Submenu {
    pub(super) fn is_page(self) -> bool {
        matches!(self, Submenu::Picture | Submenu::Game)
    }
}

impl Menu {
    /// Gives Configure the pages' rows in an HD game, and takes them away otherwise: the menu is
    /// then the original's.
    pub(super) fn fit_configure_menu(&mut self) {
        let table = if self.has_hd_extras() {
            WITH_PAGES
        } else {
            CONFIGURE_MENU
        };
        let configure = &mut self.submenus[Submenu::Configure.table()];
        if configure.rows == table.rows {
            return;
        }
        let last = self.graphics.row(table.text, configure.rows - 1).to_vec();
        *configure = MenuTable {
            selected: configure.selected.min(table.rows - 1),
            ..table
        };
        for (row, text) in [(PICTURE_ROW, PICTURE_TEXT), (GAME_ROW, GAME_TEXT)] {
            self.graphics.set_row(table.text, row, text.to_vec());
        }
        self.graphics
            .set_row(table.text, table.rows - 1, last.clone());
        for page in [Submenu::Picture, Submenu::Game] {
            let page = self.submenus[page.table()];
            self.graphics
                .set_row(page.text, page.rows - 1, last.clone());
        }
    }

    /// Configure's row for `page`.
    pub(super) fn open_page(&mut self, page: Submenu) -> State {
        self.write_settings(page);
        self.submenu_pass(page)
    }

    /// The page's rows as the settings are now, and whether that changed any.
    fn write_settings(&mut self, page: Submenu) -> bool {
        let text = self.submenus[page.table()].text;
        let rows = match page {
            Submenu::Game => game_page::rows(&self.game_settings(), self.picture.sky).to_vec(),
            _ => picture::rows(&self.picture).to_vec(),
        };
        let mut changed = false;
        for (row, now) in rows.into_iter().enumerate() {
            if self.graphics.row(text, row) != now.as_bytes() {
                self.graphics.set_row(text, row, now.into_bytes());
                changed = true;
            }
        }
        changed
    }

    /// A pass of the page without a key of its own: drawn anew when one of the host's keys has
    /// changed a setting.
    pub(super) fn page_pass(&mut self, page: Submenu) -> State {
        if self.write_settings(page) {
            return self.submenu_pass(page);
        }
        State::Submenu {
            menu: page,
            second: false,
        }
    }

    /// Left or, when `on`, Right on the page.
    pub(super) fn turn_setting(&mut self, page: Submenu, on: bool) -> State {
        let table = self.submenus[page.table()];
        if table.selected + 1 < table.rows {
            self.sound(MOVE_SOUND);
            self.set_row_on(page, table.selected, on);
        }
        self.page_pass(page)
    }

    /// Enter on a setting's row.
    pub(super) fn step_setting(&mut self, page: Submenu, row: usize) -> State {
        self.set_row_on(page, row, true);
        self.page_pass(page)
    }

    /// The setting of `row` one step on, or back.
    fn set_row_on(&mut self, page: Submenu, row: usize, on: bool) {
        match page {
            Submenu::Game => self.turn_game_setting(row, on),
            _ => self.set_picture(picture::turned(self.picture, row, on)),
        }
    }
}
