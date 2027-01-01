# A hunt for faults in the 3D view: design

- **Date:** 1 January 2027
- **Status:** built; what it found is in the pull requests and in section 5.
- **Scope:** `hunt3d`, a tool for developers in a crate of its own. The game is as it was, but for what it found.

## 1. What for

The monkey and the drives ([the monkey](2026-12-31-monkey-design.md), [the drives](2026-12-31-drives-design.md)) leave the 3D view out: `deadrally-headless` draws on no graphics chip, on purpose. The view was built in a night, and its own tests look at a few hundred frames. This has both play with it on and looks at every frame.

## 2. How it plays

1. **The app's own code.** `crates/deadrally` is a library besides its program now, so the tool runs the app's `Race3d` and not a copy: for each frame it calls it in the order of the app's loop, and has it lay its textures on a window of SDL's dummy driver. What is then on that screen is read back. The screen is magenta before, so that what nobody covers is seen.
2. **`drives`** goes through all circuits, rules, skies and cars with the keys of the core's drives, and presses V after 30 to 530 frames, one time in four again within a flight. Beside it, on another thread, the same race is driven with the picture from above alone.
3. **`monkey`** is that of `deadrally-headless`, which is a library too and takes somebody who shows the races ([`Eye`](../../crates/headless/src/monkey/eye.rs)). With one it presses V at any moment, in flights too, and films what comes after V and after the keys that stop a race or turn its look: every frame of a 60 Hz screen for up to some seconds. Every run is played again without the 3D view: each fourth one with its races without HD, each fourth without help with the pictures too, and the others with the picture from above as the app has it.
4. **`again`** has one short race after another in the same view and tells the process's memory and the chip's after each, as Linux has them.
5. The view is made on threads at their own pace, and a tool's race is faster than a player's: after up to 31 frames, by the seed, the race stands until it is there. So the same seed is mostly the same run.

## 3. What must hold

A fault ends the run:

1. No panic, and no error of the graphics chip: the view never fails.
2. The race is the race it is without the picture, and without the 3D view, tick by tick: cars, pick-ups, the race's random numbers and the campaign's, and in the monkey the campaign itself and every file the game writes: laps with their ghosts, cups, saved games.
3. A frame from above is to the pixel what it is without the 3D view. One thing is allowed for: the painter's light on a wall goes by blocks from where the wall's row begins, and after the status bar has been painted anew, for whatever reason, up to some dozen pixels are off by one or two of 255, and in the four columns beside the bar, one of the original's pixels, the edge of a roof may be off by more (three pixels by 36 in one frame, six by 19 in another). That is not the 3D view's: with the bar painted anew in the same frame, the race without the 3D view has the very same pixels. And where the race stands, at its end or in a pause, the glow round a power-up may be a step further on, by 4 of 255.
4. No number of the camera's or the world's is none, and no part of the screen has nothing on it.

What may have a reason is odd. It is told with its numbers, and the first ones with a picture:

5. The camera is in the ground, goes through a wall, or has a wall so near that it is cut open. The walls are made from the track's faces by the tool itself.
6. The eye leaps or the view whirls from one frame to the next, more than the car did.
7. The player's car is off the picture, or behind a wall that is not seen through.
8. A frame is dark or empty, but where the race fades to the help and back; unlike both its neighbours while those are alike; or all another than the last under the same sky.
9. A flight from or to the picture from above begins or ends with another picture than that.
10. Looked at closely, which is one frame in 300 or so: the moment is drawn again by a second view that has nothing of the frames before, and what the screen has must be that. Then again without one of the things the picture from above shows near the car, the words and five others in turns: an opponent, a mine, a power-up, a person; and without the player's own car. Where that changes no pixel, the thing was not to be seen.
11. A picture the player saves is what the screen has.

## 4. That it sees anything

Each rule was tried on a fault put in on purpose, in the same practice of 20 seconds, and the same run without one is clean:

| The fault | What was told |
|---|---|
| A tick more when the 3D view draws one frame in 300 ticks | another race than without the picture |
| The status bar not painted anew after the 3D view | 8,452 pixels of a frame from above are others |
| A frame left out now and then while the race moves | the picture from above is another: the view never knew that it had gone |
| A texture without pixels asked of the chip | the 3D view fails |
| The eye's place no number | a camera's number is none |
| The eye 10 cm over the ground; 1.2 m up for a frame here and there | the eye is in the ground; the eye leaps |
| No world drawn for 3 ticks in 200 | all of the picture changes |
| The sky of the first frame kept | 90 % of a frame is another afresh |
| Tire marks not taken over | 60 % of a square of 24 pixels is another afresh |
| No people, mines, power-ups, words and opponents; no player's car | a person, the player's car is not to be seen |
| A saved game written with a byte more, or into another slot, while the 3D view is on | another game without the 3D view |
| The view's picture laid beside the status bar's place, with the bar hidden | a part of the screen has nothing |
| A race's track never given back | the chip has 513 MB more after 8 races |

