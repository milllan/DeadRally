# Contributing to DeadRally

Thank you for helping. Read [docs/PROJECT_BRIEF.md](docs/PROJECT_BRIEF.md) first; this file covers the practical side.

## Rules

1. **Faithfulness first.** Gameplay must match the original before anything is improved; improvements are options that default to the original behaviour.
2. **No game data in the repository**, ever: no BPA or HAF files, no executables or DLLs, no saves, sound, music, or screenshots of original art. CI rejects tracked files that match `.gitignore`.
3. **Know where code comes from.** Our code is GPL-3.0-or-later. Facts and formats from [DreeRally](https://github.com/victortrnka/DreeRally/tree/0.4.x) and [dRally](https://github.com/urxp/dRally) are welcome with credit; copied dRally code keeps its MIT notice; do not paste decompiled DreeRally code.
4. **Evidence:** every gameplay change comes with a parity log, a side-by-side screenshot, or a reference to the original's code.

## You need the original game

DeadRally ships no game data. Install *Death Rally (Classic)* from Steam (free, appid 358270), or use Remedy's 2009 freeware release. On Linux or macOS you can fetch the Windows files with steamcmd:

```
steamcmd +@sSteamCmdForcePlatformType windows +force_install_dir ~/games/DeathRally +login <steam-user> +app_update 358270 validate +quit
```

Tell DeadRally where the data is. The first of these that is set wins:

1. `--data <dir>` on the command line;
2. the `DEADRALLY_DATA` environment variable;
3. `data_path = "<dir>"` in `config.toml` in your config directory (on Linux `~/.config/deadrally/config.toml`; `check-data` prints the path on every system).

DeadRally keeps the original's settings, records and Hall of Fame in its own `dr.cfg` next to `config.toml`. When it has none, it reads the game folder's `dr.cfg` once, if there is one; it never writes into the game folder.

`<dir>` may be the folder holding `ENGINE.BPA` or Steam's `Death Rally` folder above it. Check your setup:

```
cargo run -p deadrally-headless -- check-data
```

Exit status 0 means a known release, 2 an unknown release (usable, but parity checks may differ), 1 unusable.

## Setting up

- **Rust:** install [rustup](https://rustup.rs). The toolchain version is pinned in `rust-toolchain.toml` and installs itself.
- **Linux (Debian, Ubuntu, Mint):** `scripts/install-linux-deps.sh`; add `--local` for Xvfb, the screenshot tools and Wine (for reference runs of the original).
- **macOS:** Xcode command line tools (`xcode-select --install`) and CMake (`brew install cmake`).
- **Windows:** Visual Studio Build Tools with the "Desktop development with C++" workload, and CMake.

## Build, run, test

```
cargo build --workspace
cargo run --release -p deadrally -- -window     # the game: intro, logos, title, with sound
cargo test --workspace
DEADRALLY_DATA=~/games/DeathRally cargo test-data
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
```

In the game: `-window` starts windowed, `-smooth` and `-nogl` work as the original's, `-wide` widens the races and `-hd` draws them at 4 times the size and wide too unless `-nowide` is given, with the movement between ticks unless `-nosmoothmotion` is given, looking further ahead of the car unless `-lookahead=0` is given, in the slick look unless `-noslick` is, with the original's status bar made sharp or another `-panel=`, and the menus and films sharp (see the README), `-testscene` shows the M0 test scene instead (no game data needed), `--data <dir>` names the data directory; Alt+Enter toggles fullscreen, F12 toggles smoothing, and with `-hd` F9 and F11 switch to the original's picture and back, F7 switches the slick look, F8 steps the panel and F10 the look ahead, and F6 hides the list of these keys (`crates/deadrally/src/switches.rs`). Insert saves a picture (`crates/deadrally/src/snapshots.rs`). T turns the stereo in a race and N its sky (`crates/core/src/race/hd/weather`), which the core does itself, since either may be one of the player's controls. V steps an HD race through its views, three of them in 3D: the core gives what the race shows as data (`crates/core/src/world.rs`), `crates/view3d` draws it off the screen with wgpu, and `crates/deadrally/src/race3d.rs` shows it. The page "HD Picture" in Configure (`crates/core/src/menu/picture.rs`) sets the same but the original's picture, the page "Game" (`crates/core/src/menu/game_page.rs`) what is no part of the picture, and `crates/deadrally/src/keeper.rs` keeps it all in `config.toml`. A row DeadRally adds to these menus gets its sentence in `crates/core/src/menu/foot.rs` or beside its page. The core and `deadrally-headless` start with all of them off, so that runs and manifests do not depend on the game's defaults; the quick start (`Game::quick_start`), the quick screens (`Game::set_quick_screens`) the races without a campaign (`Game::set_free_races`) and the day the practice offers a drive for (`Game::set_today`) are asked for by the game alone too.

## Looking at the pictures

```
cargo run --release -p deadrally-headless -- dump-assets    # every image as PNG under dumps/
```

`dumps/` is ignored by Git. Never commit what is in it.

## Listening to the sound

```
cargo build --release -p deadrally-headless
target/release/deadrally-headless render-audio --startup --seconds 100 --out captures/startup.wav
target/release/deadrally-headless render-audio --music MEN-MUS --seconds 60 --out captures/menu.wav
target/release/deadrally-headless render-audio --effect SANIM-E --number 29 --out captures/effect.wav
```

The files are 48 kHz WAVs of the original's music and effects: keep them under `captures/`, which Git ignores.

## Checking against the original

The original `dr.exe` is the reference. On Linux, `scripts/reference-run.sh` runs it under Wine on a virtual display (no window appears, nothing reaches the speakers), presses keys and takes screenshots as a scenario file says:

```
scripts/reference-run.sh scripts/reference/startup.scenario captures/startup
cargo build --release -p deadrally-headless
target/release/deadrally-headless find captures/startup/*.png
```

`find` reports, for each screenshot, the ticks of DeadRally's startup sequence that show exactly the same picture. `docs/verification/m1a.md` lists the scenarios and what they must show. Screenshots stay under `captures/`, which Git ignores: they show the original's art.

With `--sound`, the runner also records what the original plays, from a PulseAudio null sink, and stops if the game's sound is not on that sink. `compare-audio` then says whether our render sounds the same:

```
scripts/reference-run.sh --sound scripts/reference/startup-sound.scenario captures/startup-sound
target/release/deadrally-headless render-audio --startup --seconds 122 --out captures/startup-sound/ours.wav
target/release/deadrally-headless compare-audio captures/startup-sound/sound.wav captures/startup-sound/ours.wav --min-overlap 115
```

`docs/verification/m1b.md` has the scenarios and the numbers they gave.

`find` and `render-audio` press keys with `--key-at TICK:KEY` (space when no key is named), so they follow a scenario through the menus; `docs/verification/m2a.md` says how to read the ticks off a run's `run.log`.

CI does not run `cargo test-data`, because GitHub has no game data. Run it yourself when you touch data code.

## Builds from CI

GitHub artifacts lose the executable bit, so on Linux and macOS make the binary runnable first. CI builds are not signed, so macOS also blocks them until you remove the quarantine flag:

```
chmod +x deadrally
xattr -d com.apple.quarantine deadrally     # macOS only
```

## Determinism (`crates/core`)

- No clocks, threads, environment reads, `HashMap`/`HashSet` or libm transcendental functions: `crates/core/clippy.toml` bans them. Frontends pace ticks with `deadrally_core::host::Pacer`.
- Overflow checks are on in every profile. Write intentional wrap-around as `wrapping_*`.
- `unsafe` is forbidden in the whole workspace.
- `deadrally-core` must not depend on platform crates; CI's `core-purity` job checks it.
- `Frame::rows` turns a frame into colours a few rows at a time, for a frontend to have several threads do it side by side (`crates/deadrally/src/painters.rs`); the core starts none.
- Work in pieces that do not need each other goes through `Helping::each` (`crates/core/src/share.rs`): a frontend may lend threads for it with `Game::set_helpers`, and the result must be the same with them and without, in whatever order the pieces are done. `docs/design/2026-12-31-faster-by-day-design.md` says what is done so.
- Everything a frontend shares (pacing, audio gate, letterbox, stats) belongs in `deadrally_core::host`, not in a frontend.

## Tests

- Tests encode **why**: the name or a comment says what goes wrong for a player if the behaviour changes.
- `#[ignore]` is only for tests that need game data: `#[ignore = "needs game data (DEADRALLY_DATA)"]`. They read the data through `DEADRALLY_DATA` and fail when it is unset.
- The 3D view's tests that draw (`crates/view3d/tests`) also need a graphics chip, or Mesa's lavapipe, a program that pretends to be one: they are ignored in CI, run with `cargo test-data`, and fail where there is neither. `VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json cargo test -p deadrally-view3d --release -- --ignored` runs them on lavapipe (`mesa-vulkan-drivers` on Debian and Ubuntu). With `DEADRALLY_LOOK=DIR` they leave pictures there, with `DEADRALLY_MODELS=DIR` they use the car models in it, `DEADRALLY_PAGE=N` takes another page of the practice, and `DEADRALLY_VIEW=chase` stays in one view (`tilted`, `chase`, `bonnet`, `above`), where they go through all. `skies.rs` drives all 19 pages, each under another sky than the last, or with `DEADRALLY_SKY=N` (0 to 3) under that. The game itself never uses lavapipe.
- Fixtures are generated by the tests in temporary directories. Never commit files derived from game data; hashes of decoded data are facts and may be committed.
- "Done" means verified. Say which checks ran, and say so when one could not run (CI never runs `cargo test-data`).

## Every command

| Command | What it does |
|---|---|
| `cargo fmt --all` | format |
| `cargo clippy --workspace --all-targets -- -D warnings` | lint; CI denies warnings |
| `cargo test --workspace` | tests that need no game data |
| `DEADRALLY_DATA=~/games/DeathRally cargo test-data` | tests that need the original data; they fail when it is unset |
| `cargo run -p deadrally-headless -- check-data` | where the data was found and whether it is a known release |
| `cargo run --release -p deadrally-headless -- run --ticks 7000` | determinism hashes; CI compares them across OSes |
| `cargo run --release -p deadrally -- -window` | the game: the original's startup sequence with its sound, then the main menu (`-testscene`: the M0 test scene); `-smooth` and `-nogl` as the original's (spec M7) |
| `cargo run --release -p deadrally-headless -- dump-assets` | every catalogued image as PNG under `dumps/` (ignored) |
| `scripts/reference-run.sh scripts/reference/startup.scenario captures/startup` | screenshots of the original under Wine on a virtual display |
| `target/release/deadrally-headless find captures/startup/*.png` | the ticks of our startup sequence that match each screenshot exactly; `--key-at TICK:KEY` presses keys, `--ticks N` runs on into the menus; `--smooth` smooths our picture as the original's `-smooth` (`reference-run.sh --smooth`); `render --deadrally` plays as DeadRally rather than as the Windows version, for DeadRally's own screens, and takes `--save 8:FILE`, its automatic save, too; `--smart-opponents` gives the races DeadRally's own opponents, and `--quick-race` the menus of an HD game the Quick Race and the practice without a campaign, on a day that is always the same, and both play as DeadRally too; `render --wide 1920x1080` shows the picture as DeadRally's `-wide` shows it on a screen of that size; `--hd` as its `-hd` does, `--hd-pictures DIR` with the car pictures in DIR, `--look-ahead N` as its `-lookahead=N`, `--slick` as its `-slick`, `--shake` with the jolts of the view (`shake` in its `config.toml`), `--map` with the map of the circuit and `--panel NAME` as its `-panel=NAME` (`new` without it; see the README); `trace`, `bench` and `motion` take these too (`motion` not `--slick`, `--shake`, `--map`, `--panel`, `--smart-opponents` or `--quick-race`); `render --hd --original` shows the original's picture at that tick, as F11 does |
| `target/release/deadrally-headless bench --ticks 5000 --save 0:FILE --key-at ...` | how long the ticks of the race in that run take (p50, p95, p99), its load and, on Linux, the peak memory; `--wide WIDTHxHEIGHT`, `--hd` and `--hd-pictures DIR` as for `render`; `--hz N` with `--hd` draws the movement between ticks for a screen of N Hz; `--menus` measures the ticks of the menus and the films instead, played at their real speed |
| `target/release/deadrally-headless races --even --opponents smart --player smart` | races nobody plays, on every circuit with several fields (`--seeds N`, `--circuit N`, `--rank N`, `--race N`, `--difficulty N`), and how the opponents drive: lap times, walls, wrecks, shots; `--opponents original` for the original's, `--player good` or `simple` for a driver in the player's car, `--rows` for a line of CSV for each car; without `--even` the original's opponents are slowed down and sped up as in the game; `--season N` plays campaigns of at most N races instead, `--quick` Quick Races with each of the six cars (`--rules laps`, `knockout`, `mines` or `last` by those rules, with how they end), `--sky rain` those on a wet road, with `--rows` for a line of each car, and `--cup` cups of four of them (`--rows` gives the places) or `--seasons` Four Seasons Cups, for when their rivals (`crates/core/src/rivals.rs`) or the opponents' driving change. `RACES_JOBS` says how many run at once |
| `target/release/deadrally-headless drives` | whole races with the computer at the wheel and the HD picture on, shown as the app shows them: every circuit by every rule and as a practice, in both looks, with every key that changes the look pressed on the way ([design](docs/design/2026-12-31-drives-design.md)). It fails when a race is not the one it is without the picture, a frame is blank or of another size, or the player's car is out of sight, and tells how long the frames take by circuit. `--circuit N` (19 is the Arena), `--car N`, `--rules NAME` or `practice`, `--sky NAME` and `--look plain` or `slick` choose among them, `--seeds N` drives others, `--out DIR` keeps a frame with a fault and `--shot TICK` one of each drive, `--times N` takes each frame's least time of N drives. All of them take 12 threads about half an hour; `RACES_JOBS` says how many run at once |
| `target/release/deadrally-headless monkey --minutes 60 --jobs 12` | a machine that presses keys: real HD games with all of DeadRally's settings on, from campaigns at every stage and damaged files, faster than real time, and what panics or breaks a rule, with its seed and a short list of keys that does it again (`docs/design/2026-12-31-monkey-design.md`). `--seeds N` for so many runs, `--seed N` where to begin, `--ticks N` for each run's length, `--hd-pictures DIR`, `--out DIR` for the lists (`captures/monkey`), and `--seed N --keys FILE` plays one again |
| `cargo run --release -p deadrally-hunt3d -- drives --count 95` | the same with the 3D view on, on a graphics chip, each frame looked at as the screen has it; `monkey` and `again` beside it press keys and measure memory ([design](docs/design/2027-01-01-3d-hunt-design.md)). `--any` takes Mesa's lavapipe too, `--models DIR` the car models in it, `--out DIR` is for the pictures of what is odd (`captures/hunt3d`), `--closely N` has one frame in N drawn twice, and `--from N`, `--circuit N`, `--rules NAME`, `--sky NAME`, `--view NAME`, `--ticks N` and `--no-keys` choose the drives. They show the original's art: nobody else's to see |
| `target/release/deadrally-headless medals > crates/core/src/medals/laps.rs` | makes the table the practice's medals come from anew: laps alone on every circuit with every car at each of its upgrades, for when a circuit, a car or the driver changes (`crates/headless/tests/medals.rs` says when it no longer fits). It takes 12 threads about an hour; the errors' output has a line of CSV for each car, and `--circuit N` drives one circuit for that alone |
| `target/release/deadrally-headless motion --tick FROM --ticks N --save 0:FILE --key-at ...` | how far an HD race's track moves from each frame of a 60 Hz screen (`--hz N` for another) to the next, without and with the movement between ticks: mean, spread, least and most |
| `target/release/deadrally-headless render-audio --startup --seconds 100 --out captures/startup.wav` | the startup's sound as the game plays it, the intro and then the menu music, `--stereo` with a race's sounds from where they are; also `--music NAME`, `--effect BANK --number K` |
| `scripts/reference-run.sh --sound scripts/reference/startup-sound.scenario captures/startup-sound` | the original's sound, recorded from a null sink (nothing reaches the speakers); `--cfg FILE` starts it with another `dr.cfg` |
| `target/release/deadrally-headless compare-audio captures/startup-sound/sound.wav captures/startup-sound/ours.wav --min-overlap 115` | does our render sound like the recording; PASS or FAIL against spec M1b §5 |
| `DEADRALLY_BLESS=1 cargo test-data` | rewrite the manifests `crates/gamedata/tests/decoded-images.sha256`, `crates/headless/tests/rendered-audio.sha256`, `menu-run.sha256`, `configure-run.sha256`, `hall-of-fame-run.sha256`, `new-game-run.sha256`, `saved-games-run.sha256`, `shop-purchases-run.sha256`, `market-run.sha256`, `sabotage-run.sha256`, `offer-run.sha256`, `quick-save-run.sha256`, `preview-run.sha256`, `race-start-run.sha256`, `pause-run.sha256`, `abort-run.sha256`, `reversed-run.sha256`, `drive-run.sha256`, `collide-run.sha256`, `pickup-run.sha256`, `pedestrian-run.sha256`, `guns-run.sha256`, `mines-run.sha256`, `rocket-run.sha256`, `wreck-run.sha256`, `spikes-run.sha256`, `help-run.sha256`, `opponents-run.sha256`, `abort-early-run.sha256`, `race-effects-sound.sha256`, `results-run.sha256`, `effect-run.sha256`, `race-keys-run.sha256`, `lap-run.sha256`, `tab-abort-run.sha256`, `statistics-run.sha256`, `cheats-run.sha256`, `no-sign-up-run.sha256`, `damage-calls-sound.sha256`, `pause-early-run.sha256`, `help-early-run.sha256`, `shop-welcome-run.sha256`, `adversary-run.sha256`, `arena-run.sha256`, `arena-won-run.sha256`, `leader-turn-run.sha256` `leader-turn-market-run.sha256`, `tunnel-guns-run.sha256`, `records-all-run.sha256`, `slow-records-run.sha256`, `arena-records-run.sha256`, `fame-grows-run.sha256`, `race-records-run.sha256` and `personal-best-run.sha256`, only after checking the pictures and the sound against the original again |
| `scripts/reference-run.sh --seed 1 scripts/reference/new-game.scenario captures/new-game` | the original with `rand()` seeded (its drivers and races repeat); pass the same `--seed` to `find`, `render` and `render-audio`; `--save SLOT:FILE` gives either a saved game (`find`, `render` and `render-audio --startup`); `--sabotage-clock MS` fixes the clock the sabotage reads in both; `--key-at T:KEY+N` holds a key N ticks (scenarios: `keydown`, `keyup`); `--no-ai` keeps the opponents still in a race (spec M4) |
| `scripts/reference-run.sh --no-ai --watch SCENARIO captures/x` then `target/release/deadrally-headless trace --tick T --key-at ... > ours.txt` and `scripts/compare-watch.py captures/x/watch.log ours.txt` | the race's state in the original's memory each frame against ours (spec M4c); `compare-watch.py WATCH --keys` gives the player's keys the original sampled; `trace`, `find`, `render` and `render-audio` take `--no-ai` for runs of the original with it (`trace`, `find`, `render` and `render-audio` take `--cfg FILE` to start from a `dr.cfg`, as `reference-run.sh --cfg` does); the watch log also holds the rocket flames' picture (`fp` in the trace); `--drive PATH:FROM:TO` (which watches too) drives the player's car along PATH, a file of `x y` lines, from the race's frame FROM to its point TO, holding the arrows as a player would (spec M5); the watch log's `.menus` file has the menus' count of waits, copper row and pulse as they move, and `trace --menus` gives ours (spec M7) |
| `scripts/package.sh linux VERSION dist` and `scripts/smoke-test.sh PROGRAM` | a player's package of the release build (also `windows`, and `macos` from both Mac targets), and its program run on the test scene for ten seconds; `.github/workflows/release.yml` does both on each system (spec M7) |
| `target/release/deadrally -hd --bench3d` | how long an HD race's frames take from above and in the 3D view of `camera` in `config.toml` (tilted if that is from above), its first race with the `view_rows` there, in turns, in the game's own loop with the computer at the wheel of a practice: each part, the work without the wait for the screen, and the frames that come late, median to longest; `-novsync` too, and `--bench3d=race` for a Quick Race with four cars. `--bench3d-rows N` has all its frames in 3D of N rows, and `--chip-shows` has the graphics chip show the game without SDL's renderer, which is a trial ([plan](docs/design/2027-01-01-present-design.md)). It changes nothing in `config.toml` or `practice.dat` |
| `scripts/spike-check.sh screens target/release/deadrally captures/x 10` | screenshots and stats without a monitor (Xvfb; sound to a file) |
| `scripts/fullscreen-check.sh target/release/deadrally captures/fs` | four fullscreen toggles on the real GPU without a monitor (headless Weston) |

## Commits and pull requests

- Prefixes `feat:`, `fix:`, `docs:`, `test:`, `refactor:`, `ci:`, `build:`; subject at most 50 characters, imperative mood.
- A body only when several things changed, as a `- ` list.
- One topic per pull request; CI must be green.
