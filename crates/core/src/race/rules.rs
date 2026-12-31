//! DeadRally's other rules for a Quick Race (docs/design/2026-12-31-race-rules-design.md): the
//! knockout, the mine run and the last car standing. A race has the original's unless its set-up
//! says otherwise, and then nothing here does anything. Who is out stays out: the race goes on
//! without them, and their place is theirs.

mod said;

pub(super) use self::said::wet_road;

use crate::audio::Sound;

use super::driving::{Car, FULL_BAR};
use super::laps::{self, Zones};
use super::told::Teller;
use super::wet;
use super::{FULL, Race, START_FRAME};

/// By which a race is won.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rules {
    /// The original's: the first over the line after all laps.
    #[default]
    Laps,
    /// Each time the leader has ended a lap, from the second on, the last car still running is out.
    Knockout,
    /// The original's, but with six mines for everybody and nothing to shoot.
    MineRun,
    /// No finish line: the last car still running.
    LastStanding,
}

/// The mines everybody starts with.
const MINES_OF_A_RUN: i32 = 6;
const MINES_OF_A_FIGHT: i32 = 2;
/// The kinds of pick-ups: ammunition, turbo, and the small and the big repair.
const AMMUNITION: i32 = 1;
const TURBO: i32 = 2;
const REPAIRS: [i32; 2] = [5, 8];
/// The laps of a race without a finish line, more than anybody drives; the boards have a dash.
pub(super) const NO_END: i32 = 200;
/// What a lap of the last car standing brings of the ammunition.
const LAP_BRINGS: i32 = FULL_BAR / 4;
/// The ticks of a second, and those from which on every car loses its health there, a minute after
/// the start: one per cent each second.
const SECOND: i32 = 70;
const WEARS_FROM: i32 = START_FRAME + 60 * SECOND;
const PER_CENT: i32 = FULL_BAR / 100;
/// Who gets no further round the track for so long there is told to, and then loses so many times as
/// much: whoever hid from the others would last the longest.
const TOLD_AFTER: i32 = 8 * SECOND;
const HIDES_AFTER: i32 = 12 * SECOND;
const HIDING: i32 = 5;

/// The ticks a car knocked out still shows, blinking as the original's pick-ups do before they go.
const GOES: i32 = 105;
const BLINK: i32 = 7;
/// The channel of the three beeps, which no other sound of a race has, their sound, the start
/// lights' own, and each one's pitch and ticks from the first.
const BEEP_CHANNEL: usize = 7;
const BEEP: u8 = 44;
const BEEPS: [(i32, u32); 3] = [(0, 0x3_0000), (14, 0x2_6000), (28, 0x1_E000)];

impl Rules {
    pub(super) fn mines(self) -> Option<i32> {
        match self {
            Rules::MineRun => Some(MINES_OF_A_RUN),
            Rules::LastStanding => Some(MINES_OF_A_FIGHT),
            Rules::Laps | Rules::Knockout => None,
        }
    }

    /// The laps of a race that would have so many.
    pub(super) fn laps(self, laps: i32, cars: usize) -> i32 {
        match self {
            Rules::Laps | Rules::MineRun => laps,
            Rules::Knockout => cars as i32,
            Rules::LastStanding => NO_END,
        }
    }

    /// The pick-up that lies on the track in the place of one of `kind`.
    pub(super) fn pick_up(self, kind: i32) -> i32 {
        match self {
            Rules::MineRun if kind == AMMUNITION => TURBO,
            Rules::LastStanding if REPAIRS.contains(&kind) => AMMUNITION,
            _ => kind,
        }
    }

    /// Whether who is wrecked or knocked out stays that, whatever they roll over.
    pub(super) fn out_for_good(self) -> bool {
        matches!(self, Rules::Knockout | Rules::LastStanding)
    }

    /// Each car as it stands on the grid of a `wet` road or a dry one.
    pub(super) fn equip(self, wet: bool, car: &mut Car) {
        if let Some(mines) = self.mines().or(wet.then_some(wet::MINES)) {
            car.handling.mines = mines;
        }
        if self == Rules::MineRun {
            car.handling.weapons_bar = 0;
        }
    }
}

