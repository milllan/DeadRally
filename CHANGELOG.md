# Changelog

## Unreleased

- Widescreen races, off by default: `-wide`, or `wide = true` in `config.toml`, shows as much of the track as the screen's shape has room for, up to 21:9. The race itself stays the same.
- HD races, off by default: `-hd`, or `hd = true` in `config.toml`, draws a race at 4 times the original's size, and widescreen unless `-nowide` or `wide = false` says otherwise. The race itself stays the same.
- Smooth motion in HD races: each frame shows the race at the moment it is presented, between the original's 71 steps a second, so the track scrolls evenly on a 60 Hz screen. The race itself stays the same. `-nosmoothmotion`, or `smooth_motion = false`, turns it off.
- `-novsync` presents at the screen's refresh rate instead of as often as it can. A picture that has not changed is no longer presented again, with vsync or without.
- `deadrally-headless motion` measures how evenly an HD race's track moves, and `bench --hz N` what drawing between ticks costs.
- Your own car pictures in HD races: PNG files in a folder `hd` beside `config.toml` show in place of the original's enlarged ones. `deadrally-headless render`, `trace` and `bench` take them with `--hd-pictures DIR`. DeadRally comes with none.
- See-through shadows under your own cars in HD races: palette index 255 in a car picture is its shadow, which darkens the ground and still shows it. Pictures without it look as before.
- Brake lights in HD races, for all four cars: palette index 254 in a car picture is the tail lamps, which light up with a soft glow while the car brakes. Pictures without it look as before.
- Your own car stands out in a pack in HD races: palette indices 244 to 253 in a car picture are paint that is white on your car only. Pictures without them look as before.
- A sharp status bar in HD races: its boards, letters, numbers, bars and speed gauge are drawn at the HD size, in the original's places and colours, and the needle and the bars move between the original's steps. So are the small board (TAB), the pause's box, the money and repair notes and the help's page of keys. The car's picture on the bar is still the original's, enlarged. "DAMAGE" is red, or for two of the cars in the driver's colour, as in the original.
- Smooth smoke, muzzle flashes, sparks, turbo flames, fires, blasts and mines in HD races: the original's shapes, sizes, colours and timing, at the HD size and with soft edges instead of blocky ones.
- Sharp pick-ups, people and splats in HD races: the original's shapes, sizes, colours and timing, at the HD size, with smooth outlines between their colours.
- A sharper track in HD races, with its skid marks, craters and mines and the pictures on its buildings: kerbs, painted lines, arrows and fences without steps, thin slanting lines whole, and the light and the ground's grain as in the original. A race loads in about half the time it took before.
- Sharp menus with `-hd`, from the logos and the title to the results, the Hall of Fame and the credits: the original's letters, frames, faces, cars and backgrounds at twice the size, in the same places, colours and timing. The animations stay as they are.
- Your own cars in the sharp menus too: a file for each car in the folder `hd`, `KUPLA-MENU.png` and so on, shows in the shop, on the licence, in the driver's box and on the results, turning as the original's does and in the driver's colour. A car without one keeps the original's pictures.
- A view that looks further ahead in HD races: it shows more of the track in front of your car at speed, most of all driving up and down, and no longer swings when the car spins. `-lookahead=1` to `=3`, or `look_ahead` in `config.toml`, say how much; `-lookahead=0` or `look_ahead = false` turns it off. The race itself stays the same. `deadrally-headless render`, `trace`, `bench` and `motion` take `--look-ahead N`.
- Practice, with `-hd` and a game on, from the Start Racing menu: any circuit or the Arena alone in your own car, without damage, pick-ups or an end, the turbo full with each lap. Each lap ends with its time and the gap to your best, green or red, Backspace starts again at once, and Escape goes back to the choice of the circuit. The best practice laps are kept in `practice.dat`; the game, its records and its personal best stay as they were.
- A ghost in the practice: your best practice lap on the circuit with your car drives along as a see-through car, in step with your lap. Nothing can touch it, G hides it and brings it back, and `practice.dat` keeps it for the next start. The gap to it shows at three places within the lap too, not only at the line. A `practice.dat` from before is read as it is, and its laps have no ghost until they are beaten; an older DeadRally cannot read the new file. The race itself stays the same.
- The game saves itself after each race, as the shop comes back, into a slot of its own: "Load Game" has it as a ninth row, "Autosave" with the driver's name. The player's own slots and the quicksave are never touched, and the game is the same with it and without. `autosave = false` in `config.toml` turns it off. `deadrally-headless render --deadrally` shows one given with `--save 8:FILE`.
- A race pauses when its window loses the focus, with P's box, and goes on with Enter; the game is silent until the focus is back, in the menus too. A focus lost for less than a quarter of a second changes nothing. `pause_unfocused = false` in `config.toml` turns it off.
- Stereo in races, with HD and without: the other cars' shots, horns, mines, blasts and pick-ups, and the screams, come from their side of the player's car, as loud as before. The race itself stays the same. T turns it in a race, and `stereo` in `config.toml` keeps it. `deadrally-headless render-audio --startup` takes `--stereo`; without it the sound is the original's.
- F11 and F9 with `-hd` switch between the HD picture and the original's of the same moment, in races and in the menus, and F10 steps the look ahead, in the middle of a race too. Only the picture changes, and the next start shows HD again. `deadrally-headless render --hd --original` shows what F11 does.
- A slick look for HD races: F7 switches it on and off at any moment, and `-noslick` or `slick = false` in `config.toml` starts races without it. Fire, blasts, turbo jets and muzzle flashes that light the ground, bullets on their way, sparks, soft headlight beams, thin smoke, and light and shade on rocks and roofs. Only the picture changes; without it every frame is as before. `deadrally-headless render`, `trace` and `bench` take `--slick`.
- HD races have the original's own status bar and small board (TAB), made sharp in the way the menus are: the same art, letters, shades and colours, without the steps. F8 steps at any moment through that, the new one of before and the original's own pixels, which are what F11 shows; `-panel=sharp`, `new` or `original`, or `panel` in `config.toml`, says which a race starts with. Practice races too. `deadrally-headless render`, `trace` and `bench` take `--panel`.
- With `-hd` alone HD races have all there is: the slick look, the look ahead and the sharp status bar. Each can be turned off for one start or for good, and a `config.toml` that names one goes on meaning what it says.
- HD races list the keys that change their picture along the foot of the track, small and half see-through, each with what it is now; the one just pressed lights up. F6 hides the list, `keys = false` in `config.toml` for good. Anywhere else a short note answers the key.
- "HD Picture", a page in Configure of a game with `-hd`: the slick look, the status bar, the look ahead, the smooth motion and the list of keys, each with what it is now, changed with Left, Right or Enter. Without HD Configure is as before.
- What is set there or with F6, F7, F8 and F10 is kept in `config.toml` for the next start. Only that setting's line changes; the file's other lines and comments stay, also when the game's folder is chosen at the first start. A value from the command line is not written. F9 and F11 are not kept.
- The intro's tilt and the race's end cost the computer about half the work they did in HD races; they last as long as before.
- Damage shows on the cars in HD races, for all four: scorched paint in three small steps, at 40, 60 and 80 % damage. The original shows nothing on the track until a car burns.
- `deadrally-headless render` and `trace` take `--wide WIDTHxHEIGHT` for a widescreen race on a screen of that size, and `--hd` for an HD one.
- `deadrally-headless bench` measures how long a race's ticks take, and `bench --menus` the menus'.
- Race records: the best time of each whole race, by circuit, car and number of laps, on the Hall of Fame's records with Up and Down.
- The Hall of Fame keeps every winner; Up and Down scroll past the tenth.
- The last lap of a player who finishes after the winner counts for the best lap and the lap record.
- Remedy's race records and Arena lap records to beat, from Remedy's lap records.
- "It's a new race record" at the finish line, made of the announcer's own calls; with a lap record on the last lap, the lap's call first, then the race's, then "race over".
- `deadrally-headless render --deadrally` renders the game as DeadRally plays it, not as the Windows version.
- Personal best: each game's own best laps and races, saved with it, after See Current Statistics; the statistics count the records the player holds.
- Up and Down never leave the Hall of Fame's best ten.
- The personal best's pages show the circuit's snapshot between the arrows, as the records do, over the whole screen.
- The Arena's snapshot is made of its own track, at its start line, and its name lettered as the circuits' names are.
- A title font of "TRACK RECORDS"'s own letters, the rest drawn in their style, for the personal best's title.
- The game no longer freezes at the sign-up when every driver with a car for one of the races is already in the others, about one new game in 670: a driver with another car takes the last place.

