use std::sync::Arc;

use deadrally_gamedata::assets::Assets;
use deadrally_gamedata::car_pictures::CarPictures;
use deadrally_gamedata::cups::{CupKind, CupsWon};
use deadrally_gamedata::dr_cfg::DrCfg;
use deadrally_gamedata::practice::PracticeBest;
use deadrally_gamedata::today::TodaysDrive;
use deadrally_gamedata::{GameSettings, HdPicture, RacePanel, Sky};

use crate::large::MenuPictures;
use crate::menu::Menu;
use crate::share::Helping;
use crate::startup::Startup;
use crate::test_scene::TestScene;
use crate::world::{self, Boards, Ground, Ready, Shown3d, Small, Track3d};
use crate::{Frame, Helpers, InputEvent};

/// The whole game state: the original's startup sequence and then its main menu, or the M0
/// test scene.
#[derive(Debug)]
pub struct Game {
    scene: Scene,
    /// The columns of the widescreen races to come (see [`Game::set_wide_race`]).
    wide_race: Option<u32>,
    /// Whether they are HD ones (see [`Game::set_hd_race`]).
    hd_race: bool,
    /// Which opponents they have, when the player can choose (see
    /// [`Game::set_smart_opponents`]), until there is a menu.
    smart_opponents: Option<bool>,
    /// Whether there are races without a game on (see [`Game::set_free_races`]).
    free_races: bool,
    /// Whether an HD race's help has its keys (see [`Game::set_hd_help`]).
    hd_help: bool,
    /// The settings of the page "Game", but the stereo, until there is a menu (see
    /// [`Game::game_settings`]).
    settings: GameSettings,
    /// How those look, until there is a menu, whose page changes it (see [`Game::hd_picture`]).
    picture: HdPicture,
    /// Whether it shows the original's pictures (see [`Game::show_original`]).
    original: bool,
    /// The player's own car pictures, until the menu takes them (see
    /// [`Game::set_car_pictures`]).
    car_pictures: CarPictures,
    /// And who helps to paint them (see [`Game::set_helpers`]).
    helpers: Helping,
    /// The best practice laps, until the menu takes them (see [`Game::set_practice_best`]).
    practice_best: PracticeBest,
    /// The cups won, the same way (see [`Game::set_cups_won`]).
    cups_won: [CupsWon; 2],
    /// The day and its drive, the same way (see [`Game::set_today`]).
    today: Option<u32>,
    todays_drive: Option<TodaysDrive>,
}

/// How HD races look until the host says otherwise.
pub(crate) const AT_THE_START: HdPicture = HdPicture {
    slick: false,
    shake: false,
    map: false,
    panel: RacePanel::New,
    look_ahead: 0,
    smooth_motion: false,
    keys: false,
    lap_times: false,
    sky: Sky::Day,
    camera: deadrally_gamedata::Camera::Above,
};

/// Where the track shows on a moving HD race's frame ([`Game::track_view`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackView {
    /// The first of its columns, right of the status bar as far as that is in; and where they
    /// end, the frame's width. In the HD picture's pixels, whichever picture shows.
    pub left: u32,
    pub columns: u32,
    /// Whether it is in the original's 640x480 window, with black above and below it.
    pub in_window: bool,
    /// Whether it is a practice, and Backspace starts that again.
    pub practice: bool,
    pub retry: bool,
    /// Whether that shows its ghost, when G hides it and brings it back.
    pub ghost: Option<bool>,
    /// Whether K is none of the player's controls, so that it can show the list of the keys.
    pub list_key: bool,
    /// Whether the map shows, when M turns that ([`Game::set_map`]).
    pub map: Option<bool>,
    /// The race's sky, when N turns that ([`Game::set_sky`]).
    pub sky: Option<Sky>,
    /// Whether the sounds come from where they are, when T turns that ([`Game::set_stereo`]).
    pub stereo: Option<bool>,
    /// Whether the race can be shown in 3D ([`Game::show_world`]), when V steps through the views;
    /// none where it never can, or V is one of the player's controls.
    pub world: Option<Ready>,
}

#[derive(Debug)]
enum Scene {
    Test(Box<TestScene>),
    Startup(Box<Startup>),
    Menu(Box<Menu>),
    /// Only while one scene hands over to the next.
    Handover,
}