/// What the rules keep of a race under way.
#[derive(Clone, Debug, Default)]
pub(super) struct Referee {
    pub(super) rules: Rules,
    /// The lap the leader is on, and whether nobody is out as it ends: the first, or one in which
    /// somebody has been wrecked, who is the one out.
    lap: i32,
    spared: bool,
    /// How many were still running at the last tick.
    running: usize,
    /// Who is out if the leader reaches the line now, in the last quarter of a lap.
    pub(super) danger: Option<usize>,
    /// The ticks since three beeps began, while they last.
    beeping: Option<i32>,
    /// The race's ticks, the countdown's too, and by place on the grid the lap each car was on.
    clock: i32,
    laps: Vec<i32>,
    /// How many zones each has gone, and the clock as it got there.
    gone: Vec<(i32, i32)>,
    /// Those whose health ran out by itself.
    pub(super) worn: Vec<usize>,
    /// The health each car running then has lost by itself.
    pub(super) wear: i32,
    /// What they say, and how many of the race's wrecks they have told of.
    pub(super) teller: Teller,
    told: usize,
    /// When they have said that every car loses its health now.
    drain_told: Option<i32>,
}

impl Referee {
    pub(super) fn new(rules: Rules, cars: &[Car]) -> Referee {
        Referee {
            rules,
            lap: 1,
            spared: true,
            running: cars.len(),
            laps: cars.iter().map(|car| car.lap).collect(),
            gone: vec![(0, START_FRAME); cars.len()],
            ..Referee::default()
        }
    }

    /// The ticks since the car in place `slot` last got further round the track.
    fn stands(&self, slot: usize) -> i32 {
        self.clock - self.gone[slot].1
    }

    /// Whether one of DeadRally's own opponents lays a mine now for the next lap, though nobody is
    /// behind: in a mine run so often that they are all on the track as the race ends.
    pub(super) fn mine_due(&self, car: &Car, laps: i32, zones: i32) -> bool {
        // Only there: a practice has no end to its laps.
        self.rules == Rules::MineRun && {
            let left = (laps - car.lap + 1) * zones - car.zone;
            car.handling.mines * laps * zones > MINES_OF_A_RUN * left
        }
    }
}

/// Whether a car is still in the race.
pub(super) fn runs(car: &Car) -> bool {
    !car.finished && car.handling.damage > 0
}

impl Car {
    /// Whether it shows: one knocked out blinks a while and is gone.
    pub(super) fn shows(&self) -> bool {
        self.out == 0 || (self.out < GOES && self.out / BLINK % 2 == 0)
    }
}

impl Race {
    /// The rules' step of a tick, after the laps' and the wrecks' own.
    pub(super) fn referee(&mut self, sound: &mut Sound) {
        for car in self.cars.iter_mut().filter(|car| car.out > 0) {
            car.out = (car.out + 1).min(GOES);
        }
        self.rules.clock += 1;
        match self.rules.rules {
            Rules::Laps | Rules::MineRun => return,
            Rules::Knockout => self.knock_out(),
            Rules::LastStanding => self.wear(),
        }
        let running: Vec<usize> = self.running().collect();
        if let [winner] = running[..]
            && !self.laps_state.over
        {
            self.laps = self.cars[winner].lap;
            self.end_for(winner);
            self.laps_state.over = true;
        }
        self.rules.running = self.running().count();
        self.beep(sound);
        self.tell_rules();
    }

