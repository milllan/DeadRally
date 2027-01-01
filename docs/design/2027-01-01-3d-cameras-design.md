# The cameras of the 3D view

- **Date:** 1 January 2027
- **Status:** the three cameras of issue #112, in every race under every sky.
- **The view they are in:** [2026-12-31-3d-view-design.md](2026-12-31-3d-view-design.md).

## 1. What the player gets

V goes from above to Tilted, Chase, Bonnet and back to above. Each change is a flight of 0.6 seconds, and up to half a second more where the camera has to turn round to the picture from above, which always has the track's north up. A V in the middle of a flight goes on from where the camera is. `camera` in `config.toml` keeps the view: `above`, `tilted`, `chase`, `bonnet`. Like the other letters of a race V does nothing in a pause; a flight that is under way ends there.

## 2. What a camera does

1. **It looks where the road goes, not where the car does.** The core gives the middle of the road round the track (`Track3d::road`), the one the map is made of. A camera turns to the place on it that the car reaches in 0.7 to 1.4 seconds, with a critically damped spring and a limit on how fast it turns. So a bend is in the picture before the car is in it, and a spin turns the car and not the view. A car that goes the wrong way round is believed after a moment. In the car the camera looks over the nose while that stands, and to the road as it gets faster.
2. **Its arm is worked out once for each track.** For places all round the road it is known beforehand how steep the arm has to be for no building to hide the car, and where it must go low, under what crosses the road (`rail.rs`). That takes up to a tenth of a second for a track, on a thread, while the picture from above still shows. The camera glides along those.
3. **A building never has the eye in it.** `solid.rs` knows the buildings as closed bodies. Chase looks 0.44 seconds ahead, and comes nearer before a wall at no more than 1.6 of its arms a second. Only where a wall is suddenly there does it jump nearer.
4. **See-through:** what is near the lines from the eye to the car and to the road before it. The edge of that is a slope and no hole. The same goes for the four nearest other cars and mines within 30 m of the car, which is about what the picture from above shows of them.
5. **Bonnet** shows the front of the car's own model (`bonnet.rs`), cut from it as it is loaded, so that the nose tells where the car points: in a spin it turns out of the picture, which stays on the road. It is lowered where it would take more than the foot of the picture.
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

What is left: Chase has the car partly off the picture in 1.2 % of the time, where a wall is close behind it.