impl Game {
    /// Starts the original's startup sequence (intro, Apogee, Remedy, title), then the main
    /// menu.
    ///
    /// # Panics
    ///
    /// If the intro letterbox is not 320x200 ([`Assets::load`] guarantees it is).
    #[must_use]
    /// `config` is the player's `dr.cfg` (`assets.menu.default_config` when there is none).
    pub fn new(assets: Assets, config: DrCfg) -> Game {
        Game::with_seed(assets, config, 0)
    }

    /// Like [`Game::new`], with `seed` for the original's random numbers, which it seeds with
    /// the milliseconds since its start as the main menu starts: same seed and same keys, same
    /// drivers and races (spec M3a §2).
    #[must_use]
    pub fn with_seed(assets: Assets, config: DrCfg, seed: u32) -> Game {
        Game {
            scene: Scene::Startup(Box::new(Startup::new(assets, config, seed))),
            wide_race: None,
            hd_race: false,
            smart_opponents: None,
            free_races: false,
            hd_help: false,
            settings: GameSettings::default(),
            picture: AT_THE_START,
            original: false,
            car_pictures: CarPictures::default(),
            helpers: Helping::default(),
            practice_best: PracticeBest::default(),
            cups_won: Default::default(),
            today: None,
            todays_drive: None,
        }
    }

    /// The saved games `DR.SG0`..`DR.SG7` as the host found them, `None` for an empty slot;
    /// for a game that has not reached its menu yet.
    pub fn set_saved_games(&mut self, slot_files: Vec<Option<Vec<u8>>>) {
        if let Scene::Startup(startup) = &mut self.scene {
            let mut slot_files = slot_files;
            slot_files.resize(deadrally_gamedata::save_game::SLOTS, None);
            startup.slot_files = slot_files;
        }
    }

    /// The game saves itself after each race of a game, into the slot
    /// [`deadrally_gamedata::save_game::AUTOSAVE_SLOT`] of its own, for
    /// [`Game::take_saved_game`] to give out, "Load Game" has a row for that save, and while no
    /// game is on the main menu has one above the others that goes on with it at once. `file` is
    /// the last one as the host found it, `None` for none. Off at the start, and always as the
    /// Windows version; for a game that has not reached its menu yet.
    pub fn save_itself(&mut self, file: Option<Vec<u8>>) {
        if let Scene::Startup(startup) = &mut self.scene {
            startup.autosave = Some(file);
            self.settings.autosave = true;
        }
    }

    /// The startup lets a player who is in a hurry go: one Escape in the intro, at a logo or at the
    /// title leads to the main menu, where the original goes on to the next screen, as it still
    /// does on any other key; and the intro sounds at the volumes in `dr.cfg` instead of full ones.
    /// Off at the start, and always as the Windows version; for a game that has not started yet.
    pub fn quick_start(&mut self) {
        if let Scene::Startup(startup) = &mut self.scene {
            startup.quick_start();
            self.settings.quick_start = true;
        }
    }

    /// Enter, Space, Escape or a gamepad's button goes on at once, from now on when `on`, where the
    /// original waits between the shop and a race and back: it ends a wait and takes a fade to its
    /// end in a few ticks. One press ends one of them, and none a page there is to read. The game
    /// itself stays the same, its random numbers and the clock the sabotage uses too: the ticks
    /// passed over are gone through all the same, several in one [`Game::tick`]. Off at the start,
    /// and always as the Windows version.
    pub fn set_quick_screens(&mut self, on: bool) {
        self.settings.quick_screens = on;
        if let Scene::Menu(menu) = &mut self.scene {
            menu.quick_screens = on;
        }
    }

    /// Fixes the clock the sabotage seeds `rand()` from at `ms` (`SDL_GetTicks()` at 0x42DEE1),
    /// as `scripts/reference-run.sh --sabotage-clock` fixes the original's, so a reference run
    /// can be repeated; for a game that has not reached its menu yet.
    pub fn fix_sabotage_clock(&mut self, ms: u32) {
        if let Scene::Startup(startup) = &mut self.scene {
            startup.sabotage_clock = Some(ms);
        }
    }

    /// Keeps the opponents still in the races, as `scripts/reference-run.sh --no-ai` keeps
    /// the original's, for runs checked against it; for a game that has not reached its menu
    /// yet.
    pub fn keep_opponents_still(&mut self) {
        if let Scene::Startup(startup) = &mut self.scene {
            startup.still_opponents = true;
        }
    }

