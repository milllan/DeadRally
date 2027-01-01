//! The keys that change how an HD game looks while it runs: F7 the slick look, F8 the panel,
//! F10 the look ahead, F9 and F11 the original's picture; and F6, which outside
//! a race sets whether races begin with the list of them ([`crate::key_strip`]).
//! Each is answered with what it is now. All but the original's picture are kept ([`crate::keeper`]),
//! and a page in Configure changes them too. A race's own M, the map, N, the sky, V, the view, and T, the
//! stereo, are on that list as well, and where there is room Insert, which saves a picture ([`crate::snapshots`]).

use deadrally_core::host::KeyList;
use deadrally_core::world::Ready;
use deadrally_core::{Game, TrackView};
use deadrally_gamedata::{Camera, HdPicture, LOOK_AHEAD_MOST};
use sdl3::keyboard::Scancode;

/// What the list says of the key that saves a picture.
const SAVES: &str = "INS PHOTO";

/// How the game looks now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switches {
    pub picture: HdPicture,
    /// Whether the original's picture shows in its place.
    pub original: bool,
}

pub fn on(on: bool) -> &'static str {
    if on { "ON" } else { "OFF" }
}

impl Switches {
    /// Whether `key` is one of them; with HD on they do not reach the game.
    pub fn has(key: Scancode) -> bool {
        use Scancode::{F6, F7, F8, F9, F10, F11};
        matches!(key, F6 | F7 | F8 | F9 | F10 | F11)
    }

    /// Whether `key` changes only the picture from above, and nothing of the view in 3D the race has: Tilted
    /// frames what that picture does, and so looks ahead with it.
    pub fn is_for_above(&self, key: Scancode) -> bool {
        match key {
            Scancode::F7 => true,
            Scancode::F10 => self.picture.camera != Camera::Tilted,
            _ => false,
        }
    }

    /// `key` pressed, while the race shows `in_3d` or not: what it changes in `game`, and the lines that
    /// say so.
    pub fn press(&mut self, key: Scancode, game: &mut Game, in_3d: bool) -> Vec<String> {
        let picture = &mut self.picture;
        let line = match key {
            Scancode::F6 => {
                picture.keys = !picture.keys;
                format!("LIST OF KEYS {}", on(picture.keys))
            }
            Scancode::F7 => {
                picture.slick = !picture.slick;
                format!("SLICK LOOK {}", on(picture.slick))
            }
            Scancode::F8 => {
                picture.panel = picture.panel.next();
                format!("PANEL: {}", self.panel_name())
            }
            Scancode::F10 => {
                picture.look_ahead = (picture.look_ahead + 1) % (LOOK_AHEAD_MOST + 1);
                match picture.look_ahead {
                    0 => "LOOK AHEAD OFF".to_owned(),
                    strength => format!("LOOK AHEAD {strength} OF {LOOK_AHEAD_MOST}"),
                }
            }
            _ => {
                self.original = !self.original;
                game.show_original(self.original);
                return vec![format!("{} PICTURE", self.picture())];
            }
        };
        game.set_hd_picture(self.picture);
        if key == Scancode::F6 {
            vec![line]
        } else if in_3d && self.is_for_above(key) {
            vec![line, "SHOWS FROM ABOVE".to_owned()]
        } else {
            self.shows_in_hd(line)
        }
    }

    /// `line` on a part of the HD picture; and, while the original's shows, that it is only there.
    pub fn shows_in_hd(&self, line: String) -> Vec<String> {
        let mut lines = vec![line];
        if self.original {
            lines.push("SHOWS IN HD".to_owned());
        }
        lines
    }

    /// The key that shows the list in the race on `track`: K, or F6 for who drives with that.
    pub fn list_key(track: TrackView) -> Scancode {
        if track.list_key {
            Scancode::K
        } else {
            Scancode::F6
        }
    }

