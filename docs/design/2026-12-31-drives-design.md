# Whole races driven and shown: design

31 December 2026. `deadrally-headless drives`, for developers. Nothing in the game changes.

## 1. What for

Until now nothing drove a whole race with the HD picture on: the trials (`races`) have it off, and the tests with pictures play a few recorded keys on one or two circuits. A fault that needs a certain bridge, a wreck at the edge of the track or a key pressed in the help was found by a player or not at all. And the 3D view that is planned needs every circuit driven with it.

## 2. Decisions

1. **The app's own path.** A drive goes through the menus to the Quick Race's page or the practice's, chooses circuit, car, rules and sky there with their keys, and then does what the app's loop does: `Pacer` says how many ticks to run, `Game::draw_between` paints the moment, `Game::frame` gives it out. A frame comes each 16,666,667 ns, so one in six has two ticks; every 61st takes twice as long, every 397th five times, and every 1,499th 30 times, after which ticks are dropped.
2. **It is in the core** (`crates/core/src/drives.rs`), beside the trials, since more than one program will drive with it. It reads no clock: who wants times takes them itself.
3. **The frames go to a `Viewer`,** a trait with one method that must be there: `show(&mut Game, &Moment)` shows the race however it likes and gives back the picture in RGBA. The drive checks what holds for every way to show a race; what holds for one, the viewer checks and returns as an error. `Moment` has where on the track the player's car is at that fraction of a tick, so a view with a camera of its own can work out where it must be.
4. **The computer is at the wheel** (`Game::drive_player`), in a race and in a practice.
5. **What is pressed on the way** (`drives/script.rs`) is the same in every drive: each look key, some of them in the pause, in the help and while F11 shows the original's picture; the map, all skies, the status bar, F4 and F5; P; the box that asks whether to leave; the help with its three pages, the one of an HD game's keys among them; and in a practice three restarts, one just after another and one under the original's picture.
6. **The race it has to be** is driven first, without the HD picture and without frames, with the keys a race itself sees; its help has a page less, so the key that turns that page is left out, and both are back in the race at the same tick. Of each tick's trace, which has every car, the pick-ups' wait and the random numbers, the campaign's and the race's own, a number is kept, and the first tick with another number ends the drive.

## 3. What is checked

- The race is the same tick by tick, and as long.
- Every frame has the size it should have, 1536x800 in HD and 384x200 under F11.
- No frame is all of one colour while the race moves, or while it stands unless the palette has faded out.
- The player's car is in the view, at least half of it, and its own colours show around that place. A bridge or a roof may hide it: the longest found is 88 frames, and 150 are a fault.

- A race is over within 20,000 ticks; the longest took 13,255.

The car is looked for while the race moves in the HD picture. A frame under F11, or of a race that stands, has only its size and something on it checked, and the command says how many frames those were, and how many races were driven to their end.

A drive that finds something names its tick and frame and the options that drive it again, and with `--out DIR` leaves the frame there.

## 4. The command

Without options it drives all 18 circuits by each of the four rules and as a practice, and the Arena as a practice, in the plain and in the slick look, the car and the sky another each time: 182 drives of 1 to 2 minutes of the game. `--circuit`, `--car`, `--rules`, `--sky` and `--look` choose among them, `--seeds N` drives others, `--no-keys` leaves the keys out, `--rows` tells of each drive.

It prints how long the frames of each circuit take, the ticks in them included, on one thread (the app lends the core others, `Game::set_helpers`, and has them turn a frame into colours): half of them, 95 %, 99 %, and the longest with its parts. `--times N` drives each N times and takes the least time of each frame: the frames are the same ones, so what else the computer did meanwhile falls away.

## 5. What it found

On 1 January 2027, all 182 drives with each of two seeds: all 288 races to their end and 76 practices, 2,258,995 frames. Every race is the race it is without the picture, with its own random numbers, and no frame is blank or of another size. In 1,803,042 of them the player's car was looked for, and was always in the view; 54,236 were of the original's picture and 401,717 of a race that stood.

**Times** of the frames while the race moves, on the build server while it did other things too, the least of four runs of each frame, on one thread, in ms; a race in the first car on each of the 18 circuits:

| | median | 95 % | 99 % | longest |
|---|---|---|---|---|
| slick, in a storm | 4.9 | 8.3 | 10.5 | 27.4 |
| its slowest circuits | 6.9 (15), 6.5 (12) | 14.3 (17), 10.1 (15) | 21.7 (17), 12.6 (15) | 27.4 (17) |
| plain, by day | 1.3 | 2.7 | 4.1 | 38.3 |
| its slowest circuits | 1.7 (15), 1.6 (14) | 3.9 (15), 3.5 (10) | 5.5 (10), 5.3 (14) | 38.3 (12) |

- **The mushroom.** Circuit 17 is not slow: in that race the player drove over the mushroom, and for the 8 seconds its view wavers painting a frame takes some ten times as long. Any circuit has that, by day too ([issue #118](https://github.com/milllan/DeadRally/issues/118)). Since 1 January 2027 it takes [much less](2027-01-01-faster-waves-design.md).
- **The first N.** The longest frame by day is the same one on every circuit: the tick in which N turns the day into the first other sky takes 20 to 35 ms, once.
- Apart from these no place on any circuit stands out. A pause, the help and the way into a race have single frames of 15 to 55 ms as they come up.

## 6. Not in it

- The Arena's race against the Adversary, and the campaign: both need a campaign that far. The Arena's track is driven as a practice.
- Sound: it is made and thrown away.
- The notes, the list of keys and the photos, which the app lays over a frame.