    /// Plays as the original Windows version, for runs checked against it, where DeadRally
    /// differs on purpose (the owner's choices): the key that ends a race is kept for what
    /// follows it, so the Enter that closes the race-over box skips the easy race's results
    /// page (or ends the end animation at once), and the menu's welcome line names the Windows
    /// version. For a game that has not reached its menu yet.
    pub fn as_the_windows_version(&mut self) {
        if let Scene::Startup(startup) = &mut self.scene {
            startup.as_the_windows_version();
        }
    }

    /// The races that start from now on show `columns` columns of the original's pixels (see
    /// [`crate::host::race_columns`]) instead of its 320, as frames of their own size and
    /// aspect; `None`, as at the start, shows them in the original's window. Only the picture
    /// changes: the same seed and keys give the same race. A race under way keeps its width.
    ///
    /// Menus made sharp after it was first called with some ([`Game::sharpen_menus`]) are as wide,
    /// and follow it at once: the original's 640 columns in the middle, and their background beside
    /// them.
    pub fn set_wide_race(&mut self, columns: Option<u32>) {
        self.wide_race = columns;
        match &mut self.scene {
            Scene::Startup(startup) => startup.wide_race = columns,
            Scene::Menu(menu) => menu.wide_race = columns,
            _ => {}
        }
    }

    /// The races that start from now on are drawn at 4 times the original's size, as frames of
    /// their own size and aspect, when `on`; off at the start. It goes with
    /// [`Game::set_wide_race`] or alone, and only the picture changes. A race under way stays as
    /// it is.
    pub fn set_hd_race(&mut self, on: bool) {
        self.hd_race = on;
        if let Scene::Menu(menu) = &mut self.scene {
            menu.set_hd_race(on);
        }
    }

    /// The opponents of the races that start from now on drive DeadRally's own way when `on`,
    /// better than the original's, or as the original's; and the Start Racing menu has a row that
    /// says which and changes it. As at the start, before the first call, and always as the Windows
    /// version, they are the original's and there is no such row. The Adversary drives as ever, and
    /// so does everyone in a race under way.
    pub fn set_smart_opponents(&mut self, on: bool) {
        self.smart_opponents = Some(on);
        if let Scene::Menu(menu) = &mut self.scene {
            menu.set_smart_opponents(Some(on));
        }
    }

    /// An HD game has races without a game on when `on`: its practice, in the six cars as they are
    /// sold, and the Quick Race, in the main menu's row for the multiplayer. Off at the start, when
    /// that is the original's and there is no practice before a game is on; and always as the
    /// Windows version.
    pub fn set_free_races(&mut self, on: bool) {
        self.free_races = on;
        if let Scene::Menu(menu) = &mut self.scene {
            menu.set_free_races(on);
        }
    }

    /// An HD race's help has a page more when `on`, after the original's keys, with those an HD race
    /// has besides, the frontend's own among them ([`Game::track_view`]). Off at the start, and
    /// always as the Windows version.
    pub fn set_hd_help(&mut self, on: bool) {
        self.hd_help = on;
        if let Scene::Menu(menu) = &mut self.scene {
            menu.hd_help = on;
        }
    }

    /// Whether they do now. The player may have changed it, so a host that keeps it asks after each
    /// tick.
    #[must_use]
    pub fn smart_opponents(&self) -> bool {
        let smart = match &self.scene {
            Scene::Menu(menu) => menu.smart_opponents,
            _ => self.smart_opponents,
        };
        smart == Some(true)
    }

    /// Shows the startup's screens and the menus at twice the original's size and sharp, made from
    /// the original's pictures, but the cars the player has own ones for
    /// ([`Game::set_car_pictures`], which goes first, and whose menu cars this takes, so it is
    /// called once), and as wide as its races ([`Game::set_wide_race`], first too, as those who help with the
    /// animations, [`Game::set_helpers`]); for a game whose
    /// races are HD ([`Game::set_hd_race`]) and whose intro has not ended yet. The animations are 4 times
    /// the original's size, and only the picture changes. A menu's pictures are made when it first shows; a frontend
    /// that calls [`MenuPictures::make_all`] on threads of its own has them ready then.
    pub fn sharpen_menus(&mut self) -> Option<Arc<MenuPictures>> {
        match &mut self.scene {
            Scene::Startup(startup) => {
                let cars = self.car_pictures.take_menu_cars();
                Some(startup.sharpen(&cars, self.helpers.clone()))
            }
            _ => None,
        }
    }

    /// The HD races that start from now on show the movement between their ticks when `on`: the
    /// frontend then calls [`Game::draw_between`] before each [`Game::frame`]. Off at the start,
    /// when a frame shows the last tick, as the original does. Only the picture changes.
    pub fn set_smooth_race(&mut self, on: bool) {
        self.set_hd_picture(HdPicture {
            smooth_motion: on,
            ..self.hd_picture()
        });
    }