## 5. What it found

On 1 January 2027, on the build server's AMD chip and on lavapipe, with the car models of the developer's own:

| | Runs | Races | Frames in 3D | Of the game's time |
|---|---|---|---|---|
| `monkey` | 138 games | 764, 142 of them to their end | 373,000 | 14.6 hours |
| `drives` | 50 | 50 | 102,000 | 0.7 hours |
| `again` | 3 | 160 short ones | | |

The view and the rules were mended meanwhile, so not every run had all of both. By the rules as they are now, and with a V in a flight that goes on with it: 52 of the games, 4.7 hours of the game's time, and 10 whole races.

No race and no game was another with the 3D view than without, none failed, and no opponent, mine, power-up, person or word that the picture from above shows near the car was missing where nothing stood before it.

- **Flights past a house.** What stands between the eye and the car was not seen through on the way from and to the picture from above and the view from the car, and the eye leapt out of a building by up to 5.5 m. Mended ([#125](https://github.com/milllan/DeadRally/pull/125)).
- **The bonnet gone after a knock.** One that moves the car by two metres or more had the eye out of it for some frames. Mended ([#129](https://github.com/milllan/DeadRally/pull/129)).
- **A flash under a lamp.** By night and in the rain a street lamp's glow lay over the whole picture as the camera went by under it, and was gone from one frame to the next, a change of up to 133 of 255 all over. Mended ([#132](https://github.com/milllan/DeadRally/pull/132)).
- **The car now whole and now a bonnet.** With the camera of Chase some two metres from a car at a wall the eye counted as in the car in one frame and not in the next. Mended ([#129](https://github.com/milllan/DeadRally/pull/129)).
- **Flames in one's face.** In the view from the car one's own wreck filled the picture with flickering fire ([#130](https://github.com/milllan/DeadRally/issues/130)). Mended ([#135](https://github.com/milllan/DeadRally/pull/135)).
- **The eye to and fro at a wall.** On its way from one view to another the camera looked ahead at four moments, and a wall is between two of them every few frames: the eye went nearer to the car and back by 1 to 5 m, up to nine times in one flight. Mended ([#137](https://github.com/milllan/DeadRally/pull/137)).
- **Rain that leans for a frame.** Without smooth motion the rain of the picture from above leaned for one frame as N, F7, F8 or V changed that. Mended ([#146](https://github.com/milllan/DeadRally/pull/146)).
- **Leaves in one's face.** On circuit 9 a plant's leaves went through the eye in the view from the car ([#145](https://github.com/milllan/DeadRally/issues/145)). Mended ([#148](https://github.com/milllan/DeadRally/pull/148)).
- **A dark rock.** The golden top of a rock on circuit 4 is dark in 3D, which shows as a flight begins or ends there. It was a pit, and the 3D view had its ground over that and over the canyons of circuit 6 and the shafts of circuit 3. Mended ([#151](https://github.com/milllan/DeadRally/issues/151)).
- **Memory** does not grow from race to race. Of 50 races on all circuits the chip's driver has 880 MB after the first, 924 after ten, 938 after 25 and 945 after the last, since it keeps what it has had once; with 60 short races on one circuit it is 870 and 873 from the tenth to the last. The computer's goes up and down between 870 and 1,110 MB.

What is left and as it is meant to be: Chase comes nearer to the car at once where the car has run up against a wall, once and then slowly back, mostly by 1 to 2 m and five times by more, up to 5.5 m, and a few times in a flight, by 10.7 m at most, where V is pressed with the camera just over the edge of a wall; the eye passes through fences and lamp posts, which are seen through; a lamp over the road hides the car as a flight from or to the picture from above begins or ends, as it does in that; and one's own mine lights up the whole picture of the view from the car for a moment.

## 6. What it does not see

- Whether a picture is a good one. Some hundred pictures of odd moments and of moments picked at random were looked at by eye.
- The real window, its speed, and how long a frame takes: `--bench3d` has that.
- Windows, macOS, and any chip but the two it ran on.
- What the picture from above hides and the 3D view shows is looked at only as far as a race's rules go: a car that is out.

```
hunt3d drives --from 0 --count 95            # so many drives; --any on Mesa's lavapipe too
hunt3d monkey --seed 1000 --minutes 60       # one job to a process: SDL wants one thread
hunt3d again --count 50 --ticks 700
```
