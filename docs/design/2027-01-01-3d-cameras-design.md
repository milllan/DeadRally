# The cameras of the 3D view

- **Date:** 1 January 2027
- **Status:** the three cameras of issue #112, in every race under every sky.
- **The view they are in:** [2026-12-31-3d-view-design.md](2026-12-31-3d-view-design.md).

## 1. What the player gets

V goes from above to Tilted, Chase, Bonnet and back to above. Each change is a flight of 0.6 seconds, and up to half a second more where the camera has to turn round to the picture from above, which always has the track's north up. A V in the middle of a flight goes on from where the camera is. `camera` in `config.toml` keeps the view: `above`, `tilted`, `chase`, `bonnet`. Like the other letters of a race V does nothing in a pause; a flight that is under way ends there.

## 2. What a camera does

1. **It looks where the road goes, not where the car does.** The core gives the middle of the road round the track (`Track3d::road`), the one the map is made of. A camera turns to the place on it that the car reaches in 0.7 to 1.4 seconds, with a critically damped spring and a limit on how fast it turns. So a bend is in the picture before the car is in it, and a spin turns the car and not the view. A car that goes the wrong way round is believed after a moment. In the car the camera looks over the nose while that stands, and to the road as it gets faster.
   Tilted and Chase go by the road in all of this but one thing: a car slower than 6 m/s for a second is stuck, and whoever drives it has to see where the nose points. So they come round over the next 1.2 seconds until it is no more than 45 degrees off the view, and not at all if it is less already. The road has them back as the car gets from 6 to 12 m/s. Nothing in that is a switch, so nothing swings at the limit. The view of a wreck, and of a car that has finished, stays as it is.
2. **Its arm is worked out once for each track.** For places all round the road it is known beforehand how steep the arm has to be for no building to hide the car, and where it must go low, under what crosses the road (`rail.rs`). That takes up to a tenth of a second for a track, on a thread, while the picture from above still shows. The camera glides along those.
3. **A building never has the eye in it.** `solid.rs` knows the buildings as closed bodies. Chase looks 0.44 seconds ahead, and comes nearer before a wall at no more than 1.6 of its arms a second. Only where a wall is suddenly there does it jump nearer. A flight looks 0.28 seconds ahead in the same way and comes back gently, waiting before a building while its time lasts. Where one still stands between the eye and its place at the end, as beside a tower, the eye goes through it, sooner than to leap past it, and out of it also if V comes again meanwhile; until it is there the car stays seen through what hides it.
4. **See-through:** what is near the lines from the eye to the car and to the road before it. The edge of that is a slope and no hole. The same goes for the four nearest other cars and mines before the camera and within 30 m of the car, which is about what the picture from above shows of them; one that gives its place to another goes out by and by. On a flight the car is seen so as well, also from and to the two views that see through nothing, but for the first and the last tenth of it there.
5. **Bonnet** shows the front of the car's own model (`bonnet.rs`), cut from it as it is loaded, so that the nose tells where the car points, burnt if that is a wreck: in a spin it turns out of the picture, which stays on the road. It is lowered where it would take more than the foot of the picture.
6. **The shake** moves the picture as far as it does from above, in the car half as far. The picture from above has the shake in its place already, so a flight from or to it hands over from one to the other.

The camera has the race's time from its ticks and the player's from the frames, so a pause stops it but for a flight, and it is the same at any frame rate. It knows the race and changes nothing in it.

## 3. How the numbers were found

`camera/tuning.rs` was tuned by driving each camera behind 228 recorded drives on all 19 circuits and counting: how long before the car gets there a place on the road is in sight, how often and how long the car is hidden or off the picture, how fast the view turns, and jumps. Of the final cameras:

| | Tilted | Chase | Bonnet |
|---|---|---|---|
| The road is in sight this long before, on straights, median | 2.08 s | 2.48 s | 1.97 s |
| The same into bends, median | 1.69 s | 1.37 s | 1.28 s |
| Jumps in 100 s | 0 | 0.5 | 0 |
| Frames with the eye in a building | 0 | 0 | 0 |

None of those drives is ever that slow for two seconds, so the rule for a stuck car changes none of these numbers. It was tried on cars made to stop at 11 angles to the road, to both sides, at 8 places on each circuit: Tilted and Chase end with the nose at most 45 degrees off (48 where the car has to be believed to have turned round first), where it was up to 180, and turn back by no more than half a degree while it stands.

What is left: Chase has the car partly off the picture in 1.2 % of the time, where a wall is close behind it.

## 4. What they cost

`--bench3d` with each `camera` on the laptop of the 3D view's first design (Intel Iris Xe), without vsync, in the whole world with all it has. The laptop was hot and held down to 1.0 to 1.2 GHz, with other work beside it. Work on a frame of 1536x960, in ms, median and 95 %, and how many frames came later than 17.5 ms:

| | Suburbia, storm | Downtown, day | Quick Races of four cars, at 1536x960 | the same at 1280x800 |
|---|---|---|---|---|
| Tilted | 12.6, 16.6, 4.7 % | 11.1, 14.3, 1.7 % | 11.6 to 11.9, 15.4 to 16.9 | 9.2 to 10.1, 12.7 to 13.1 |
| Chase | 14.0, 18.2, 12.9 % | 11.4, 14.8, 2.2 % | 12.2 to 12.5, 15.7 to 16.8 | 9.7 to 10.8, 11.8 to 13.5 |
| Bonnet | 12.7, 17.5, 8.0 % | 11.3, 13.5, 1.8 % | 11.6 to 12.2, 13.9 to 15.4 | 9.8 to 10.2, 12.1 to 13.0 |
| From above, in the same runs | 6.1 to 6.3, 8.7 to 9.5, 1.6 to 1.8 % | 4.1 to 4.2, 5.9 to 6.2, 1.3 to 1.8 % | 3.8 to 3.9, 5.7 to 5.9 | |

So the 12 ms of the 3D view's gate do not hold at the large size in any of them there, and at 1280x800 only just or not quite. That is why there is a smaller one still. Half of it is the wait for the chip. In turns of 100 frames within one run, seeing through what is in the way takes 0.2 to 0.6 ms of that, and where Tilted stands, further back and higher than the first tilted camera, 0.4 to 0.7.