    /// The view of HD races looks further ahead of the player's car than the original's,
    /// `strength` 1 (a little) to 3 (much), or as far, 0, as at the start. In a race under way it
    /// goes there from where it is. Only the picture changes.
    pub fn set_look_ahead(&mut self, strength: u8) {
        self.set_hd_picture(HdPicture {
            look_ahead: strength,
            ..self.hd_picture()
        });
    }

    /// HD races show the slick look from now on when `on`: fire, shots and blasts that light the
    /// ground, thin smoke, and light and shade on the buildings, in the place of the original's
    /// effects and flat colours. Off at the start. In a race under way it comes at once and at the
    /// same moment. Only the picture changes.
    pub fn set_slick(&mut self, on: bool) {
        self.set_hd_picture(HdPicture {
            slick: on,
            ..self.hd_picture()
        });
    }

    /// The view of HD races is jolted a little from now on when `on`: as a mine goes off near the
    /// player's car, as it crashes hard and as it is wrecked. Off at the start. Only the picture
    /// changes.
    pub fn set_shake(&mut self, on: bool) {
        self.set_hd_picture(HdPicture {
            shake: on,
            ..self.hd_picture()
        });
    }

    /// HD races show a small map of the circuit from now on when `on`: its course with the finish
    /// line, and where the cars are. Off at the start. In a race under way it comes at once, and M
    /// turns it there, unless that is one of the player's controls. Only the picture changes.
    pub fn set_map(&mut self, on: bool) {
        self.set_hd_picture(HdPicture {
            map: on,
            ..self.hd_picture()
        });
    }

    /// HD races show this panel at their left from now on, and the small board that goes with it:
    /// the original's own, that made sharp, or the one drawn anew, as at the start. In a race under
    /// way it comes at once. Only the picture changes.
    pub fn set_panel(&mut self, panel: RacePanel) {
        self.set_hd_picture(HdPicture {
            panel,
            ..self.hd_picture()
        });
    }

    /// HD races have this sky from now on: day, as at the start, night, rain or storm. In a race
    /// under way it comes at once, and N steps through them there, unless that is one of the
    /// player's controls. Only what is seen and heard changes.
    pub fn set_sky(&mut self, sky: Sky) {
        self.set_hd_picture(HdPicture {
            sky,
            ..self.hd_picture()
        });
    }

    /// The sky N has just given a race, when it has since the last call: every race's from then on
    /// ([`Game::hd_picture`]), or this one's alone where it was given one of its own.
    pub fn take_sky_turned(&mut self) -> Option<Sky> {
        match &mut self.scene {
            Scene::Menu(menu) => menu.take_sky_turned(),
            _ => None,
        }
    }

    /// How HD races look now. The player changes it on the page an HD game has in Configure, and
    /// the map and the sky in a race, so a host that keeps it asks after each tick.
    #[must_use]
    pub fn hd_picture(&self) -> HdPicture {
        match &self.scene {
            Scene::Menu(menu) => menu.picture,
            _ => self.picture,
        }
    }

    /// All of [`Game::set_slick`], [`Game::set_panel`], [`Game::set_look_ahead`] and
    /// [`Game::set_smooth_race`] at once; whether the races of the campaign that start from now on
    /// show each lap's time as it ends and the gap to the player's best; and whether the page in
    /// Configure says that races list the keys, which is the host's to do.
    pub fn set_hd_picture(&mut self, picture: HdPicture) {
        self.picture = picture;
        if let Scene::Menu(menu) = &mut self.scene {
            menu.set_picture(picture);
        }
    }

    /// A game whose races and menus are HD shows the original's pictures in their place from now
    /// on, at once and as a game without HD would have them, or the HD ones again; off at the
    /// start. Only what [`Game::frame`] gives out changes, and a race's movement between ticks
    /// stands meanwhile.
    pub fn show_original(&mut self, on: bool) {
        self.original = on;
        match &mut self.scene {
            Scene::Startup(startup) => startup.original = on,
            Scene::Menu(menu) => menu.show_original(on),
            _ => {}
        }
    }

