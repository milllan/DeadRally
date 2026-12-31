//! Which pictures the menus draw, in the order a player may come to them.

use deadrally_gamedata::assets::{Assets, Picture};
use deadrally_gamedata::image::Image;

use super::MenuPictures;
use super::shades::Look;
use super::sides::Beside;

/// The place of the menus' own palette among the looks.
const MENU: usize = 0;

impl MenuPictures {
    /// Lists all of `assets`: those that are drawn whole, and those with clear pixels.
    pub(super) fn list(&mut self, assets: &Assets) {
        let menu = &assets.menu;
        // The first logo has black above and below it too: a picture in a frame, whose edges stay.
        self.screen_beside(&assets.apogee, Beside::Nothing);
        for screen in [&assets.remedy, &assets.title] {
            self.screen(screen);
        }
        self.add_beside(&menu.background, false, MENU, Beside::Rays);
        self.add_beside(&menu.panel_line, true, MENU, Beside::Line);
        self.clear([&menu.slider, &menu.knob]);
        self.clear(menu.corners_focused.iter().chain(&menu.corners_unfocused));
        self.clear(menu.cursor.iter().chain(&menu.big_a).chain(&menu.big_b));
        self.clear(
            menu.small_a
                .iter()
                .chain(&menu.small_b)
                .chain(&menu.small_c),
        );
        self.clear(menu.big_d.iter().chain(&menu.medium).chain(&menu.wipe));
        // The licence, the sign-up and its offers.
        self.clear([&menu.licence, &menu.colour_slider, &menu.colour_knob]);
        self.whole([&menu.face_frame, &menu.car_box, &menu.side_panel]);
        self.whole(menu.face_arrows.iter().chain(&menu.car_names));
        self.whole(menu.price_digits.iter().chain(&menu.faces));
        self.clear([&menu.sign_up_title, &menu.practice_hint, &menu.sign_line]);
        self.whole(menu.side_cars.iter().chain(&menu.upgrade_lamps));
        // The shop and the market.
        self.clear([&menu.shop_title, &menu.market_title]);
        self.clear(&menu.car_arrows);
        self.whole(menu.item_boxes.iter().chain(&menu.continue_flag));
        for kind in [&menu.engines, &menu.tires, &menu.armours] {
            self.whole(kind.iter().flatten());
        }
        self.whole(menu.repair.iter().chain(&menu.maxed).chain(&menu.weapons));
        self.whole([&menu.loan_shark, &menu.adversary_face]);
        self.clear([&menu.drug_dealer, &menu.hitman, &menu.sponsor, &menu.reaper]);
        // The preview, the results, the Hall of Fame.
        self.add_beside(&menu.preview_banner, true, MENU, Beside::Flag);
        self.clear([&menu.preview_grid]);
        self.clear(&menu.track_shapes);
        let results = &menu.results;
        self.clear([&results.ranking, &results.panel, &results.placing]);
        self.clear(results.races.iter().chain(&results.points));
        self.clear(results.player_row.iter().chain(&results.other_row));
        let look = self.look(Look::results(&menu.palette));
        for car in &results.cars {
            self.add(car, false, look);
        }
        self.clear([&menu.fame_title, &menu.records_title, &menu.records_bar]);
        self.clear(menu.border_corners.iter().chain(&menu.snapshot_glyphs));
        self.clear(&menu.title_glyphs);
        self.whole(menu.arrows.iter().chain(&menu.snapshots));
        self.whole([&menu.arena_snapshot]);
        self.clear([&menu.adversary_title, &menu.adversary, &menu.escape_box]);
        for screen in menu.credits.iter().chain([&menu.end]) {
            self.screen(screen);
        }
        // Six cars in 64 directions, as much as all the others: each is quickly made when it shows.
        self.whole(menu.car_turning.iter().flatten());
    }

    fn whole<'a>(&mut self, images: impl IntoIterator<Item = &'a Image>) {
        for image in images {
            self.add(image, false, MENU);
        }
    }

    fn clear<'a>(&mut self, images: impl IntoIterator<Item = &'a Image>) {
        for image in images {
            self.add(image, true, MENU);
        }
    }

    /// A screen in a palette of its own.
    fn screen(&mut self, screen: &Picture) {
        self.screen_beside(screen, Beside::Soft);
    }

    fn screen_beside(&mut self, screen: &Picture, beside: Beside) {
        let look = self.look(Look::of_its_own(&screen.palette));
        self.add_beside(&screen.image, false, look, beside);
    }

    fn look(&mut self, look: Look) -> usize {
        self.looks.push(look);
        self.looks.len() - 1
    }
}