    /// V pressed in the race on `track`: the next view, and the lines that say so; `ready` is whether
    /// the one in 3D could show at once.
    pub fn step_view(&mut self, game: &mut Game, track: TrackView, ready: bool) -> Vec<String> {
        self.picture.camera = self.picture.camera.next();
        game.set_hd_picture(self.picture);
        let camera = self.picture.camera;
        let mut lines = vec![match camera {
            Camera::Above => "VIEW FROM ABOVE".to_owned(),
            camera => format!("{} VIEW", camera.name().to_uppercase()),
        }];
        let why_not = match track.world {
            _ if !camera.is_3d() => None,
            _ if self.original => Some("SHOWS IN HD"),
            Some(Ready::Now) if ready => None,
            _ => Some("IN A MOMENT"),
        };
        lines.extend(why_not.map(str::to_owned));
        lines
    }

    /// This computer cannot do it: the view from above from now on, also for the next start.
    pub fn leave_3d(&mut self, game: &mut Game) {
        if self.picture.camera.is_3d() {
            self.picture.camera = Camera::Above;
            game.set_hd_picture(self.picture);
        }
    }

    fn panel_name(&self) -> String {
        self.picture.panel.name().to_uppercase()
    }

    fn picture(&self) -> &'static str {
        if self.original { "ORIGINAL" } else { "HD" }
    }

    /// The keys that do something in the race on `track`, which shows `in_3d` or not, and what each is now,
    /// the one pressed last `lit`; F12 where it does: `smooth` whether the frame is smoothed.
    pub fn list(
        &self,
        (track, in_3d): (TrackView, bool),
        lit: Option<Scancode>,
        smooth: Option<bool>,
    ) -> Vec<(String, bool)> {
        let ahead = match self.picture.look_ahead {
            0 => "OFF".to_owned(),
            strength => strength.to_string(),
        };
        // What F7 to F10, M and N change does not show in the original's picture.
        let in_hd = if self.original { "IN HD: " } else { "" };
        let list_key = Switches::list_key(track);
        let mut list = vec![
            (Some(list_key), format!("{} KEYS", list_key.name())),
            (
                Some(Scancode::F7),
                format!("{in_hd}F7 SLICK {}", on(self.picture.slick)),
            ),
            (
                Some(Scancode::F8),
                format!("F8 PANEL {}", self.panel_name()),
            ),
            (Some(Scancode::F10), format!("F10 AHEAD {ahead}")),
        ];
        if let Some(map) = track.map {
            list.push((Some(Scancode::M), format!("M MAP {}", on(map))));
        }
        if let Some(sky) = track.sky {
            let sky = sky.name().to_uppercase();
            list.push((Some(Scancode::N), format!("N {sky}")));
        }
        if track.world.is_some() {
            // By the word a player looks for who has never pressed it.
            let in_3d = match self.picture.camera {
                Camera::Above => "OFF".to_owned(),
                camera => camera.name().to_uppercase(),
            };
            list.push((Some(Scancode::V), format!("V 3D {in_3d}")));
        }
        list.retain(|(key, _)| !(in_3d && key.is_some_and(|key| self.is_for_above(key))));
        list.push((Some(Scancode::F11), format!("F11 {}", self.picture())));
        if let Some(smooth) = smooth {
            list.push((Some(Scancode::F12), format!("F12 SMOOTH {}", on(smooth))));
        }
        if let Some(stereo) = track.stereo {
            list.push((Some(Scancode::T), format!("T STEREO {}", on(stereo))));
        }
        if track.retry {
            list.push((None, "BACKSPACE RETRY".to_owned()));
        }
        if let Some(shows) = track.ghost {
            list.push((None, format!("G GHOST {}", on(shows))));
        }
        if track.practice {
            list.push((None, "ESC LEAVE".to_owned()));
        }
        let letters: usize = list.iter().map(|(_, text)| text.len() + 2).sum();
        if letters + SAVES.len() <= KeyList::room(track) {
            list.push((Some(Scancode::Insert), SAVES.to_owned()));
        }
        // F9 is F11's other key, and F6 the list's own.
        let lit = lit.map(|key| match key {
            Scancode::F9 => Scancode::F11,
            Scancode::F6 => list_key,
            key => key,
        });
        let list = list.into_iter();
        list.map(|(key, text)| (text, key.is_some() && key == lit))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadrally_gamedata::{RacePanel, Sky};

    const START: Switches = Switches {
        picture: HdPicture {
            slick: true,
            panel: RacePanel::Sharp,
            look_ahead: 2,
            smooth_motion: true,
            keys: true,
            lap_times: true,
            shake: true,
            map: true,
            sky: Sky::Day,
            camera: deadrally_gamedata::Camera::Above,
        },
        original: false,
    };

    /// Each key goes round through all it has and says each time what it is now, also while the
    /// original's picture hides it; F9 gives the original's look as F11 does, since a desktop may
    /// keep either for itself.
    #[test]
    fn each_key_steps_its_own_switch_and_says_so() {
        let mut game = Game::test_scene();
        let mut now = START;
        let mut press = |now: &mut Switches, key, lines: &[&str]| {
            assert!(Switches::has(key));
            assert_eq!(now.press(key, &mut game, false), lines, "{key:?}");
            assert_eq!(game.hd_picture(), now.picture, "{key:?}");
        };
        press(&mut now, Scancode::F7, &["SLICK LOOK OFF"]);
        for text in ["PANEL: NEW", "PANEL: ORIGINAL", "PANEL: SHARP"] {
            press(&mut now, Scancode::F8, &[text]);
        }
        for text in ["LOOK AHEAD 3 OF 3", "LOOK AHEAD OFF", "LOOK AHEAD 1 OF 3"] {
            press(&mut now, Scancode::F10, &[text]);
        }
        press(&mut now, Scancode::F9, &["ORIGINAL PICTURE"]);
        press(&mut now, Scancode::F7, &["SLICK LOOK ON", "SHOWS IN HD"]);
        let ahead = ["LOOK AHEAD 2 OF 3", "SHOWS IN HD"];
        press(&mut now, Scancode::F10, &ahead);
        press(&mut now, Scancode::F11, &["HD PICTURE"]);
        press(&mut now, Scancode::F6, &["LIST OF KEYS OFF"]);
        press(&mut now, Scancode::F6, &["LIST OF KEYS ON"]);
        assert_eq!(now, START);
        assert!(!Switches::has(Scancode::F12) && !Switches::has(Scancode::F5));
    }

    /// In 3D the slick look and the look ahead change nothing that one sees: a player who tries them there
    /// would take the keys for broken. So they are not on its list, and say where they show.
    #[test]
    fn what_is_for_the_picture_from_above_says_so_in_3d() {
        let seen_from = |camera| Switches {
            picture: HdPicture {
                camera,
                ..START.picture
            },
            ..START
        };
        let (mut game, mut now) = (Game::test_scene(), seen_from(Camera::High));
        let mut press = |key, lines: &[&str]| {
            assert_eq!(now.press(key, &mut game, true), lines, "{key:?}");
        };
        press(Scancode::F7, &["SLICK LOOK OFF", "SHOWS FROM ABOVE"]);
        press(Scancode::F10, &["LOOK AHEAD 3 OF 3", "SHOWS FROM ABOVE"]);
        press(Scancode::F8, &["PANEL: NEW"]);
        press(Scancode::F6, &["LIST OF KEYS OFF"]);
        press(Scancode::F11, &["ORIGINAL PICTURE"]);
        // Tilted looks ahead as that picture does.
        let mut tilted = seen_from(Camera::Tilted);
        let mut press = |key, lines: &[&str]| {
            assert_eq!(tilted.press(key, &mut game, true), lines, "{key:?}");
        };
        press(Scancode::F7, &["SLICK LOOK OFF", "SHOWS FROM ABOVE"]);
        press(Scancode::F10, &["LOOK AHEAD 3 OF 3"]);
        press(Scancode::F10, &["LOOK AHEAD OFF"]);
        let track = TrackView {
            left: 256,
            columns: 1536,
            in_window: false,
            practice: false,
            retry: false,
            ghost: None,
            list_key: true,
            map: Some(true),
            sky: Some(Sky::Day),
            stereo: Some(true),
            world: Some(Ready::Now),
        };
        for (camera, in_3d, of_above) in [
            (Camera::Above, false, &["F7 ", "F10 "][..]),
            (Camera::Tilted, true, &["F10 "]),
            (Camera::High, true, &[]),
            (Camera::Bonnet, true, &[]),
        ] {
            let list = seen_from(camera).list((track, in_3d), None, None);
            let has = |key: &str| list.iter().any(|(text, _)| text.starts_with(key));
            let there = ["F7 ", "F10 "].into_iter().filter(|key| has(key));
            assert_eq!(there.collect::<Vec<_>>(), of_above, "{camera:?}");
            assert!(has("F8 ") && has("V ") && has("M "));
        }
    }

    /// V goes round, and says why a view in 3D does not show at once: a player who sees nothing change
    /// would take the key for broken.
    #[test]
    fn v_says_why_the_view_is_not_there_yet() {
        let mut game = Game::test_scene();
        let track = |world| TrackView {
            left: 256,
            columns: 1536,
            in_window: false,
            practice: true,
            retry: true,
            ghost: None,
            list_key: true,
            map: None,
            sky: None,
            stereo: None,
            world: Some(world),
        };
        let mut now = START;
        for (world, ready, original, second) in [
            (Ready::Now, true, false, None),
            (Ready::Now, false, false, Some("IN A MOMENT")),
            (Ready::Soon, false, false, Some("IN A MOMENT")),
            (Ready::Now, true, true, Some("SHOWS IN HD")),
        ] {
            now.original = original;
            let lines = now.step_view(&mut game, track(world), ready);
            assert_eq!(lines[0], "TILTED VIEW");
            assert_eq!(lines.get(1).map(String::as_str), second);
            assert_eq!(game.hd_picture().camera, Camera::Tilted);
            for next in ["HIGH VIEW", "CHASE VIEW", "BONNET VIEW", "VIEW FROM ABOVE"] {
                assert_eq!(now.step_view(&mut game, track(world), ready)[0], next);
            }
            assert_eq!(game.hd_picture().camera, Camera::Above);
        }
        // Without a chip V does nothing, so it has to go by itself.
        now.step_view(&mut game, track(Ready::Now), false);
        now.leave_3d(&mut game);
        assert_eq!(game.hd_picture().camera, Camera::Above);
    }

    /// The list names the keys that do something now and what each is, and lights the one just
    /// pressed; a practice's own keys only in a practice.
    #[test]
    fn the_list_says_what_each_key_is_now() {
        let race = TrackView {
            left: 256,
            columns: 1536,
            in_window: false,
            practice: false,
            retry: false,
            ghost: None,
            list_key: true,
            map: Some(true),
            sky: Some(Sky::Day),
            stereo: Some(true),
            world: None,
        };
        let text = |list: Vec<(String, bool)>| {
            let items = list.into_iter().map(|(text, lit)| {
                let ends = if lit { ["<", ">"] } else { [""; 2] };
                format!("{}{text}{}", ends[0], ends[1])
            });
            items.collect::<Vec<_>>().join("  ")
        };
        assert_eq!(
            text(START.list((race, false), Some(Scancode::F8), None)),
            "K KEYS  F7 SLICK ON  <F8 PANEL SHARP>  F10 AHEAD 2  M MAP ON  N DAY  \
             F11 HD  \
             T STEREO ON  INS PHOTO"
        );
        // It has room for the longest too.
        let storm = TrackView {
            sky: Some(Sky::Storm),
            ..race
        };
        assert!(text(START.list((storm, false), None, None)).ends_with("INS PHOTO"));
        // On a 4:3 screen it would make the whole list smaller.
        let narrow = TrackView {
            columns: 1280,
            ..race
        };
        assert!(!text(START.list((narrow, false), None, None)).contains("INS"));
        let original = Switches {
            original: true,
            picture: HdPicture {
                look_ahead: 0,
                ..START.picture
            },
        };
        let practice = TrackView {
            practice: true,
            retry: true,
            ghost: Some(true),
            list_key: false,
            map: Some(false),
            sky: Some(Sky::Storm),
            stereo: None,
            world: Some(Ready::Soon),
            ..race
        };
        assert_eq!(
            text(original.list((practice, false), Some(Scancode::F9), Some(false))),
            "F6 KEYS  IN HD: F7 SLICK ON  F8 PANEL SHARP  F10 AHEAD OFF  M MAP OFF  N STORM  \
             V 3D OFF  <F11 ORIGINAL>  \
             F12 SMOOTH OFF  BACKSPACE RETRY  G GHOST ON  ESC LEAVE"
        );
    }
}