    /// The sounds of a race that belong to another car or to a place on the track come from its side
    /// of the player's car from now on when `on`, or all from the middle, as the original's; and T
    /// turns that in a race, unless it is one of the player's controls. As at the start, before the
    /// first call, they are the original's and T does nothing. Only what is heard changes.
    pub fn set_stereo(&mut self, on: bool) {
        match &mut self.scene {
            Scene::Startup(startup) => startup.sound.stereo = Some(on),
            Scene::Menu(menu) => menu.sound.stereo = Some(on),
            _ => {}
        }
    }

    /// The race under way is seen turned by so many `degrees` from now on, as a car's angle: 0, as each
    /// race begins and as [`Game::show_original`] sets it, is the picture from above, whose top is the
    /// track's; a view in 3D tells what has gone to the left of it ([`Game::world`]). In stereo each sound
    /// comes from where its place is in that view. Only what is heard changes.
    pub fn set_view_turned(&mut self, degrees: f64) {
        if let Scene::Menu(menu) = &mut self.scene {
            menu.set_view_turned(degrees);
        }
    }

    /// Whether they do now. The player may have turned it, so a host that keeps it asks after each
    /// tick.
    #[must_use]
    pub fn stereo(&self) -> bool {
        let stereo = match &self.scene {
            Scene::Startup(startup) => startup.sound.stereo,
            Scene::Menu(menu) => menu.sound.stereo,
            _ => None,
        };
        stereo == Some(true)
    }

    /// In HD races the player hears from now on when `on` which shots hurt a car, theirs and those on
    /// their own, and a car's body as it gets to a worse state; and the music gives way a little to a
    /// heavy crash, a blast close by and the wreck of the player's car. Off at the start. Only what is
    /// heard changes.
    pub fn set_hit_sounds(&mut self, on: bool) {
        match &mut self.scene {
            Scene::Startup(startup) => startup.sound.set_blows(on),
            Scene::Menu(menu) => menu.sound.set_blows(on),
            _ => {}
        }
    }

    /// An HD game shows what is at stake from now on when `on`: the points of the races to sign up
    /// for and how far the campaign is, the driver under contract on the race's boards, and what a
    /// car costs after the trade-in. Off at the start. Only the picture changes.
    pub fn set_stakes(&mut self, on: bool) {
        self.settings.stakes = on;
        if let Scene::Menu(menu) = &mut self.scene {
            menu.set_stakes(on);
        }
    }

    /// All that the page "Game" in an HD game's Configure sets at once: [`Game::set_quick_screens`],
    /// [`Game::set_stakes`], [`Game::quick_start`], [`Game::set_stereo`], whether the game saves itself
    /// ([`Game::save_itself`], which goes first and brings the last such save, also when it does
    /// not now), and whether the host lets a race pause as the player leaves its window. All off at
    /// the start; for a game that has not started yet.
    pub fn set_game_settings(&mut self, settings: GameSettings) {
        self.settings = settings;
        self.set_stereo(settings.stereo);
        if settings.quick_start {
            self.quick_start();
        }
    }

    /// Those settings now. The player changes them on that page, and the stereo with T in a race
    /// too, so a host that keeps them asks after each tick.
    #[must_use]
    pub fn game_settings(&self) -> GameSettings {
        match &self.scene {
            Scene::Menu(menu) => menu.game_settings(),
            _ => GameSettings {
                stereo: self.stereo(),
                ..self.settings
            },
        }
    }

    /// Whether a race, or a practice's, is what shows.
    #[must_use]
    pub fn is_racing(&self) -> bool {
        matches!(&self.scene, Scene::Menu(menu) if menu.racing())
    }

    /// Draws a race that shows the movement between its ticks as it is `fraction` of a tick
    /// after the last one, from 0 up to 1 ([`crate::host::Pacer::fraction`]), for
    /// [`Game::frame`] to give out. At 0 it is the frame the race shows without the movement.
    /// Anything else on the screen stays as the last tick left it, and nothing but the picture
    /// changes.
    pub fn draw_between(&mut self, fraction: f64) {
        if let Scene::Menu(menu) = &mut self.scene {
            menu.draw_between(fraction);
        }
    }

    /// Whether the race that loads or is under way, also in a pause, can give what it shows as data
    /// ([`Game::show_world`]); none without a race, and for one that never can.
    #[must_use]
    pub fn world_ready(&self) -> Option<Ready> {
        match &self.scene {
            Scene::Menu(menu) => menu.world_ready(),
            _ => None,
        }
    }