    fn running(&self) -> impl Iterator<Item = usize> + '_ {
        let cars = self.cars.iter().enumerate();
        cars.filter(|(_, car)| runs(car)).map(|(slot, _)| slot)
    }

    /// The race is over for a car that did not come to the line for it.
    fn end_for(&mut self, slot: usize) {
        let car = &mut self.cars[slot];
        car.finished = true;
        car.handling.engine = 0.0;
        self.timing.over(slot);
    }

    /// The last by the road it has gone: a wreck's place can go to a car a lap behind for a while.
    fn last_running(&self) -> Option<usize> {
        self.running().min_by_key(|&slot| {
            let car = &self.cars[slot];
            (car.lap, car.zone, -car.place)
        })
    }

    fn knock_out(&mut self) {
        let running = self.running().count();
        // The winner over the line is no wreck.
        let over = self.laps_state.over;
        self.rules.spared |= running < self.rules.running && !over;
        // A wreck that rolls over the line has not ended a lap.
        let whole = self.cars.iter().filter(|car| car.handling.damage > 0);
        let lap = whole.map(|car| car.lap).max().unwrap_or(0);
        let begun = lap > self.rules.lap;
        if (begun && !self.rules.spared || over)
            && let Some(last) = self.last_running()
        {
            self.end_for(last);
            self.cars[last].out = 1;
            self.wrecks.push(last);
            laps::place_wrecks(&mut self.cars, &mut self.wrecks);
        }
        if begun {
            (self.rules.lap, self.rules.spared) = (lap, false);
        }
        // Somebody is out after each lap from the next on, and after this one unless all are spared.
        let running = self.running().count() as i32;
        if running > 1 && !over {
            self.laps = self.rules.lap + running - 2 + i32::from(self.rules.spared);
        }
        self.find_danger();
    }

    /// Who is last as the leader comes round the last quarter of a lap.
    fn find_danger(&mut self) {
        let zones = Zones::of(&self.track).count;
        let near = self.running().any(|slot| {
            let car = &self.cars[slot];
            car.lap == self.rules.lap && 4 * car.zone >= 3 * zones
        });
        let last = self.last_running();
        let danger = last.filter(|_| near && !self.rules.spared && !self.laps_state.over);
        let before = std::mem::replace(&mut self.rules.danger, danger);
        // As the quarter begins, and when the player falls back to the last place in it.
        if danger.is_some() && (before.is_none() || danger != before && danger == Some(self.player))
        {
            self.rules.beeping = Some(0);
        } else if danger.is_none() {
            self.rules.beeping = None;
        }
    }

    fn beep(&mut self, sound: &mut Sound) {
        let Some(tick) = self.rules.beeping else {
            return;
        };
        if let Some((_, pitch)) = BEEPS.iter().find(|(at, _)| *at == tick) {
            sound.trigger_at(BEEP_CHANNEL, BEEP, FULL, *pitch);
        }
        self.rules.beeping = (tick < BEEPS[2].0).then_some(tick + 1);
    }

    /// The last car standing's tick: a lap brings ammunition, after a minute every car wears out,
    /// and the healthiest is the first.
    fn wear(&mut self) {
        for (car, lap) in self.cars.iter_mut().zip(&mut self.rules.laps) {
            if car.lap > *lap {
                let bar = &mut car.handling.weapons_bar;
                *bar = (*bar + LAP_BRINGS).min(FULL_BAR);
                *lap = car.lap;
            }
        }
        let zones = Zones::of(&self.track).count;
        for (car, gone) in self.cars.iter().zip(&mut self.rules.gone) {
            let now = car.lap * zones + car.zone;
            if now > gone.0 {
                *gone = (now, self.rules.clock.max(START_FRAME));
            }
        }
        let mut running: Vec<usize> = self.running().collect();
        // The least healthy first, and of two the one further behind.
        running.sort_by_key(|&slot| {
            let car = &self.cars[slot];
            (car.handling.damage, -car.place)
        });
        let since = self.rules.clock - WEARS_FROM;
        // What a second takes, a little each tick.
        let part = |tick: i32| PER_CENT * tick / SECOND;
        let wear = if since > 0 {
            part(since) - part(since - 1)
        } else {
            0
        };
        self.rules.wear += wear;
        let clock = self.rules.clock;
        let hiding = part(HIDING * clock) - part(HIDING * (clock - 1));
        // One is always left to win.
        let but_the_best = running.len().saturating_sub(1);
        for (index, &slot) in running.iter().enumerate() {
            let hides = self.rules.stands(slot) > HIDES_AFTER;
            let wear = wear + if hides { hiding } else { 0 };
            let health = &mut self.cars[slot].handling.damage;
            let least = i32::from(index >= but_the_best);
            *health = (*health - wear).max(least);
            if *health == 0 {
                self.rules.worn.push(slot);
            }
        }
        laps::place_wrecks(&mut self.cars, &mut self.wrecks);
        let healthiest = running.iter().rev().filter(|&&slot| runs(&self.cars[slot]));
        for (place, slot) in (1..).zip(healthiest.copied().collect::<Vec<_>>()) {
            self.cars[slot].place = place;
        }
        for slot in self.wrecks.clone() {
            self.timing.over(slot);
        }
    }
}
