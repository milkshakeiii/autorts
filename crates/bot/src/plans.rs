//! The build orders: bot v0's for each faction, and reference bot 0's.
//!
//! These name units and buildings, so they're tied to the two demo factions. The
//! tactical layer isn't.

use crate::build::{At, Count, Plan, Site, Step};

fn step(at: At, building: &'static str, site: Site) -> Step {
    Step { at, building, site }
}

/// Bot v0 as Terran: Marines and Medics off two Barracks, an early expansion,
/// then Siege Tanks, with infantry upgrades.
pub fn terran_v0() -> Plan {
    use At::Workers as W;
    use Site::*;
    Plan {
        worker: "scv",
        supply_building: Some("supply_depot"),
        supply_unit: None,
        max_workers: 48,
        fast_workers: 0,
        steps: vec![
            step(W(10), "barracks", Main),
            step(W(12), "barracks", Main),
            step(W(14), "refinery", Energy),
            step(W(16), "academy", Main),
            step(W(18), "command_center", Expansion),
            step(W(21), "barracks", Main),
            step(W(23), "engineering_bay", Main),
            step(W(26), "factory", Main),
            step(W(28), "machine_shop", Main),
            step(W(30), "refinery", Energy),
            step(W(34), "command_center", Expansion),
            step(W(37), "armory", Main),
            step(W(40), "refinery", Energy),
        ],
        army: vec![("marine", 10), ("medic", 2), ("firebat", 2), ("siege_tank", 6)],
        research: vec!["u238_shells", "infantry_weapons", "infantry_armor", "vehicle_weapons", "infantry_weapons", "infantry_armor", "caduceus_reactor"],
        scale: vec![("barracks", 6), ("factory", 3)],
        detection: vec![("engineering_bay", Count::One), ("missile_turret", Count::PerBase)],
        morphs: vec![],
        defense: None,
    }
}

/// Bot v0 as Zerg: an early expansion and Spawning Pool, Drones first, then
/// Zerglings and Hydralisks behind a Sunken Colony or two, and upgrades.
pub fn zerg_v0() -> Plan {
    use At::Workers as W;
    use Site::*;
    Plan {
        worker: "drone",
        supply_building: None,
        supply_unit: Some("overlord"),
        max_workers: 46,
        fast_workers: 16,
        steps: vec![
            step(W(10), "hatchery", Expansion),
            step(W(11), "spawning_pool", Main),
            step(W(13), "extractor", Energy),
            step(W(16), "sunken_colony", Defense),
            step(W(16), "hydralisk_den", Main),
            step(W(18), "sunken_colony", Defense),
            step(W(20), "evolution_chamber", Main),
            step(W(22), "extractor", Energy),
            step(W(24), "hatchery", Main),
            step(W(28), "hatchery", Expansion),
            step(W(32), "extractor", Energy),
        ],
        army: vec![("zergling", 4), ("hydralisk", 8)],
        research: vec!["metabolic_boost", "missile_attacks", "grooved_spines", "muscular_augments", "carapace", "melee_attacks", "missile_attacks", "carapace"],
        scale: vec![("hatchery", 6)],
        detection: vec![("evolution_chamber", Count::One), ("spore_colony", Count::PerBase)],
        morphs: vec![],
        defense: Some(("sunken_colony", 5)),
    }
}

/// Reference bot 0 as Terran: SCVs, one Barracks, Marines, and a timed attack.
pub fn terran_ref0() -> Plan {
    Plan {
        worker: "scv",
        supply_building: Some("supply_depot"),
        max_workers: 16,
        steps: vec![step(At::Workers(10), "barracks", Site::Main)],
        army: vec![("marine", 1)],
        ..Plan::default()
    }
}

/// Reference bot 0 as Zerg: Drones, a Spawning Pool, Zerglings from the one
/// Hatchery, and a timed attack.
pub fn zerg_ref0() -> Plan {
    Plan {
        worker: "drone",
        supply_unit: Some("overlord"),
        max_workers: 14,
        fast_workers: 9,
        steps: vec![step(At::Workers(9), "spawning_pool", Site::Main)],
        army: vec![("zergling", 1)],
        ..Plan::default()
    }
}