    /// HD races get ready to give what they show as data ([`Game::show_world`]) when `on`, for a
    /// frontend that draws it in 3D; off at the start. A race under way then makes the rest of its
    /// ground sooner than it would, and one that starts does while it loads. To be called before each
    /// frame: [`Game::world_ground`] has something from the call after the last of it is made.
    pub fn prepare_world(&mut self, on: bool) {
        if let Scene::Menu(menu) = &mut self.scene {
            menu.prepare_world(on);
        }
    }

    /// Which car each driver of the HD race that loads or is under way has, for a frontend to get them
    /// ready.
    #[must_use]
    pub fn world_cars(&self) -> Vec<usize> {
        match &self.scene {
            Scene::Menu(menu) => menu.world_cars(),
            _ => Vec::new(),
        }
    }

    /// The track of the HD race under way and its ground as it is now, once that is ready
    /// ([`Game::prepare_world`]): for a frontend to take it over bit by bit while the picture from
    /// above still shows. Another race has another track.
    #[must_use]
    pub fn world_ground(&self) -> Option<(&Arc<Track3d>, Ground<'_>)> {
        match &self.scene {
            Scene::Menu(menu) => menu.world_ground(),
            _ => None,
        }
    }

    /// The HD race under way gives what it shows as data from now on when `on` ([`Game::world`]), in
    /// the place of the picture from above, for which nothing is painted then; or that picture. At
    /// once, also where it stands; but not before it is ready.
    pub fn show_world(&mut self, on: bool) {
        if let Scene::Menu(menu) = &mut self.scene {
            menu.show_world(on);
        }
    }