## 1.0.0 (2026-10-10)

The first release, with the whole single-player game. Each milestone was checked against the original; [docs/verification](docs/verification) has the runs and what still differs.

- **M7, 1.0 polish:**
  - the original's `-smooth` and `-nogl` pictures;
  - options kept in `config.toml`;
  - a folder dialog at the first start;
  - packages for Linux, Windows and macOS;
  - the players' README;
  - the race's last key no longer skips the easy race's results page or the end animation, a bug of the Windows version;
  - the menu's welcome line names one universal version for every system, and the next line credits DeadRally's port;
  - the game asks for fullscreen again once its window exists, for macOS;
  - lap records saved as each race ends, so a closed window no longer loses them;
  - the Arena's own lap records, with their page in the Hall of Fame.
- **M6, the full game:**
  - the Adversary's screen;
  - the race in the Arena;
  - the Adversary's animation after the results that first make the player the leader;
  - the end animation and the Hall of Fame entry;
  - the welcome box in a new game's first race.
- **M5, the race's rest:**
  - the opponents' driving;
  - the results, the money and the statistics;
  - the shop's popups after a race: sponsors, deals, the loan shark, the end of the road;
  - the race's other keys;
  - the effect power-up;
  - the shop's cheat words.
- **M4, the race:**
  - the preview and the start;
  - the driving, the walls, the laps and the knocks;
  - the power-ups, the pedestrians, the guns, the mines, the rocket, the fire and the spikes;
  - the pause, the help and the end of the race.
- **M3, the campaign without racing:**
  - the new game, the licence and the sign-up;
  - the saved games and the shop;
  - the purchases, the Underground Market and the hitman's and the steroids' offers;
  - quick save and load.
- **M2, the menus:** the main menu, Configure (volumes, keys, gamepad), the Hall of Fame and the credits, with `dr.cfg` as the original's.
- **M1, the start:** the game's data, pictures, music and effects; the intro, the logos and the title.
- **M0, the foundations:** the workspace, CI on three systems, and the deterministic core.
