# Whole races driven and shown: design

31 December 2026. `deadrally-headless drives`, for developers. Nothing in the game changes.

## 1. What for

Until now nothing drove a whole race with the HD picture on: the trials (`races`) have it off, and the tests with pictures play a few recorded keys on one or two circuits. A fault that needs a certain bridge, a wreck at the edge of the track or a key pressed in the help was found by a player or not at all. And the 3D view that is planned needs every circuit driven with it.

## 2. Decisions

1. **The app's own path.** A drive goes through the menus to the Quick Race's page or the practice's, chooses circuit, car, rules and sky there with their keys, and then does what the app's loop does: `Pacer` says how many ticks to run, `Game::draw_between` paints the moment, `Game::frame` gives it out. A frame comes each 16,666,667 ns, so one in six has two ticks; every 61st takes twice as long, every 397th five times, and every 1,499th 30 times, after which ticks are dropped.
2. **It is in the core** (`crates/core/src/drives.rs`), beside the trials, since more than one program will drive with it. It reads no clock: who wants times takes them itself.
3. **The frames go to a `Viewer`,** a trait with one method that must be there: `show(&mut Game, &Moment)` shows the race however it likes and gives back the picture in RGBA. The drive checks what holds for every way to show a race; what holds for one, the viewer checks and returns as an error. `Moment` has where on the track the player's car is at that fraction of a tick, so a view with a camera of its own can work out where it must be.
4. **The computer is at the wheel** (`Game::drive_player`), also in a practice now, where there were no opponents whose driving it could borrow.
5. **What is pressed on the way** (`drives/script.rs`) is the same in every drive: each look key, some of them in the pause, in the help and while F11 shows the original's picture; the map, all skies, the status bar, F4 and F5; P; the box that asks whether to leave; the help; and in a practice three restarts, one just after another and one under the original's picture.
6. **The race it has to be** is driven first, without the HD picture and without frames, with the keys a race itself sees. Of each tick's trace, which has every car, the pick-ups' wait and `rand()`, a number is kept, and the first tick with another number ends the drive.

## 3. What is checked

- The race is the same tick by tick, and as long.
- Every frame has the size it should have, 1536x800 in HD and 384x200 under F11.
- No frame is all of one colour while the race moves, or while it stands unless the palette has faded out.
- The player's car is in the view, at least half of it, and its own colours show around that place. A bridge or a roof may hide it: the longest found is 71 frames, and 150 are a fault.

A drive that finds something names its tick and frame and the options that drive it again, and with `--out DIR` leaves the frame there.

## 4. The command

Without options it drives all 18 circuits by each of the four rules and as a practice, and the Arena as a practice, in the plain and in the slick look, the car and the sky another each time: 182 drives of 1 to 2 minutes of the game. `--circuit`, `--car`, `--rules`, `--sky` and `--look` choose among them, `--seeds N` drives others, `--no-keys` leaves the keys out, `--rows` tells of each drive.

It prints how long the frames of each circuit take, the ticks in them included, on one thread (the app has several turn a frame into colours): half of them, 95 %, 99 %, and the longest with its parts. `--times N` drives each N times and takes the least time of each frame: the frames are the same ones, so what else the computer did meanwhile falls away.

## 5. What it found

TODO

## 6. Not in it

- The Arena's race against the Adversary, and the campaign: both need a campaign that far. The Arena's track is driven as a practice.
- Sound: it is made and thrown away.
- The notes, the list of keys and the photos, which the app lays over a frame.