    /// What the HD race shows now, for a view in 3D, of the moment [`Game::draw_between`] was last
    /// asked for; [`Game::frame`] is not painted then. None while it does not show that: not asked
    /// for, not ready, or not such a race, by night and in the rain, in the race's intro and at its
    /// end, in the help, and while the original's picture shows.
    #[must_use]
    pub fn world(&self) -> Option<Shown3d<'_>> {
        match &self.scene {
            Scene::Menu(menu) => menu.world(),
            _ => None,
        }
    }

    /// The boards over that world, of the same moment: to be asked for after it and before the next tick.
    /// They are painted by this call, so a frontend that has the graphics chip draw the world does it
    /// while that is at work.
    pub fn world_boards(&mut self) -> Option<Boards<'_>> {
        match &mut self.scene {
            Scene::Menu(menu) => menu.world_boards(),
            _ => None,
        }
    }

    /// A small picture of the race under way that its world names.
    #[must_use]
    pub fn small_picture(&self, small: Small) -> Option<world::Picture> {
        match &self.scene {
            Scene::Menu(menu) => menu.small_picture(small),
            _ => None,
        }
    }

    /// These help with what an HD game's pictures take: the load of the races that start from now on
    /// and what they show, and the animations of menus made sharp after this; nobody at the start.
    /// The pictures are the same with them and without.
    pub fn set_helpers(&mut self, helpers: Arc<dyn Helpers>) {
        let helpers = Helping::by(helpers);
        if let Scene::Menu(menu) = &mut self.scene {
            menu.helpers = helpers;
        } else {
            self.helpers = helpers;
        }
    }

    /// The HD races that start from now on show `pictures` in the place of the original's cars
    /// enlarged, for the sheets it has; none at the start. So do the menus that are made sharp from
    /// now on ([`Game::sharpen_menus`]). Only the picture changes: the cars still meet as the
    /// original's pictures do.
    pub fn set_car_pictures(&mut self, pictures: CarPictures) {
        if let Scene::Menu(menu) = &mut self.scene {
            menu.car_pictures = pictures;
        } else {
            self.car_pictures = pictures;
        }
    }

    /// The next game saved, by the player or by itself ([`Game::save_itself`]), that no call has
    /// given out yet: its slot and the file to write, which the host keeps out of the game folder.
    pub fn take_saved_game(&mut self) -> Option<(usize, Vec<u8>)> {
        match &mut self.scene {
            Scene::Menu(menu) => menu.take_saved_game(),
            _ => None,
        }
    }

    /// The best practice laps as the host found them; none at the start. The practice is part of a
    /// game whose races are HD ([`Game::set_hd_race`]).
    pub fn set_practice_best(&mut self, best: PracticeBest) {
        if let Scene::Menu(menu) = &mut self.scene {
            menu.set_practice_best(best);
        } else {
            self.practice_best = best;
        }
    }

    /// The best practice laps' file ([`PracticeBest::parse`]) to write, when a lap has been kept
    /// since the last call.
    pub fn take_practice_best(&mut self) -> Option<Vec<u8>> {
        match &mut self.scene {
            Scene::Menu(menu) => menu.take_practice_best(),
            _ => None,
        }
    }

    /// The cups of a kind won with each car as the host found them; none at the start. The cups are
    /// among the races without a campaign ([`Game::set_free_races`]).
    pub fn set_cups_won(&mut self, kind: CupKind, won: CupsWon) {
        if let Scene::Menu(menu) = &mut self.scene {
            menu.set_cups_won(kind, won);
        } else {
            self.cups_won[kind as usize] = won;
        }
    }

    /// The kind and the file of the cups won ([`CupsWon::parse`]) to write, when one has been won
    /// since the last call.
    pub fn take_cups_won(&mut self) -> Option<(CupKind, Vec<u8>)> {
        match &mut self.scene {
            Scene::Menu(menu) => menu.take_cups_won(),
            _ => None,
        }
    }

    /// The day, a number of the host's that is another each day: the practice of an HD game offers one
    /// medal for it, a step up from what the player has, and another one the next day. None at the
    /// start, and then it offers none. A game that runs past midnight has the new day's from the next
    /// time the practice opens, so a host may tell the day as often as it likes.
    pub fn set_today(&mut self, day: Option<u32>) {
        self.today = day;
        if let Scene::Menu(menu) = &mut self.scene {
            menu.set_today(day);
        }
    }

    /// The drive offered last, as the host found it: while its day is not over it stays.
    pub fn set_todays_drive(&mut self, drive: Option<TodaysDrive>) {
        if let Scene::Menu(menu) = &mut self.scene {
            menu.set_todays_drive(drive);
        } else {
            self.todays_drive = drive;
        }
    }

    /// The file of the drive for today ([`TodaysDrive::parse`]) to write, when one has been chosen
    /// since the last call.
    pub fn take_todays_drive(&mut self) -> Option<Vec<u8>> {
        match &mut self.scene {
            Scene::Menu(menu) => menu.take_todays_drive(),
            _ => None,
        }
    }

    /// The M0 test scene, which needs no game data: `-testscene`, headless runs and CI.
    #[must_use]
    pub fn test_scene() -> Game {
        Game {
            scene: Scene::Test(Box::new(TestScene::new())),
            wide_race: None,
            hd_race: false,
            smart_opponents: None,
            free_races: false,
            hd_help: false,
            settings: GameSettings::default(),
            picture: AT_THE_START,
            original: false,
            car_pictures: CarPictures::default(),
            helpers: Helping::default(),
            practice_best: PracticeBest::default(),
            cups_won: Default::default(),
            today: None,
            todays_drive: None,
        }
    }

    pub fn input(&mut self, event: InputEvent) {
        match &mut self.scene {
            Scene::Test(scene) => scene.input(event),
            Scene::Startup(scene) => scene.input(event),
            Scene::Menu(scene) => scene.input(event),
            Scene::Handover => unreachable!("no scene hands over between calls"),
        }
    }

    /// Advances the simulation by exactly one 14 ms tick.
    pub fn tick(&mut self) {
        match &mut self.scene {
            Scene::Test(scene) => scene.tick(),
            Scene::Startup(scene) => scene.tick(),
            Scene::Menu(scene) => scene.tick(),
            Scene::Handover => unreachable!("no scene hands over between calls"),
        }
        if matches!(&self.scene, Scene::Startup(startup) if startup.finished())
            && let Scene::Startup(startup) = std::mem::replace(&mut self.scene, Scene::Handover)
        {
            let mut menu = startup.into_menu();
            menu.wide_race = self.wide_race;
            menu.set_free_races(self.free_races);
            menu.hd_help = self.hd_help;
            menu.set_hd_race(self.hd_race);
            menu.set_smart_opponents(self.smart_opponents);
            menu.begin_with(&self.settings);
            menu.set_practice_best(std::mem::take(&mut self.practice_best));
            for kind in CupKind::ALL {
                menu.set_cups_won(kind, self.cups_won[kind as usize]);
            }
            menu.set_today(self.today);
            menu.set_todays_drive(self.todays_drive);
            menu.set_picture(self.picture);
            menu.original = self.original;
            menu.car_pictures = std::mem::take(&mut self.car_pictures);
            menu.helpers = std::mem::take(&mut self.helpers);
            self.scene = Scene::Menu(Box::new(menu));
        }
    }

    /// While a race runs, its frame and each car's state in the original's layout, for
    /// comparing with the original's memory (`scripts/reference-watch.py`, spec M4c). A practice's, a
    /// Quick Race's and a cup's have their own random numbers beside the campaign's.
    #[must_use]
    pub fn race_trace(&self) -> Option<String> {
        match &self.scene {
            Scene::Menu(scene) => scene.race_trace(),
            _ => None,
        }
    }

    /// Where the track shows on the frame [`Game::frame`] gives out while an HD race moves: not in
    /// its intro, a pause, the help or its end. For what a frontend lays over it.
    #[must_use]
    pub fn track_view(&self) -> Option<TrackView> {
        match &self.scene {
            Scene::Menu(menu) => menu.track_view(),
            _ => None,
        }
    }

    /// While an HD race moves, where its frame's view has its top left corner on the track, in the
    /// frame's pixels, for measuring how evenly the track moves (`deadrally-headless motion`).
    #[must_use]
    pub fn hd_race_view(&self) -> Option<(i32, i32)> {
        match &self.scene {
            Scene::Menu(scene) => scene.hd_race_view(),
            _ => None,
        }
    }

    /// In the menus, their count of waits, the background's copper row and the pulse
    /// (0x456BA0, 0x456754 and 0x45EAA4 in the original), for comparing with the original's
    /// memory (`scripts/reference-watch.py`'s `.menus` log, spec M7).
    #[must_use]
    pub fn menu_waits(&self) -> Option<(u32, usize, i64)> {
        match &self.scene {
            Scene::Menu(scene) => Some(scene.menu_waits()),
            _ => None,
        }
    }

    /// In the menus and the races, the ticks since the menus took over as the original would count
    /// them: more than there were calls of [`Game::tick`] once a key has cut a wait short
    /// ([`Game::set_quick_screens`]).
    #[must_use]
    pub fn ticks_gone_by(&self) -> Option<u32> {
        match &self.scene {
            Scene::Menu(scene) => Some(scene.ticks_gone_by()),
            _ => None,
        }
    }

    /// In the menus and the races, everything of the game under way, `rand()` and `dr.cfg`
    /// included, for checking that something leaves it alone.
    #[must_use]
    pub fn campaign_trace(&self) -> Option<String> {
        match &self.scene {
            Scene::Menu(scene) => Some(scene.campaign_trace()),
            _ => None,
        }
    }

    /// In the menus and the races, the wait the menu stands at, what the Quick Race's page is set to, and
    /// whether the race is over, for checking which screens may change the campaign (`deadrally-headless monkey`).
    #[must_use]
    pub fn screen_trace(&self) -> Option<String> {
        match &self.scene {
            Scene::Menu(scene) => Some(scene.screen_trace()),
            _ => None,
        }
    }

    /// The race under way goes on with the player's car driven as a trial's by
    /// [`crate::trials::Pilot::Good`], for checking what follows a race won.
    pub fn drive_player(&mut self) {
        if let Scene::Menu(menu) = &mut self.scene {
            menu.drive_player();
        }
    }

    /// The player chose to exit the game and its end screen is over: the frontend should close.
    #[must_use]
    pub fn quit_requested(&self) -> bool {
        matches!(&self.scene, Scene::Menu(menu) if menu.quit_requested())
    }

    /// The bytes of `dr.cfg` when the original would write the file (at start-up, on leaving
    /// Configure, after the end screen); `None` otherwise. The frontend writes them to
    /// DeadRally's own copy.
    pub fn take_config(&mut self) -> Option<Vec<u8>> {
        match &mut self.scene {
            Scene::Startup(scene) => scene.take_config(),
            Scene::Menu(scene) => scene.take_config(),
            Scene::Test(_) => None,
            Scene::Handover => unreachable!("no scene hands over between calls"),
        }
    }

    #[must_use]
    pub fn frame(&self) -> Frame<'_> {
        match &self.scene {
            Scene::Test(scene) => scene.frame(),
            Scene::Startup(scene) => scene.frame(),
            Scene::Menu(scene) => scene.frame(),
            Scene::Handover => unreachable!("no scene hands over between calls"),
        }
    }

    /// Appends the interleaved stereo samples produced since the last call
    /// (`AUDIO_FRAMES_PER_TICK * AUDIO_CHANNELS` per tick).
    pub fn take_audio(&mut self, out: &mut Vec<i16>) {
        match &mut self.scene {
            Scene::Test(scene) => scene.take_audio(out),
            Scene::Startup(scene) => scene.take_audio(out),
            Scene::Menu(scene) => scene.take_audio(out),
            Scene::Handover => unreachable!("no scene hands over between calls"),
        }
    }
}
