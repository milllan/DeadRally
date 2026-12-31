//! A whole campaign nobody plays, to see whether it can be won: the player signs up, races, repairs
//! and buys by simple rules, from the last place with the first car until they lead the ranking.

use deadrally_gamedata::assets::Assets;

use super::{Field, Pilot, Rules, Trial, drive, grid};
use crate::books::WRECKED;
use crate::campaign::{Campaign, SignUp};
use crate::menu::results::{POINTS, unplayed};
use crate::menu::shop::{repair_step, trade_in};
use crate::menu::sponsors::broke;

/// The money kept when a car or an upgrade is bought: for so many repairs of ten points of damage.
const REPAIRS: i32 = 3;

/// A race of a season as it came out for the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Round {
    pub race: usize,
    pub place: i32,
    pub damage: i32,
    /// After it: the place in the ranking, the points, the money, and the car with its engine.
    pub rank: i32,
    pub points: i32,
    pub money: i32,
    pub car: i32,
    pub engine: i32,
}

/// Plays a campaign of the game's `difficulty` from `seed` until the player leads, at most
/// `rounds` races.
pub fn season(
    assets: &Assets,
    (seed, difficulty): (u32, usize),
    (player, opponents): (Pilot, Pilot),
    rounds: usize,
) -> Vec<Round> {
    let texts = &assets.menu.texts;
    let mut campaign = Campaign::new(seed);
    campaign.init_drivers(&texts.campaign.cars, &texts.campaign.driver_names);
    campaign.player_mut().set_name(b"Player");
    let mut played: Vec<Round> = Vec::new();
    while played.len() < rounds && !campaign.player_leads() {
        if shop(assets, &mut campaign) {
            break;
        }
        let me = campaign.player_index;
        let order = &texts.hall_of_fame.circuit_order;
        let last = &mut campaign.last_circuits;
        let mut sign_up = SignUp::new(&mut campaign.rand, order, last, me);
        // The race the car is made for, or after two last places in a row an easier one.
        let race = [0, 0, 1, 1, 2, 2][campaign.player().car.clamp(0, 5) as usize];
        let beaten = |rounds: &[Round]| rounds.iter().all(|round| round.place == 4);
        let lost = played.len() >= 2 && beaten(&played[played.len() - 2..]);
        let race = race - usize::from(lost && race > 0);
        sign_up.enter(race, me);
        sign_up.fill_at_once(&mut campaign.rand, &campaign.drivers);
        sign_up.sort_entrants();
        for (driver, record) in campaign.drivers.iter_mut().enumerate() {
            if driver != me {
                record.damage = 0;
            }
        }
        campaign.set_up_racers(&sign_up.entrants[race]);
        campaign.entered_race = Some(race);
        let trial = Trial {
            circuit: sign_up.circuits[race],
            seed,
            difficulty,
            race,
            rank: 20,
            player,
            opponents,
            even: false,
            rules: Rules::Laps,
            wet: false,
        };
        let field = Field {
            drivers: grid(assets, &campaign, difficulty),
            player: campaign.player_racer(),
            money: true,
        };
        let (raced, _) = drive(assets, &trial, field, &mut campaign.rand, |_, _, _| {});
        let outcome = raced.outcome();
        let books = campaign.settle(&outcome);
        points(&mut campaign, &sign_up, race, &outcome);
        campaign.rank_drivers();
        let record = campaign.player();
        played.push(Round {
            race,
            place: books.place,
            damage: record.damage,
            rank: record.rank,
            points: record.points,
            money: record.money,
            car: record.car,
            engine: record.engine,
        });
    }
    played
}

/// The points of the round's three races as the results give them (`race_page`): the player's as
/// it came out, the others by their cars.
fn points(
    campaign: &mut Campaign,
    sign_up: &SignUp,
    raced: usize,
    outcome: &crate::books::Outcome,
) {
    let me = campaign.player_index;
    for (race, entrants) in sign_up.entrants.iter().enumerate() {
        let mut places = *entrants;
        if race == raced {
            for (&driver, finish) in entrants.iter().zip(&outcome.finishes) {
                places[(finish.place - 1).clamp(0, 3) as usize] = driver;
            }
        } else {
            places = unplayed(&mut places, &campaign.drivers);
        }
        for (&driver, points) in places.iter().zip(POINTS[race]) {
            let record = &mut campaign.drivers[driver];
            let wrecked = race == raced && record.damage == WRECKED;
            if !wrecked && !(driver == me && outcome.lapped) {
                record.points += points;
            }
        }
    }
}

/// The shop before a race, and whether it is the end of the road there: what the sponsors pay, the car repaired as far as the money goes, then the best car it
/// reaches, or else engine, armour and tires.
fn shop(assets: &Assets, campaign: &mut Campaign) -> bool {
    while let Some(popup) = campaign.popup_due(false, false) {
        campaign.settle_popup(popup);
        campaign.popup_told(popup);
    }
    let cars = &assets.menu.texts.campaign.cars;
    let player = campaign.player_mut();
    let spec = cars[player.car as usize];
    // With weapons on, as in all of these races.
    let refund = trade_in(player, spec.repair_price, true);
    if broke(player, refund, spec.repair_price / 2) {
        return true;
    }
    let better = (player.car + 1..cars.len() as i32).rev().find(|&car| {
        let spec = cars[car as usize];
        player.money + refund >= spec.price + REPAIRS * spec.repair_price / 2
    });
    if let Some(car) = better {
        let price = cars[car as usize].price;
        player.money += refund - price;
        (player.car, player.car_price) = (car, price);
        (player.damage, player.engine) = (0, 0);
        (player.tires, player.armour) = (0, 0);
        return false;
    }
    while player.damage > 0 {
        let (cost, left) = repair_step(player.damage, spec.repair_price, true);
        if player.money < cost {
            break;
        }
        player.money -= cost;
        player.car_price += cost;
        player.damage = left;
    }
    let repair = spec.repair_price / 2;
    // Hurt and no money: a lesser car in one piece.
    if player.damage > 60 {
        let refund = trade_in(player, spec.repair_price, true);
        let whole = |&car: &i32| cars[car as usize].price <= player.money + refund;
        if let Some(car) = (0..player.car).rev().find(whole) {
            let price = cars[car as usize].price;
            player.money += refund - price;
            (player.car, player.car_price) = (car, price);
            (player.damage, player.engine) = (0, 0);
            (player.tires, player.armour) = (0, 0);
        }
        return false;
    }
    for kind in [0, 2, 1] {
        let level = [player.engine, player.tires, player.armour][kind];
        if level >= spec.upgrades[kind] {
            continue;
        }
        let price = spec.upgrade_prices[kind][level as usize];
        if player.money >= price + REPAIRS * repair {
            player.money -= price;
            player.car_price += price;
            match kind {
                0 => player.engine += 1,
                1 => player.tires += 1,
                _ => player.armour += 1,
            }
        }
    }
    false
}
