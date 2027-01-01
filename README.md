# DeadRally

Original Death Rally reincarnation for modern systems: a clean, native, 64-bit reimplementation of *Death Rally for Windows* (Remedy, 2009) for Windows, macOS and Linux, written in Rust.

**Status:** the whole single-player game, from the intro to the race against the Adversary and the end, played as the original plays it. Every part was checked against the original, screen by screen and often frame by frame ([docs/verification](https://github.com/victortrnka/DeadRally/blob/master/docs/verification)). Version 1.0.0 is the first release. [The project brief](https://github.com/victortrnka/DeadRally/blob/master/docs/PROJECT_BRIEF.md) covers the goal, the approach and the roadmap.

DeadRally contains no game data. You need your own copy of the game: *Death Rally (Classic)* on Steam (free) or Remedy's 2009 freeware release for Windows. DeadRally reads its files and never changes them.

## What this fork adds

This is a fork of [victortrnka/DeadRally](https://github.com/victortrnka/DeadRally), which did the hard part: the whole game. This fork adds a modern picture to the races and the menus. The new picture is off unless you switch it on, and the race itself stays the same: the same driving, opponents, damage and money.

![The same race four times: the original look, widescreen, HD, and HD with new car pictures](https://github.com/user-attachments/assets/8c23eb9f-a7ba-41c8-ac62-9f4195ac5aa0)

- **[HD races](#hd-races)** (`-hd`): drawn at 4 times the size, with sharp buildings, over the whole screen.
- **Sharp menus** with them, that fill a wide screen: the original's screens at twice the size, with clean letters, frames, faces and cars.
- **[Widescreen races](#widescreen-races)**: more of the track, no bars at the sides. HD races are widescreen by themselves; `-wide` gives it to races in the original look.
- **Smooth motion** in HD races: even scrolling on any screen, with less work for the computer.
- **[A slick look](#the-slick-look)** in HD races: fire, jets, shots and blasts that light the ground, soft headlights, thin smoke, and light and shade on rocks and roofs. F7 switches it at any moment.
- **The original's status bar made sharp** in HD races, and a view that looks further ahead of a fast car. Keys [compare all of it](#the-keys-to-compare) with the original's look at any moment.
- **A small jolt of the view** in HD races when a mine goes off beside you, in a hard crash and as your car is wrecked.
- **[A small map](#the-map)** of the circuit in HD races, with the four cars on it. M hides it.
- **[Your own car pictures](#your-own-car-pictures)**: HD cars from a folder on your computer, on the track, in the menus and on the status bar.
- **[Pages in Configure](#the-pages-in-configure)** with `-hd`: how the races look and what DeadRally adds round them, set in the game, explained in a line there and kept for the next start.
- **[Quick Race](#quick-race)** with `-hd`: any circuit and any car, guns and three opponents, without a campaign, and again with one key; [other rules](#other-rules), a knockout among them; [a sky of your choice](#the-sky-and-a-wet-road), with a road that is wet in the rain; or [a cup](#cup) of four races with a winner.
- **[Practice](#practice)** with `-hd`: any circuit alone, a quick retry, a ghost of your best lap, the gap to it, and medals to win.
- **[A view in 3D](#the-view-in-3d)** of every HD race, from four places: as from above but leaned back a little, high behind your car, close behind it, and from in it. V steps through them and back to the picture from above, with which you begin.
- **[Night, rain and storm](#night-rain-and-storm)** in HD races, seen and heard: headlights, lamps and blasts that light a dark track, a wet road that mirrors them, and lightning. N steps through them; races start by day.
- **[Stereo](#stereo)**, with HD and without: shots, horns, blasts and screams come from where they are. On by itself.
- **[Hits you can hear](#hits-you-can-hear)** in HD races: metal when your shots hit, a duller knock when you are hit, and music that steps back for a crash. On by itself.
- **[The automatic save](#the-automatic-save)** after each race of a campaign, and ["Continue"](#a-quick-start) at the top of the main menu, which goes on with it at once. On by itself.
- **[Quick screens](#quick-screens)**: a key ends the waits between the races. On by itself.
- **[Smart opponents](#smart-opponents)**, if you want a fight: they drive a line, brake for bends and shoot when it hits. Off by itself, with HD and without.
- **[A pause when you leave the window](#leaving-the-window)**: the race waits and the sound stops. On by itself.

These are not in the releases yet: [build this fork from source](#building-from-source) to try them.

*The tracks and the status bar in the pictures are Remedy's original art, shown from a player's own copy of the game.*

## Playing

1. **Get the game's files.**
   - Steam: install *Death Rally (Classic)*. On Linux or macOS, `steamcmd` can fetch its Windows files (see [CONTRIBUTING.md](https://github.com/victortrnka/DeadRally/blob/master/CONTRIBUTING.md)).
   - Or unpack Remedy's 2009 freeware release.
2. **Get DeadRally** for your system from the [releases](https://github.com/victortrnka/DeadRally/releases) and unpack it:
   - Windows: `deadrally.exe`. It is not signed, so the first time Windows may warn: choose "More info", then "Run anyway".
   - Linux: `deadrally`.
   - macOS: `DeadRally.app`. It is not signed by a known developer, so macOS refuses it the first time. Then open System Settings, Privacy & Security, and choose "Open Anyway" there (on macOS 14 and older, right-clicking the app and choosing Open also works). Or run `xattr -dr com.apple.quarantine DeadRally.app` once.
3. **Start it.** The first time, it asks for the folder of your copy of the game, the one with `MENU.BPA` in it; Steam's `Death Rally` folder above it works too. It remembers the folder.

### Options

The 2009 version's command-line options work as they did, and DeadRally adds a few:

| Option | What it does |
|---|---|
| `-window` | starts in a window instead of fullscreen; Alt+Enter switches at any time |
| `-smooth` | smooths the race and the animations when they are scaled up; F12 switches at any time |
| `-nogl` | the original's software picture: 640x480, the race doubled, shown at a whole scale |
| `-wide` | DeadRally's: races as wide as the screen, see [Widescreen races](#widescreen-races); HD races are so without it |
| `-nowide` | DeadRally's: HD races and menus in the original's 4:3 shape |
| `-hd` | DeadRally's: races drawn at 4 times the original's size, as wide as the screen, and sharp menus and films, see [HD races](#hd-races) |
| `-nosmoothmotion` | DeadRally's: HD races show only the original's 71 steps a second, not the movement between them |
| `-lookahead=N` | DeadRally's: how much further than the original's the view of HD races looks ahead of your car at speed: `=1` a little, `=2` as without this option, `=3` much, `=0` not at all; F10 steps through them at any time |
| `-noslick` | DeadRally's: HD races start without [the slick look](#the-slick-look); F7 switches it at any time |
| `-panel=NAME` | DeadRally's: the status bar of HD races: `sharp`, the original's made sharp, as without this option; `original`, the original's own pixels; `new`, another one drawn anew; F8 steps through them at any time |
| `-smartopponents` | DeadRally's: [smart opponents](#smart-opponents) for this start; `-nosmartopponents` the original's |
| `--data <dir>` | the game's folder, for this start only |
| `-novsync` | does not wait for the screen's refresh, but shows frames at its rate by the clock; try it if the game stutters |

To keep options for every start, write them into DeadRally's `config.toml`. As in the original, the command line can only switch an option on (or, with `-novsync` and `-nosmoothmotion`, vsync and the smooth motion off), so one written there stays for every start until it is taken out of the file. A few can be given either way and win over the file: `-wide` and `-nowide`, `-slick` and `-noslick`, `-lookahead=` with a number, `-panel=`, and `-smartopponents` and `-nosmartopponents`.

```toml
data_path = "/home/me/games/DeathRally"
window = true
smooth = true
nogl = false
vsync = true
wide = true
hd = true
smooth_motion = true
look_ahead = true    # or false, or 1 to 3
slick = true
panel = "sharp"      # or "original" or "new"
keys = true          # HD races begin with a list of their keys
lap_times = true     # each lap's time and gap in HD races
map = true           # the small map of the circuit in HD races
shake = true         # false: blasts and crashes do not jolt the view of HD races
sky = "day"          # or "night", "rain" or "storm" in HD races
camera = "above"     # or "tilted", "high", "chase", "bonnet": HD races in 3D
view_rows = 800      # or 1200, 960 or 640: how fine the 3D picture is; the game finds that out and writes it
autosave = true      # false: the game does not save itself after each race
quick_start = true   # false: Esc skips one screen of the start, and the intro plays at full volume
quick_screens = true # false: the waits between the races take as long as in the original
stakes = true        # false: HD games do not show points, contracts and trade-ins
changing_sky = false # true: each race of the campaign has a sky of its own, to look at
stereo = true        # false: all of a race's sounds from the middle, as in the original
hit_sounds = true    # false: hits are not heard in HD races, and the music does not give way to a crash
smart_opponents = false  # true: DeadRally's own opponents
pause_unfocused = true   # false: the race and the sound go on when you leave the window
quick_race = true    # false: no "Quick Race" and no cup in the main menu, and no practice without a campaign
todays_drive = true  # false: the practice offers no medal for the day
```

### Widescreen races

With `-wide` (or `wide = true` in `config.toml`) a race fills the screen: 384 of the original's pixels across on a 16:10 screen and 424 on 16:9, instead of 320, up to 21:9. The added columns show more of the track; nothing is stretched, and the status bar keeps its size and place. Races in the original look are 4:3 unless you switch it on; [HD races](#hd-races) are widescreen unless you switch it off.

- The race itself stays the same: the same driving, opponents, damage and money, only more of it in view.
- A race takes the shape the screen or the window has as it starts. A window resized during a race gets black bars until the next one.
- With HD the menus fill the screen too: what you read and choose stays where and as large as it is on a 4:3 screen, and the background's light and the lines at the foot run on to both sides. The logos, the title and the credits fade out there. In the original look the menus stay 4:3, and so do the animations.
- With `-nogl` it does nothing: that picture is the original's 640x480 window.

### HD races

With `-hd` (or `hd = true` in `config.toml`) races are drawn at 4 times the original's size each way. That alone gives you all of this:

- **Sharp races:** buildings, cars, text and the track with its skid marks and craters. The pictures are made from your own copy of the game each time a race loads, which takes about a quarter of a second longer; most of the track is made while the cars wait for the green light.
- **The whole screen,** as [widescreen races](#widescreen-races).
- **Smooth movement:** the race moves as often as your screen shows a frame, not only at the original's 71 steps a second, so the track scrolls evenly.
- **[The slick look](#the-slick-look):** fire, shots and blasts that light the ground, and light and shade on rocks and roofs.
- **[Night, rain and storm](#night-rain-and-storm)** at a key: every circuit at another hour. Races start by day.
- **A view that looks further ahead** of your car at speed, most of all driving up and down.
- **The original's status bar, made sharp:** the same picture, letters, colours and steps, without the blocky edges.
- **[Lap times](#lap-times):** each lap ends with its time and the gap to your best.
- **[A map](#the-map)** of the circuit in the corner, with the cars on it.
- **A jolt of the view,** three of the original's pixels at the most and over in the sixth part of a second, as a mine goes off near your car, as you crash hard into a wall or a car, and as you are wrecked. The status bar and all there is to read stand still.
- **Damage that shows** on the cars: scorched paint from 40 % on, a little more at 60 and at 80 %.
- **Sharp menus,** logos, title and credits, at twice the original's size: the same letters, frames, faces, cars and backgrounds in the same places and colours, made while the intro runs, and [as wide as the screen](#widescreen-races). With [your own car pictures](#your-own-car-pictures) the cars in them are yours.
- **Sharp films:** the intro, the Adversary's animation and the end, at 4 times the original's size, frame by frame at the same moments: straight edges and smooth shades, and the road's grain as it was.

The race itself stays the same: the same driving, opponents, damage and money. The picture is always filtered when it is scaled to the screen, so `-smooth` and F12 do not change it. With `-nogl` HD does nothing: that picture is the original's 640x480 window.

If your Wayland desktop is enlarged, to 125 % or more, the game still uses every pixel your screen has, in menus, films and races, and all of it is as large as on a desktop that is not. On a Mac with a Retina screen it does not yet, nor with `-nogl`, nor where the game runs by X11 on such a desktop.

#### The keys to compare

These work at any moment, in a pause, behind the help and in the menus too, and show the same moment another way:

| Key | What it does |
|---|---|
| **F11** or **F9** | the original's picture and back, in races as wide as the HD one: one key for the original's look, whatever else is on |
| **F7** | the slick look on and off |
| **F8** | the status bar: the original's made sharp, a new one, the original's own pixels |
| **F10** | how far the view looks ahead: off, 1, 2 or 3; from above and in Tilted |
| **K** or **F6** | in a race, shows the list of these keys and hides it again. F1 has them too, with what they do |

A race begins with a list of them along the foot of the track, which fades after ten seconds; K brings it back, and then it stays until you press K again. It says what each is now, M for [the map](#the-map), N for the [sky](#night-rain-and-storm), V for the [view in 3D](#the-view-in-3d) and T for the [stereo](#stereo); the one you press lights up. If you drive with K, F6 does it. In a practice it has Backspace, G and Esc too. Elsewhere, or with the list hidden, a short note at the bottom right says it. Only the picture changes. What you set with F7, F8, F10, M, N, V and T is kept for the next start, but for N in a race whose sky was chosen before it or changes by itself, where it counts for that race; F9 and F11 are not, so a start always shows HD. With `keys = false`, "List of Keys" on the page in Configure or F6 outside a race, races begin without the list, and K still shows it. With HD on the F keys cannot drive the car; without it they are keys like any other.

#### Saving a picture

With `-hd` **Insert**, or the key left of 1, saves what is on the screen, in a race, a menu or a film: a PNG named by the date and the time, in the folder `DeadRally` of your pictures folder. It has the HD picture's size, 1280x960 or as wide as the race or the menu is, without the notes and the list of keys; after F11 it is the original's picture. The game goes on meanwhile, and a note says "PICTURE SAVED", or "PICTURE NOT SAVED" when the folder cannot be written to.

#### The pages in Configure

With `-hd` "Configure" in the main menu has two more rows, each with a page of its own. On these pages, and on the rows that open them, the line at the foot of the screen says in a sentence what the chosen row does. So it does for "Quick Race" in the main menu, and for "Practice" and "Opponents" in the Start Racing menu.

"HD Picture" shows what is set now: the slick look, the status bar, the look ahead, the smooth motion, the list of keys, the lap times, the shake and the [map](#the-map). Left and Right change a row at once, Enter steps it on, and Esc goes back. F6 to F11 work there too.

"Game" has the rest in the same way:

| Row | What it does | In `config.toml` |
|---|---|---|
| Skip Waits | [a key goes on at once](#quick-screens) where the original waits before and after a race | `quick_screens` |
| Show Stakes | [points, the driver under contract and what a car costs](#what-is-at-stake) where you need them | `stakes` |
| Autosave | [the game saves itself](#the-automatic-save) after each race; off, "Continue" and the "Autosave" row are gone too, and the last save is kept | `autosave` |
| Stereo | [you hear where the others are](#stereo); T in a race sets the same | `stereo` |
| Pause When Away | [a race pauses](#leaving-the-window) when you switch to another window | `pause_unfocused` |
| Sky | [day, night, rain or storm](#night-rain-and-storm), to look at, in the campaign and the practice; N in a race sets the same. "Changing" gives each race of the campaign another sky than the last | `sky`, `changing_sky` |
| Quick Start | [one Esc leads to the main menu](#a-quick-start); it counts from the next start | `quick_start` |

DeadRally writes what you set, on the pages or with the keys, into `config.toml`, half a second later or as the game ends. It changes only that setting's line: your other settings and your comments stay as they are. What you give on the command line holds for that start and is not written, unless you then change that setting in the game. If the file cannot be read or written, your change holds until you quit.

#### To turn a part off

On [the page "HD Picture" in Configure](#the-pages-in-configure), in `config.toml` for every start, or on the command line for one. The whole screen is not on the page:

| | In `config.toml` | On the command line |
|---|---|---|
| The slick look | `slick = false` | `-noslick` |
| Looking further ahead | `look_ahead = false` | `-lookahead=0` |
| The sharp status bar | `panel = "original"` or `"new"` | `-panel=original` or `-panel=new` |
| The smooth movement | `smooth_motion = false` | `-nosmoothmotion` |
| The whole screen | `wide = false` | `-nowide` |
| The list of keys as a race begins | `keys = false` | |
| The lap times | `lap_times = false` | |
| The jolts of the view | `shake = false` | |
| The map | `map = false`, or M in a race | |

#### The map

At the bottom right of the track is a small see-through map of the circuit: the course as a thin line in its true shape, a stroke across it at the finish line, and a dot for each car in its own colour. Yours is larger, with a white ring. A wreck is a cross. In a [practice](#practice) the ghost has a dot too. It is there in every race, a [Quick Race](#quick-race) and the Arena included.

**M** in a race hides it and brings it back, and what you set is kept for the next start. If you have put one of your controls on M, it stays that control, and the page in Configure or `map` in `config.toml` sets the map. The original's picture (F11) has no map, nor has a game without `-hd`.

#### Lap times

As you end a lap of a race, its time and the gap to your best show at the top of the track for three seconds, green when you were faster and red when slower. Your best is your personal best lap in this game on that circuit with that car, then the best of the race under way once that is better. [Practice](#practice) laps do not count.

After the race "Your statistics" says "NEW BEST" and by how much under the best lap and the race's time when they beat your personal best. A first time says nothing: there was nothing to beat.

#### Night, rain and storm

**N** in a race goes from day to night, rain, storm and back to day, at any moment. A note says which it is, and it is kept for the next start, as `sky` in `config.toml`. If you have put one of your controls on N, it stays that control.

- **Night:** the track lies in a dark, cool light. Every car has headlights that light the road and stop at walls, so you may see somebody come before they are round the bend, and red lamps at the back that flare as it brakes. The lamps painted beside the tracks stay lit, and shots, jets, blasts and burning wrecks light what is round them. The darkest circuits lose the least, and the other cars, people and pick-ups shine a little of their own. An armed mine has a small red lamp that blinks.
- **Rain:** a grey day. Drops fall past you towards the road and splash there, puddles have the sky and the lights in them, wet asphalt shines under the lamps, and cars pull spray behind them. The rain washes skid marks out within some eight seconds. You hear it, well under the engines, and softer still under shots and calls.
- **Storm:** night and heavy rain, and every 12 to 25 seconds lightning, which shows the whole track for a moment, with its thunder after it. It never turns the screen white.

The panel, the map and all there is to read stay as bright as by day, and F11 shows the original's picture without any weather. Only what you see and hear changes: the road is as dry to drive on as ever, and the race is the same tick by tick. Only a [Quick Race](#the-sky-and-a-wet-road) or a Four Seasons Cup in the rain has a wet road. "Sky: Changing" on [the page "Game"](#the-pages-in-configure) gives each race of the campaign another sky than the last; N in such a race turns that race's alone. It works with the slick look and without. In the dark a frame takes longer to draw than by day, on a fast computer by less than a millisecond; up to four processors share the work, and with only one it is about two.

#### What is at stake

The sign-up shows the points of each race's first three places over its entries, and in the first line at the foot where your campaign stands: which race this is, how many points you are behind the leader, and in how many races you won your best campaign, if the Hall of Fame has one under your name at this difficulty.

In a race with a contract from the hitman a red gun's sight on the status bar marks the driver you are paid to stop, whichever bar you have. It is crossed out once their car is a wreck. The small board (TAB) does not show it.

In the shop each car says what it does to your money before you press Enter: the refund for your own car, what you then pay or get back, and what you have left or are short of.

The game itself stays the same. "Show Stakes" on [the page "Game" in Configure](#the-pages-in-configure), or `stakes = false` in `config.toml`, turns it off.

#### The slick look

The slick look draws the effects anew, at the original's times and places. Without it (F7, `-noslick` or `slick = false`) an HD race has the original's effects, only sharper.

- A wreck's fire, a mine's blast, turbo jets and muzzle flashes are drawn anew, from white over yellow to red without steps, and light the ground and the cars round them.
- Bullets show on their way, and sparks fly where they hit.
- A shot that hurts a car throws a short, bright spray of metal off it, which goes along with the car: plain to see for your own shots and for those that hit you, calmer where others shoot each other. Walls, wrecks and cars that have finished only spark.
- Headlights are two soft beams. The smoke of the tires is thin and breaks up.
- Rocks, walls and roofs have light and shade, from the side the original's own colours are lit from.
- The race, the times and places at which all this shows, the track, the cars and the status bar stay as they are.

A frame takes up to 1.4 times as long to draw as without it.

#### The view in 3D

**V** in an HD race turns it into 3D: the same track, its buildings, lamps and rocks with their sides. Each V goes on to the next view, and the camera flies there:

- **Tilted**: the picture from above, leaned back a little. It never turns, so left and right stay what they are from above; your car is where it was on the screen, and you see at least as far to every side. By day it has the same dark and light too, where the other views lift the shadows.
- **High**: from behind your car and high over it, with much of the road ahead in sight.
- **Chase**: from close behind your car.
- **Bonnet**: from in your car, over its bonnet.
- **From above**: the picture as it always was, until you press V for the first time.

High, Chase and Bonnet look to where the road goes, so they turn into a bend a little before you do, and not with the car when it spins. If you get stuck across the road, High and Chase come round behind you after a second, so that you see where your nose points. The first V takes about two seconds until all is ready; the race goes on from above, and a note stays until then. The race itself stays the same, tick by tick. A note says which view it is, and it is kept for the next start, as `camera` in `config.toml`. What stands between you and your car, the road just before it, or another car or a mine near by, is see-through. It is there in every HD race: the campaign, Quick Races and cups by all rules, and the practice, on all circuits both ways round and in the Arena.

The houses have windows, the road is clean asphalt or sand with sharp lines instead of the original's large dots, and beyond the track's edge the town, the rocks or the jungle go on. [Night, rain and storm](#night-rain-and-storm) show too, and N turns them there as from above: headlights and street lamps light the road, windows are lit, and the puddles lie where they lie in the picture from above, so on a wet road they are the ones to drive round.

All of a fight is in it: shots with their flashes and where they hit, smoke, dust and spray off the wheels, mines with their lamps, blasts, rockets, wrecks that burn, people, power-ups and what they gave, brake lights, and cars that look the more shot up the more they are damaged. People, power-ups and mines are never made see-through. While the mushroom works the whole view sways. F10, the look ahead, works in Tilted as it does from above. In the other three, and F7, the slick look, in all four, it changes nothing: there they are not on the list of keys, and a note says where they show. If you have put one of your controls on V, it stays that control, and `camera` in `config.toml` sets the view.

The picture is as fine as your computer gets to the screen in time: 640, 800, 960 or 1200 rows, the last where the game's window has at least as many. The first race has 800. After one in which more than a frame in a hundred came too late the next has a size less, and after an easy one a size more; but what was too much is tried again only after three easy races in a row, and the next time nine. Within a race it never changes, the status bar and the texts are as sharp at every size, and the next start goes on with it (`view_rows` in `config.toml`).

It needs a graphics chip with Vulkan, Direct3D 12 or Metal; without one a note says so and everything is as before. Your own 3D models of the cars, `KUPLA.glb`, `PICKUP.glb`, `SEDAN.glb`, `CAMARO.glb`, `PORCHE.glb`, `LOTUS.glb` and `SPECIAL.glb`, go in the folder `hd` beside `config.toml`: in metres, looking along x, standing on the ground under their middle, with one material whose colour picture's alpha is how much of a place is the driver's paint, and wheels as nodes called `wheel_fl`, `wheel_fr`, `wheel_rl` and `wheel_rr`. Only the outside shows, the side from which a triangle's corners run anticlockwise. Its emissive picture says in red what is a tail lamp, in green what is a head lamp, and in blue what glows by itself. A second material called `damage` with pictures of its own shows as the car is damaged, `KUPLA-wreck.glb` once it is a wreck and `KUPLA-spikes.glb` on a car with spikes, and so for the others. `person-0.glb` to `person-2.glb` with nodes `step_0` to `step_7`, `fall_0`, `fall_1`, `fallen` and `pool`, `mine.glb` with `body` and `lamp`, and the power-ups (`pickup-1-ammo.glb`, `pickup-2-turbo.glb`, `pickup-3-money.glb`, `pickup-4-mushroom.glb`, `pickup-5-repair.glb`, `pickup-6-pills.glb`, `pickup-7-money-big.glb`, `pickup-8-repair-big.glb`) go there too. A car, a person or a mine without one is a simple one, soot and all; power-ups are the original's pictures, standing on the track.

#### Your own car pictures

With `-hd`, DeadRally looks for car pictures in a folder `hd` beside `config.toml` and shows them in place of the original's enlarged ones. It comes with none. A car without a file keeps the original's pictures.

![The original car pictures enlarged, beside new ones](https://github.com/user-attachments/assets/c2b9be35-0813-4336-9e8f-7100dd14ad77)

The new cars in these pictures are 3D models made for this fork and rendered in every direction. They are not included:

![The seven new cars: Vagabond, Dervish, Sentinel, Shrieker, Wraith, Deliverator and the Adversary's](docs/images/hd-cars.png)

- **Names:** `KUPLA.png`, `PICKUP.png`, `SEDAN.png`, `CAMARO.png`, `PORCHE.png` and `LOTUS.png`, each also with `-S` for the car with spikes (`KUPLA-S.png`), and `SPECIAL.png` for the Adversary's car. Capitals count on Linux.
- **Format:** PNG, 8-bit indexed, 2560x960 pixels: 96 pictures of 160x160 in rows of 16. The first has the car's nose up, and each next one is turned 3.75 degrees further to the left.
- **Pixels:** the numbers of the game's palette. 0 is clear, and 15 (dark) to 24 (light) are the car's colour, which becomes each driver's own. The colours stored in the PNG are only for looking at it: the game does not use them.
- **Shadow:** 255 is the car's shadow. It is no colour: the ground under it shows, darkened. A sheet without it shows as it is, so a shadow drawn in black (1) stays black.
- **Brake lights:** 254 is the tail lamps. They are dark red, and bright red with a soft glow round them while the car brakes. A sheet without it has no brake lights, nor have the original's enlarged pictures.
- **Your car's mark:** 244 (dark) to 253 (light) are the car's colour, as 15 to 24, where a mark tells your car from the others: a stripe over the roof, say. It is white on your car and the driver's own colour on every other. A sheet without them has no mark, nor have the original's enlarged pictures.
- **In the menus** the shop, the licence, the driver's box and the results show `KUPLA-MENU.png`, `PICKUP-MENU.png`, `SEDAN-MENU.png`, `CAMARO-MENU.png`, `PORCHE-MENU.png` and `LOTUS-MENU.png`: PNG, 8-bit indexed, 1536x1152 pixels, pictures of 192x128 in rows of 8. The first 64 are a full turn, 5.625 degrees each, from the front and with the nose to the right first; the 65th is the car standing. 0 is clear, 64 (dark) over 79 (full) to 95 (light) are the driver's colour, and 1 to 15 are greys. Leave out 16 to 31, 96 to 127, 176 to 182 and 192 to 255: they change while a menu shows.
- **On the status bar** of HD races, the sharp one and the new one, your own car is the 16th picture of the same file, the nose to the right and a little nearer: as long as the original's, in your colour, and darker, scorched and bent as the damage grows.
- A file that cannot be used gets a warning when the game starts, and that car keeps the original's pictures.
- Only the picture changes. The cars still touch as the original's do.
- The files are read once, when the game starts: the 13 for races take about a tenth of a second and 31 MB of memory, the 6 for the menus a few hundredths of a second and 10 MB more.

### Quick Race

With `-hd`, "Quick Race" in the main menu, where the original has the "Multiplayer" nobody can choose, is a race at once, with a campaign under way or without one. Left and Right choose one of the 18 circuits, Up and Down one of the six cars as they are sold, Enter races and Esc goes back.

- It is a real race: guns, damage, pick-ups, wrecks, and all the keys of a race. The opponents are the original's or the [smart ones](#smart-opponents), as "Opponents" in the Start Racing menu says.
- **The opponents** are three of the game's drivers in cars that are a match for yours, the same three for each car, so you get to know them. You start last. Nobody has mines, spikes or rocket fuel, and there is no money on the track: ammunition and repairs lie there.
- The two cheapest cars race 4 laps and the others 5, a minute and a half or so.
- **After the race** the page shows your place, and everybody's time and best lap. When you lose it names who won, and after the next race on that circuit in that car it says whether you beat them. Enter races again, and the arrows choose another circuit or car. The choice stays until you close the game.
- **Before the race** the page says who takes part, and in two or three lines how the race is won.
- Esc in the race asks, as in any race; who gives up comes back to the page without a result.
- Nothing of a campaign changes: no money, points, damage, records, personal best or saved game.

### Other rules

R on the Quick Race's page steps through the rules of the race. The circuit, the car and the opponents stay the same.

- **Knockout:** from lap 2 on the last car is out each time the leader comes to the line, and the last one left wins. A car wrecked in a lap is the one that is out in it. In the last quarter of a lap three falling beeps sound, and the last driver's board and their dot on the map flash red. If it is you, the top of the view says so.
- **Mine run:** the usual laps with six mines for everybody and no guns. What you lay on this lap is there on the next.
- **Last car standing:** no finish line. Everybody has full ammunition and two mines, each lap brings a quarter of the ammunition back, and there are no repairs. After a minute, with a countdown before it, every car loses 1 % of its health a second. The places are by health. Hiding does not help: who gets no further round the track for 12 seconds loses 5 % a second.

Who is out sees their place at once. A cup is always of ordinary races.

### The sky and a wet road

S on the Quick Race's page steps through day, night, rain, storm and a surprise, which is one of the four and another from race to race. The race has that sky whatever you have set with N, and keeps it for its rules: in rain and storm the road is wet, for everybody and to the end.

- **Less grip:** cars slide further in bends and take longer to brake.
- **Puddles** lie on the inside of many bends and at the side of long straights, always in the same places. A wheel in one throws up water, and you hear it. The puddle slows the car a good deal and has hardly any grip, and with two wheels in it the car is pulled to that side until you steer against it. The middle of the road is dry everywhere, and so is the start.
- **Two mines each:** one beside a puddle takes the dry way round it. A mine run has its six.
- The race says WET ROAD as it starts. With N, F7 or F11 you change only its look, and with N only in this race: the road stays wet and the puddles still show, and with N and F11 the race says so again.

It goes with all the [other rules](#other-rules). Laps take some 7 % longer than on a dry road. No best lap or record is kept of a Quick Race, wet or dry, and the practice is always dry.

### Cup

C on the Quick Race's page turns to the cup's, once more to the Four Seasons Cup's, and back: four races on four circuits, new ones for each cup, against the same three opponents as in the car's Quick Race. Up and Down choose the car, and Enter starts the cup.

- **Points** are those of the campaign's hard race: 10, 7 and 4 for the first three places and none for the last, wrecked or not. With equal points the one who was better in the last race is ahead.
- **After each race** the page has that race's times and points, the cup's table, your places so far and the next circuit. Enter goes on. The car is repaired for each race.
- Who gives up a race, with Esc in it as ever, is last in it, and the cup goes on. Esc on the page asks whether to leave the cup; it is over then, as it is when you close the game.
- **Before the last race** the page says what wins you the cup, such as "WIN, OR COME 2ND AHEAD OF LEE VICE", or that it is yours already or out of reach.
- **After the last race** the page shows the winner. If that is you, the trophy is yours, in gold and with the title's music.
- **The Four Seasons Cup** is the same with a sky for each race: by day, in the rain, by night and in a storm, the second and the last on [a wet road](#the-sky-and-a-wet-road). The page shows the forecast beside each circuit.
- The page counts the cups you have won with each of the six cars, the Four Seasons' apart. They are kept in `cups.dat` and `seasons.dat` for the next start.

### Practice

With `-hd`, "Practice" in the Start Racing menu lets you drive any of the 18 circuits or the Arena alone. Left and Right choose the circuit, Up and Down the car, Enter drives and Esc goes back.

- **The car:** first your own with its upgrades, repaired; then the six as they are sold, without upgrades, so that you can drive one before you buy it. A borrowed car has a best lap and a ghost of its own, apart from your own car's, even if it is the same model.
- **Without a campaign** it is there too, before your first and after your last, with the six cars as sold. You drive under the name and in the colour of the game that "Continue" would go on with, or of the last one you played.
- There are no opponents, weapons, pick-ups or damage, the turbo is full again at the start of each lap, and the laps do not end.
- **The ghost:** your best practice lap on that circuit with that car drives along as a see-through, pale blue car. It starts as your lap starts and is where that lap was after as long. Nothing can touch it. A better lap is the ghost from the next lap on, and it is kept for the next time you play. **G** hides it and brings it back, unless one of your controls is G.
- **The gap:** at the end of each lap its time shows at the top of the track, and under it how far it is off your best before it: green when faster, red when slower. A quarter, half and three quarters of the way round, the gap at that place shows there for a moment, smaller.
- **What the gaps are to:** always the ghost's lap, also while it is hidden. Until there is a ghost, the gap at the line is to your personal best of this game (with your own car) or your best practice lap, whichever is faster, and there is none within the lap. A best practice lap from before there were ghosts has none until you beat it.
- The first lap after a start begins standing and the others flying, and the ghost is your best lap of either kind. So the first lap is usually behind it.
- **Backspace starts again** at once, in the race or in its intro: the car is back on the grid, and the green light comes 0.84 seconds later. If you have put one of your controls on Backspace, it stays that control.
- **Esc** goes back to the choice of the circuit without asking. There your last five laps on that circuit with that car show, the latest first and the best of them marked, until you close the game. A lap you gave up is not among them.
- **From the sign-up:** P drives the circuit under the cursor at once, in your own car, and Esc comes back to the sign-up as you left it: the same drivers, the same moment, the same music. Once you have signed up, P still works while the screen shows who drives.
- **Medals:** each circuit has a gold, a silver and a bronze time for each car, and for your own car as it is upgraded now. The page shows the three times and the medal your best practice lap is worth; a lap that wins you one, or a better one, says so as it ends. Bronze is for a clean lap, gold is hard. Laps from before there were medals count. When you buy an engine or tires your car's times get faster too, so a medal can become a lesser one until you drive better.
- **The next gold:** with a car as it is sold the page also says how many of the 19 golds you have with it, which of the others is nearest and how much your best lap there is too slow. **N** goes to that circuit. It shows in the place of your personal bests, which are there with your own car.
- **All medals:** **M** shows all 114 on one page, the circuits down and the six cars as sold across, each place in gold, silver, bronze or dark, with the golds and the cups of both kinds won with each car under it. The arrows go to any place, and the right side says your best lap there, the times and what is missing. Enter drives it at once and Esc in the practice comes back to the table. The nearest gold still missing has a blue mark, and N goes there. When you win a gold, you come back on the next nearest. Esc goes back to the practice's page.
- **Today's drive:** one medal you have not won yet, another one each day. It is a step up from what you have with that car or on that circuit, so never a gold where you have no silver. The practice's page says which at the top left, the page with all medals marks it with a white diamond, and **T** goes there on both; Enter drives it. It stays the same until midnight, also after a restart, and once you have won it the pages say it is done. Nothing is lost if you leave it. `todays_drive = false` in `config.toml` turns it off.
- Nothing of your game changes: no money, damage, records or personal best. The best practice laps are kept in a file of their own, for all your games together.

### Stereo

In a race you hear where the others are: a shot, a horn, a mine or its blast, a pick-up or a scream comes from its side of your car, never more than two thirds of the way, and as loud as before. In [3D](#the-view-in-3d) that is its side in the view, whichever way the camera looks. A crash of your own, your engine, shots and horn, the announcer and the music stay in the middle, and the race itself is the same.

**T** in a race switches it off and on, so that you can compare; a note says what it is now, and HD races have it on the list of keys. If you have put one of your controls on T, it stays that control. What you set is kept for the next start, as `stereo` in `config.toml`.

### Hits you can hear

In an HD race the guns fire all the time, and now you hear whether they do anything:

- **You hit a car:** a short, quiet ring of metal from its side.
- **You are hit:** a duller knock, from the side of whoever shoots.
- **A car gets to a worse state,** where its paint shows more soot, or is wrecked: a crunch, deeper for a wreck, and softer the further away it is.
- **You crash hard, a mine goes off beside you or your car is wrecked:** the music steps back a little for a second, longer for the wreck, and comes back softly.

In a long burst you hear at most six hits a second, the first the loudest. The other cars' hits on each other stay silent. It is the same in every look, by day and in the rain, and the race itself does not change. The effects' volume in Configure and F3 count for these sounds too. `hit_sounds = false` in `config.toml` turns all of it off.

### Smart opponents

"Start Racing" in the main menu has a row "Opponents": Original, as the game always was, or Smart. Enter, Left or Right changes it at any time, and it counts from the next race; what you set is kept for the next start. A race with smart opponents says so while the lights count down, unless it has a wet road or other rules to tell; a Quick Race's page says it then.

- **They drive better:** a line through the bends and braking for them, the turbo on straights with some kept back, round cars, mines and wrecks in time, and quickly off a wall or a car that pushes them. They shoot only when it hits, drop a mine for who is close behind, and fetch a repair or ammunition when they need it.
- **They do not cheat:** the same cars, engines, armour, turbo, ammunition and mines, and nobody's engine changes in a race. The original slows down who leads you and speeds up who is behind you; here nobody is.
- **Each is different.** How good one is follows from the place in the ranking and the game's difficulty: the first ones are hard to beat, the last ones and those of an easy game are not much faster than the original's. Each has a way of driving that stays from race to race.
- They race each other as much as you. Money, damage and points are worked out as before, and the Adversary drives as ever.

### Leaving the window

When you switch to another window, a race or a practice pauses as with P, and Enter goes on when you are back. The game is silent meanwhile, in the menus too. In the race's intro, its boxes and the help it is only silent, and a race pauses as its intro ends if you are still away. Once your car is wrecked or has finished, the race goes on to its end without you. A focus lost for less than a quarter of a second changes nothing. `pause_unfocused = false` in `config.toml` turns all of it off.

### The automatic save

After each race the game saves itself, as you come back to the shop, and nothing shows or sounds. "Load Game" then has a ninth row, "Autosave" with your driver's name. It is always the last race's, also one you left, were wrecked in or did not enter, and it never touches your own slots or the quicksave. A game that is over is not saved. `autosave = false` in `config.toml` turns it off and takes the row away.

### A quick start

- **Go on at once:** while no game is on and there is an [automatic save](#the-automatic-save), the main menu has "Continue" with your driver's name at the top, already chosen. Enter, and you are in the shop of that game. With `-hd` the line at the foot says how it stands: your car, your rank, the races you have won and the points to the leader. "Show Stakes" turns that off with [the rest](#what-is-at-stake).
- **One Esc** in the intro, at a logo or at the title leads straight to the main menu. Any other key goes one screen on, as in the original.
- **The intro** plays at the volumes set in Configure. The original always plays it at full volume. `quick_start = false` in `config.toml` brings back that and the original's Esc.

### Quick screens

Between the shop and a race, and on the way back, the original makes you wait: fades, the full sign-up, "Prepare to race", the race's intro, more than 16 seconds a round. Enter, Space, Esc or a gamepad's button goes on at once there. One press ends one wait, and never a page you have not read. The race's countdown and its lights stay, also in HD. The game is the same with a key and without: the same drivers, races and money. `quick_screens = false` in `config.toml` turns it off.

### Where DeadRally keeps its files

DeadRally keeps `config.toml` in its own folder. Next to it are `dr.cfg`, with the volumes, the keys and the Hall of Fame, the saved games `DR.SG0` to `DR.SG7`, [the automatic save](#the-automatic-save) `DR.SG8`, `practice.dat` with your best [practice](#practice) laps and how you drove them (4 KB or so for each circuit and car), `cups.dat` and `seasons.dat` with the number of [cups](#cup) of either kind won with each car, `today.dat` with [today's drive](#practice), and the folder `hd` if you make one for [your own car pictures](#your-own-car-pictures) or [3D models](#the-view-in-3d).

| System | Folder |
|---|---|
| Linux | `~/.config/deadrally` |
| macOS | `~/Library/Application Support/DeadRally` |
| Windows | `%APPDATA%\DeadRally\config` |

Where it has no `dr.cfg` or saved game of its own yet, DeadRally reads the game folder's, so a game saved with the original goes on in DeadRally. It never writes into the game's folder.

### Keys

These are the original's keys:
- **Driving:** the arrows drive, Left Shift is the turbo, Ctrl shoots, Left Alt drops a mine and Space sounds the horn. Configure in the main menu changes them and sets up a gamepad (one stick, four buttons).
- **In a race:**
  - F1 shows the info screen, with `-hd` also the keys of an HD race, and P pauses.
  - T switches the [stereo](#stereo) (DeadRally's).
  - M hides [the map](#the-map) of an HD race and brings it back (DeadRally's).
  - V steps an HD race through [its views](#the-view-in-3d): from above, tilted, high, chase and bonnet (DeadRally's).
  - N steps an HD race through [day, night, rain and storm](#night-rain-and-storm) (DeadRally's).
  - TAB hides the status bar; F2 and F3 switch the music and the effects; F4 and F5 the scene's pictures and the shadows.
  - Esc asks whether to abandon the race; Y does.
- **Between the races** (DeadRally's): Enter, Space or Esc ends a wait at once, see [quick screens](#quick-screens).
- **In a [practice](#practice)** (DeadRally's): Backspace starts again, G hides the ghost and brings it back, and Esc leaves at once; the other keys are the race's. On its page N goes to the nearest gold still missing, T to today's drive, and M shows all medals.
- **With `-hd`** (DeadRally's): F9 or F11 switches between HD and the original's picture, F7 the slick look, F8 the status bar and F10 the look ahead, and K shows the list of them in a race, see [the keys to compare](#the-keys-to-compare). [A page in Configure](#the-pages-in-configure) sets them too.
- **Saving a picture** with `-hd` (DeadRally's): Insert, or the key left of 1, see [saving a picture](#saving-a-picture).
- **On the sign-up** with `-hd` (DeadRally's): P opens the [practice](#practice) of the circuit under the cursor.
- **In the shop:** F2 saves the game to the quicksave slot and F3 loads it.
- **In the shop** (DeadRally's): R on Repair repairs everything, or as much as your money is enough for, at the price of the single steps. The text there says what all of it costs. Enter repairs ten points, as in the original.
- **See Current Statistics** (DeadRally's): any key but Esc goes on to your personal best, where Left and Right change the circuit and Enter goes back.
- **In the Hall of Fame** (DeadRally's): Up and Down scroll the winners past the tenth. On the records, Left and Right change the circuit, and Up and Down step from the lap records to the race records of 4, 5 and 6 laps (the Arena's: 9).

### Where DeadRally differs on purpose

The 2009 Windows version keeps the key that ends a race for what follows it. The Enter that closes the race-over box therefore skips the easy race's results page before it can be read, and ends the end animation at once. Its DOS version did not do this, and DeadRally does not either: each results page waits for a key of its own.

The original saves its lap records only when the player leaves through the main menu's Quit, so closing the window loses them, and it counts the Arena's laps as Suburbia's records. DeadRally saves each record as the race that set it ends, and the Arena has lap records of its own, with a page in the Hall of Fame. The original also forgets the last lap of a player who finishes after the winner; DeadRally times it as any other.

Beyond the original, DeadRally keeps the best time of each whole race, by circuit, car and number of laps, and its Hall of Fame keeps every winner: a new winner is put in by races as in the original, but nobody drops out. Until a player sets them, the race records and the Arena's lap records are Remedy's, worked out from Remedy's lap records in the original. A new race record is called at the finish line, "It's a new race record", in the announcer's voice: DeadRally puts it together from the game's own "It's a new lap record" and "Race over" when it loads the race. When the last lap is a lap record too, both are called, the lap's first, and "race over" comes after them.

Each game also keeps its player's personal best, saved with the game: the best lap and the best whole race over each number of laps, on every circuit with every car, shown after the game's statistics. The statistics count the lap records and race records the player holds.

DeadRally runs on every system, so the menu's welcome line names one "Universal Version 1.0" instead of the Windows version, and the line under it credits DeadRally's port instead of the Windows one.

## Building from source

```
scripts/install-linux-deps.sh               # Linux; see CONTRIBUTING.md for macOS and Windows
export DEADRALLY_DATA=~/games/DeathRally    # your copy of the game
cargo run -p deadrally-headless -- check-data
cargo run --release -p deadrally -- -window
```

[CONTRIBUTING.md](https://github.com/victortrnka/DeadRally/blob/master/CONTRIBUTING.md) has the full setup, the data configuration and the rules.

Licence: GPL-3.0-or-later, see [LICENSE](https://github.com/victortrnka/DeadRally/blob/master/LICENSE).
