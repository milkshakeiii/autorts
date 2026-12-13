//! A match: players, their resources and supply, buildings and what they train and
//! research, resource nodes, and workers gathering and building.
//!
//! Resources are kept in thousandths ("milli") so instant-deposit gathering can add
//! a fraction each tick and stay exact. Supply is kept in halves, since a Zergling
//! uses half a supply.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::combat::{BuildingCombat, CombatKind, Fighter, Target, Vision, combat_rules};
use crate::data::{Ability, BuildMode, Cost, Deposit, Faction, Placement, Resource, Rules, Sharing};
use crate::map::{Map, Tile};
use crate::terrain::{Pos, SUB, TILE, heights};
use crate::world::{TICKS_PER_SECOND, World};

/// A match's resource amounts, from the TOML file beside its map.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapResources {
    pub matter_per_patch: u32,
    pub energy_per_node: u32,
}

pub const DEMO_RESOURCES: &str = include_str!("../../../maps/demo.toml");

/// The maps built into the program, by name: each one's map file and its
/// resources file. A match is on the first unless it says otherwise.
/// (The six after the demo map were drawn on 2026-12-12, three for open ground
/// and three for broken ground, and all kept: see `maps/README.md`.)
pub const MAPS: &[(&str, &str, &str)] = &[
    ("demo", crate::map::DEMO_MAP, DEMO_RESOURCES),
    ("back-door", include_str!("../../../maps/back-door.txt"), include_str!("../../../maps/back-door.toml")),
    ("two-fronts", include_str!("../../../maps/two-fronts.txt"), include_str!("../../../maps/two-fronts.toml")),
    ("mesa", include_str!("../../../maps/mesa.txt"), include_str!("../../../maps/mesa.toml")),
    ("fords", include_str!("../../../maps/fords.txt"), include_str!("../../../maps/fords.toml")),
    ("canyon", include_str!("../../../maps/canyon.txt"), include_str!("../../../maps/canyon.toml")),
    ("causeways", include_str!("../../../maps/causeways.txt"), include_str!("../../../maps/causeways.toml")),
];

const MILLI: u64 = 1000;
/// Most items a building's queue holds, as in Brood War.
/// Orders a building can hold waiting, beside the ones under way. With one slot
/// that's 5 in all, as in Brood War; the Hatchery's 3 slots make it 7.
pub const QUEUE_WAITING: usize = 4;
/// How close a unit must get to a node or building to use it, beyond its radius.
/// More than a lone unit's arrival distance, so a unit that stops short still counts.
const REACH: i64 = 16 * SUB as i64;
/// How near a worker of radius `r` has to be to a node or a building to use it.
/// A move order counts as arrived a radius (and a pixel) short of its target,
/// and the target is itself a radius outside the rectangle, on both axes at a
/// corner, so a worker can come to rest up to about 2.4 radii away. A small
/// worker's reach covers that already; a wide or a flying one stopped short
/// for good, and gathered and built nothing.
fn reach(r: i64) -> i64 {
    (r + REACH).max(5 * r / 2 + 2 * SUB as i64)
}

/// How far past reach a gathering worker can be pushed before it walks back.
const PUSHED: i64 = 8 * SUB as i64;

fn ticks(seconds: f64) -> u32 {
    (seconds * TICKS_PER_SECOND as f64).round().max(1.0) as u32
}

/// How one kind of unit gathers one resource.
#[derive(Clone, Debug)]
pub struct GatherSpec {
    pub resource: Resource,
    pub sharing: Sharing,
    pub max_per_node: u32,
    pub deposit: Deposit,
    pub amount_milli: u64,
    pub ticks: u32,
    pub rate_milli_per_tick: u64,
    /// The building kind it gathers inside or at, for energy.
    pub at: Option<usize>,
}

/// What the game needs to know about a unit kind beyond movement. Indexed like
/// `World::kinds`.
#[derive(Clone, Debug)]
pub struct UnitRules {
    pub faction: usize,
    pub supply2: u32,
    pub supply_provided2: u32,
    pub cost: Cost,
    pub build_ticks: u32,
    /// Building kinds it needs, besides the one that trains it.
    pub requires: Vec<usize>,
    pub gather: Vec<GatherSpec>,
    pub build: Option<(BuildMode, Vec<usize>)>,
    pub start_count: u32,
}

#[derive(Clone, Debug)]
pub struct ResearchKind {
    pub id: String,
    pub name: String,
    pub cost: Cost,
    pub cost_per_level: Cost,
    pub ticks: u32,
    pub levels: u32,
    pub requires: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct BuildingKind {
    pub faction: usize,
    pub id: String,
    pub name: String,
    pub w: i32,
    pub h: i32,
    /// Thousandths.
    pub hp: i64,
    pub cost: Cost,
    pub build_ticks: u32,
    pub supply_provided2: u32,
    pub trains: Vec<usize>,
    pub slots: u32,
    pub requires: Vec<usize>,
    pub research: Vec<ResearchKind>,
    pub dropoff: Vec<Resource>,
    pub on_node: Option<Resource>,
    pub placement: Placement,
    pub start_count: u32,
    /// Building kinds it can be upgraded into.
    pub upgrades: Vec<usize>,
    /// The building it's upgraded from, if any.
    pub upgraded_from: Option<usize>,
    /// What it counts as for requirements: itself, and every building it's
    /// upgraded from, down the line. (Its `trains` and `research` already
    /// hold theirs.)
    pub counts_as: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Train { kind: usize, gather: Option<Resource> },
    Research { index: usize, level: u32 },
    /// Becoming another building. Like research, it has the building to
    /// itself.
    Upgrade { into: usize },
}

#[derive(Clone, Debug)]
pub struct Active {
    pub job: Job,
    pub ticks_left: u32,
}

#[derive(Clone, Debug)]
pub struct Building {
    pub id: u32,
    pub kind: usize,
    pub owner: u8,
    /// Top-left tile.
    pub x: i32,
    pub y: i32,
    /// Thousandths.
    pub hp: i64,
    pub complete: bool,
    pub build_ticks_left: u32,
    /// The worker building it, for workers that stay.
    pub builder: Option<u32>,
    /// Whether it only grows while its worker is there.
    pub needs_builder: bool,
    pub queue: Vec<Job>,
    pub active: Vec<Active>,
    /// The resource node it stands on.
    pub node: Option<usize>,
    /// The worker inside, for one-per-node gathering inside it.
    pub inside: Option<u32>,
    /// For buildings that attack: each attack's cooldown, and what it's shooting.
    pub cooldowns: Vec<u32>,
    pub target: Option<Target>,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub resource: Resource,
    /// Tile rectangle: x, y, width, height.
    pub rect: (i32, i32, i32, i32),
    pub remaining_milli: u64,
    /// The worker gathering, for one-per-node gathering.
    pub occupant: Option<u32>,
    /// How many are gathering at once, for multiples-ok gathering.
    pub harvesters: u32,
    /// Workers that have picked this node.
    pub assigned: u32,
    /// The building standing on it.
    pub building: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub id: u8,
    pub faction: usize,
    pub matter_milli: u64,
    pub energy_milli: u64,
    pub gathered_matter_milli: u64,
    pub gathered_energy_milli: u64,
    pub supply_used2: u32,
    pub supply_cap2: u32,
    /// Research levels finished, by research id.
    pub research: BTreeMap<String, u32>,
    /// Ticks a finished production slot waited for supply.
    pub supply_blocked_ticks: u64,
    /// Units lost.
    pub lost: u32,
}

impl Player {
    pub fn matter(&self) -> u64 {
        self.matter_milli / MILLI
    }
    pub fn energy(&self) -> u64 {
        self.energy_milli / MILLI
    }
    pub fn can_afford(&self, c: Cost) -> bool {
        self.matter_milli >= c.matter as u64 * MILLI && self.energy_milli >= c.energy as u64 * MILLI
    }
    fn pay(&mut self, c: Cost) {
        self.matter_milli -= c.matter as u64 * MILLI;
        self.energy_milli -= c.energy as u64 * MILLI;
    }
}

/// What a worker is doing.
#[derive(Clone, Debug, PartialEq)]
pub enum Task {
    Idle,
    Gather { resource: Resource, node: Option<usize>, phase: GatherPhase },
    Build { kind: usize, x: i32, y: i32, waited: u32 },
    Constructing { building: u32 },
    /// On the way to carry on a building whose worker was killed or called away.
    Resume { building: u32, waited: u32 },
}

#[derive(Clone, Debug, PartialEq)]
pub enum GatherPhase {
    /// Heading to the node (or the building on it).
    ToNode { waited: u32 },
    /// Gathering a load at a one-per-node node, or inside its building.
    Working { ticks_left: u32 },
    /// Taking a load back.
    ToDropoff { carrying_milli: u64 },
    /// Gathering straight into the bank.
    Harvesting,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    NotYours,
    NotBuiltYet,
    CantTrainThat,
    CantResearchThat,
    Missing(String),
    QueueFull,
    CantAfford,
    Researched,
    BadSpot,
    NoBuilder,
    NoSuchAbility,
    /// The ability works by itself (detection, healing).
    Passive,
    NeedsResearch(String),
    NotEnoughMana,
    NotEnoughHealth,
    BadTarget,
    /// Locked down, transforming, or inside a building.
    Busy,
    NoSupply,
    /// Used too recently.
    CoolingDown,
    CantUpgradeThat,
    /// Already becoming another building.
    Upgrading,
}

pub struct Game {
    pub world: World,
    pub rules: Rules,
    pub factions: Vec<Faction>,
    pub units: Vec<UnitRules>,
    pub building_kinds: Vec<BuildingKind>,
    pub players: Vec<Player>,
    /// Kept in id order.
    pub buildings: Vec<Building>,
    pub nodes: Vec<Node>,
    /// Workers' tasks and jobs, by unit id.
    pub tasks: BTreeMap<u32, Task>,
    pub jobs: BTreeMap<u32, Resource>,
    next_building: u32,
    /// Every unit's combat state, by unit id.
    pub fighters: BTreeMap<u32, Fighter>,
    /// Combat rules, indexed like `units` and `building_kinds`.
    pub combat_kinds: Vec<CombatKind>,
    pub building_combat: Vec<BuildingCombat>,
    /// Each player's fog of war.
    pub vision: Vec<Vision>,
    /// Each tile's height, for sight.
    pub heights: Vec<u8>,
    /// This tick's hits, which all land together at its end.
    pub(crate) pending_hits: Vec<(Target, crate::data::AttackType, i64, Vec<crate::combat::EffectRules>)>,
    /// Projectiles in the air.
    pub shots: Vec<crate::combat::Shot>,
    /// Beams showing, for drawing: their damage is done.
    pub beams: Vec<crate::combat::Beam>,
}

fn find_index<T>(v: &[T], f: impl Fn(&T) -> bool) -> Option<usize> {
    v.iter().position(f)
}

impl Game {
    /// A match on a map: each player gets a faction (by index into `factions`), its
    /// starting buildings on the map's start spot, and its starting units.
    pub fn new(map: Map, res: MapResources, rules: Rules, factions: Vec<Faction>, player_factions: &[usize]) -> Game {
        let refs: Vec<&Faction> = factions.iter().collect();
        let world = World::with_factions(map, &refs);
        let mut building_kinds = Vec::new();
        for (fi, f) in factions.iter().enumerate() {
            for b in &f.buildings {
                building_kinds.push(BuildingKind {
                    faction: fi,
                    id: b.id.clone(),
                    name: b.name.clone(),
                    w: b.size[0] as i32,
                    h: b.size[1] as i32,
                    hp: crate::combat::milli(b.hp),
                    cost: b.cost,
                    build_ticks: ticks(b.hp * rules.building_seconds_per_hp),
                    supply_provided2: (b.supply_provided * 2.0).round() as u32,
                    trains: Vec::new(),
                    slots: b.production_slots,
                    requires: Vec::new(),
                    research: Vec::new(),
                    dropoff: b.dropoff.clone(),
                    on_node: b.on_node,
                    placement: b.placement,
                    start_count: b.start_count,
                    upgrades: Vec::new(),
                    upgraded_from: None,
                    counts_as: Vec::new(),
                });
            }
        }
        // Wires, now that every kind has an index.
        // World kinds are every faction's units in order, so a faction's units start
        // after the ones before it.
        let offsets: Vec<usize> = factions.iter().scan(0, |n, f| { let o = *n; *n += f.units.len(); Some(o) }).collect();
        let unit_index = |fi: usize, id: &str| factions[fi].units.iter().position(|u| u.id == id).map(|i| offsets[fi] + i);
        let bindex = |fi: usize, id: &str| find_index(&building_kinds, |k: &BuildingKind| k.faction == fi && k.id == id);
        let mut wired = building_kinds.clone();
        let mut bi = 0;
        for (fi, f) in factions.iter().enumerate() {
            for b in &f.buildings {
                let k = &mut wired[bi];
                k.trains = b.trains.iter().filter_map(|u| unit_index(fi, u)).collect();
                k.requires = b.requires.iter().filter_map(|r| bindex(fi, r)).collect();
                k.research = b
                    .research
                    .iter()
                    .map(|r| ResearchKind {
                        id: r.id.clone(),
                        name: r.name.clone(),
                        cost: r.cost,
                        cost_per_level: r.cost_per_level,
                        ticks: ticks(r.time),
                        levels: r.levels,
                        requires: r.requires.iter().filter_map(|q| bindex(fi, q)).collect(),
                    })
                    .collect();
                k.upgrades = b.upgrades.iter().filter_map(|u| bindex(fi, u)).collect();
                bi += 1;
            }
        }
        // Upgrades: each building gets what the one it's upgraded from can
        // train and research, ahead of its own (so a research's place in the
        // list doesn't change when a building is upgraded), and counts as it.
        for k in 0..wired.len() {
            for &t in &wired[k].upgrades.clone() {
                wired[t].upgraded_from.get_or_insert(k);
            }
        }
        let line = |k: usize| -> Vec<usize> {
            // Oldest first, ending with k. (Bounded, against a loop in the data.)
            let mut v = vec![k];
            while let Some(p) = wired[*v.last().unwrap()].upgraded_from {
                if v.contains(&p) || v.len() > wired.len() {
                    break;
                }
                v.push(p);
            }
            v.reverse();
            v
        };
        let lines: Vec<Vec<usize>> = (0..wired.len()).map(line).collect();
        let own = wired.clone();
        for (k, l) in lines.into_iter().enumerate() {
            if l.len() == 1 {
                wired[k].counts_as = vec![k];
                continue;
            }
            let (mut trains, mut research) = (Vec::new(), Vec::<ResearchKind>::new());
            for &a in &l {
                for &u in &own[a].trains {
                    if !trains.contains(&u) {
                        trains.push(u);
                    }
                }
                for r in &own[a].research {
                    if !research.iter().any(|x| x.id == r.id) {
                        research.push(r.clone());
                    }
                }
            }
            wired[k].trains = trains;
            wired[k].research = research;
            wired[k].counts_as = l;
        }
        let building_kinds = wired;
        let mut units = Vec::new();
        for (fi, f) in factions.iter().enumerate() {
            for u in &f.units {
                let mut gather = Vec::new();
                let mut build = None;
                for a in &u.abilities {
                    match a {
                        Ability::Gather { resource, sharing, max_per_node, deposit, amount, time, rate, at, .. } => {
                            gather.push(GatherSpec {
                                resource: *resource,
                                sharing: *sharing,
                                max_per_node: max_per_node.unwrap_or(1),
                                deposit: *deposit,
                                amount_milli: (amount.unwrap_or(0.0) * MILLI as f64).round() as u64,
                                ticks: ticks(time.unwrap_or(1.0)),
                                rate_milli_per_tick: (rate.unwrap_or(0.0) * MILLI as f64 / TICKS_PER_SECOND as f64).round() as u64,
                                at: at.as_deref().and_then(|b| bindex(fi, b)),
                            });
                        }
                        Ability::Build { mode, buildings, .. } => {
                            build = Some((*mode, buildings.iter().filter_map(|b| bindex(fi, b)).collect()));
                        }
                        _ => {}
                    }
                }
                units.push(UnitRules {
                    faction: fi,
                    supply2: (u.supply * 2.0).round() as u32,
                    supply_provided2: (u.supply_provided * 2.0).round() as u32,
                    cost: u.cost,
                    build_ticks: ticks(u.build_time),
                    requires: u.requires.iter().filter_map(|r| bindex(fi, r)).collect(),
                    gather,
                    build,
                    start_count: u.start_count,
                });
            }
        }
        let nodes = find_nodes(&world.map, res);
        let (combat_kinds, building_combat) = combat_rules(&factions, &rules);
        let tiles = world.map.width() * world.map.height();
        let vision = (0..player_factions.len()).map(|_| Vision { seen: vec![0; tiles], explored: vec![false; tiles], epoch: 1 }).collect();
        let heights = heights(&world.map);
        let mut game = Game {
            world,
            rules,
            factions,
            units,
            building_kinds,
            players: Vec::new(),
            buildings: Vec::new(),
            nodes,
            tasks: BTreeMap::new(),
            jobs: BTreeMap::new(),
            next_building: 1,
            fighters: BTreeMap::new(),
            combat_kinds,
            building_combat,
            vision,
            heights,
            pending_hits: Vec::new(),
            shots: Vec::new(),
            beams: Vec::new(),
        };
        for (pi, &fi) in player_factions.iter().enumerate() {
            let id = pi as u8 + 1;
            let start = game.rules.starting_resources;
            game.players.push(Player {
                id,
                faction: fi,
                matter_milli: start.matter as u64 * MILLI,
                energy_milli: start.energy as u64 * MILLI,
                gathered_matter_milli: 0,
                gathered_energy_milli: 0,
                supply_used2: 0,
                supply_cap2: 0,
                research: BTreeMap::new(),
                supply_blocked_ticks: 0,
                lost: 0,
            });
            game.start_player(id);
        }
        game.update_supply_caps();
        game
    }

    /// The standard match: the demo map, Terran (player 1) against Zerg (player 2).
    pub fn demo() -> Game {
        Game::on_demo_map(&[0, 1])
    }

    /// A match on the demo map, with each player's faction (0 Terran, 1 Zerg).
    pub fn on_demo_map(player_factions: &[usize]) -> Game {
        use crate::data::{TERRAN_TOML, ZERG_TOML};
        let factions = vec![Faction::parse(TERRAN_TOML).unwrap(), Faction::parse(ZERG_TOML).unwrap()];
        Game::on_demo_map_with(factions, player_factions)
    }

    /// A match on the demo map between any factions: each player's is an index
    /// into `factions`.
    pub fn on_demo_map_with(factions: Vec<Faction>, player_factions: &[usize]) -> Game {
        use crate::map::DEMO_MAP;
        Game::on_map_with(DEMO_MAP, DEMO_RESOURCES, factions, player_factions).expect("the demo map")
    }

    /// A match on any map between any factions: the map as its file's text, and
    /// its resources file's (`maps/README.md`). The map needs a start spot for
    /// each player.
    pub fn on_map_with(map: &str, resources: &str, factions: Vec<Faction>, player_factions: &[usize]) -> Result<Game, String> {
        use crate::data::RULES_TOML;
        let map = Map::parse(map).map_err(|e| format!("the map: {e}"))?;
        let resources: MapResources = toml::from_str(resources).map_err(|e| format!("the map's resources: {e}"))?;
        for player in 1..=player_factions.len() as u8 {
            if map.count(Tile::Start(player)) == 0 {
                return Err(format!("the map has no start for player {player}"));
            }
        }
        Ok(Game::new(map, resources, Rules::parse(RULES_TOML).unwrap(), factions, player_factions))
    }

    pub fn player(&self, id: u8) -> &Player {
        &self.players[id as usize - 1]
    }

    pub(crate) fn player_mut(&mut self, id: u8) -> &mut Player {
        &mut self.players[id as usize - 1]
    }

    /// A player's starting spot: the top-left tile of its start rectangle.
    pub fn start_tile(&self, player: u8) -> Option<(i32, i32)> {
        tile_rects(&self.world.map, |t| t == Tile::Start(player)).first().map(|r| (r.0, r.1))
    }

    /// The map's expansion spots (top-left tiles of the base rectangles).
    pub fn base_spots(&self) -> Vec<(i32, i32)> {
        tile_rects(&self.world.map, |t| t == Tile::Base).into_iter().map(|r| (r.0, r.1)).collect()
    }

    fn start_player(&mut self, id: u8) {
        let fi = self.player(id).faction;
        let Some((sx, sy)) = self.start_tile(id) else { return };
        // The starting main building goes on the start spot.
        let starts: Vec<usize> = (0..self.building_kinds.len())
            .filter(|&k| self.building_kinds[k].faction == fi && self.building_kinds[k].start_count > 0)
            .collect();
        let mut main = None;
        for k in starts {
            for _ in 0..self.building_kinds[k].start_count {
                let b = self.add_building(k, id, sx, sy, true);
                main.get_or_insert(b);
            }
        }
        let center = main.and_then(|b| self.building(b)).map(|b| self.building_center(b)).unwrap_or(Pos::tile_center(sx, sy));
        let main_index = main.and_then(|b| self.building_index(b));
        for k in 0..self.units.len() {
            if self.units[k].faction != fi {
                continue;
            }
            for _ in 0..self.units[k].start_count {
                let center = main_index.map_or(center, |bi| self.way_out(bi, k, (!self.units[k].gather.is_empty()).then_some(Resource::Matter)));
                let id_u = self.world.spawn(k, id, center);
                self.player_mut(id).supply_used2 += self.units[k].supply2;
                if !self.units[k].gather.is_empty() {
                    self.jobs.insert(id_u, Resource::Matter);
                    self.tasks.insert(id_u, Task::Idle);
                }
            }
        }
    }

    pub fn building(&self, id: u32) -> Option<&Building> {
        self.buildings.binary_search_by_key(&id, |b| b.id).ok().map(|i| &self.buildings[i])
    }

    pub(crate) fn building_index(&self, id: u32) -> Option<usize> {
        self.buildings.binary_search_by_key(&id, |b| b.id).ok()
    }

    pub fn building_center(&self, b: &Building) -> Pos {
        let k = &self.building_kinds[b.kind];
        Pos::new(b.x * TILE + k.w * TILE / 2, b.y * TILE + k.h * TILE / 2)
    }

    /// Puts a building down, finished or just started. For setting up tests and
    /// scenarios; in a match, workers put buildings down.
    pub fn add_building(&mut self, kind: usize, owner: u8, x: i32, y: i32, complete: bool) -> u32 {
        let k = &self.building_kinds[kind];
        let (w, h, hp, build_ticks) = (k.w, k.h, k.hp, k.build_ticks);
        let node = k.on_node.and_then(|_| find_index(&self.nodes, |n| n.rect.0 == x && n.rect.1 == y));
        let id = self.next_building;
        self.next_building += 1;
        self.buildings.push(Building {
            id,
            kind,
            owner,
            x,
            y,
            hp: if complete { hp } else { hp / 10 },
            complete,
            build_ticks_left: if complete { 0 } else { build_ticks },
            builder: None,
            needs_builder: false,
            queue: Vec::new(),
            active: Vec::new(),
            node,
            inside: None,
            cooldowns: vec![0; self.building_combat[kind].attacks.len()],
            target: None,
        });
        if let Some(n) = node {
            self.nodes[n].building = Some(id);
        }
        self.world.set_blocked(x, y, w, h, true);
        id
    }

    /// Whether a building of this kind can go with its top-left at (x, y).
    pub fn can_place(&self, owner: u8, kind: usize, x: i32, y: i32) -> bool {
        let k = &self.building_kinds[kind];
        let map = &self.world.map;
        if x < 0 || y < 0 || x + k.w > map.width() as i32 || y + k.h > map.height() as i32 {
            return false;
        }
        if let Some(r) = k.on_node {
            // Exactly over a free node of the right resource.
            return self.nodes.iter().any(|n| n.resource == r && n.rect == (x, y, k.w, k.h) && n.building.is_none());
        }
        for ty in y..y + k.h {
            for tx in x..x + k.w {
                let t = map.tile(tx as usize, ty as usize);
                let ground = matches!(t, Tile::Low | Tile::High | Tile::Base | Tile::Start(_));
                let ok = match k.placement {
                    Placement::Land => ground,
                    Placement::Coast => ground,
                    Placement::Water => t == Tile::Water,
                };
                if !ok || self.world.is_blocked(tx, ty) {
                    return false;
                }
            }
        }
        // No enemy ground units in the way.
        let (x0, y0, x1, y1) = (x * TILE, y * TILE, (x + k.w) * TILE, (y + k.h) * TILE);
        !self.world.units.iter().any(|u| {
            u.owner != owner && !u.hidden && !self.world.kinds[u.kind].flies() && u.pos.x >= x0 && u.pos.x < x1 && u.pos.y >= y0 && u.pos.y < y1
        })
    }

    pub(crate) fn has_buildings(&self, owner: u8, kinds: &[usize]) -> Result<(), Refusal> {
        for &k in kinds {
            if !self.buildings.iter().any(|b| b.owner == owner && b.complete && self.building_kinds[b.kind].counts_as.contains(&k)) {
                return Err(Refusal::Missing(self.building_kinds[k].name.clone()));
            }
        }
        Ok(())
    }

    /// How many orders a building can hold in all: its slots, plus the waiting room.
    pub fn queue_limit(&self, b: &Building) -> usize {
        self.building_kinds[b.kind].slots as usize + QUEUE_WAITING
    }

    /// Queues a unit at a building. Its cost is paid now; supply is taken when it
    /// starts.
    pub fn queue_train(&mut self, building: u32, kind: usize, gather: Option<Resource>) -> Result<(), Refusal> {
        let cost = self.check_train(building, kind)?;
        let bi = self.building_index(building).unwrap();
        let owner = self.buildings[bi].owner;
        self.player_mut(owner).pay(cost);
        // A worker that can gather both is told which; one that gathers one needs no choice.
        let gather = match self.units[kind].gather.len() {
            0 => None,
            1 => Some(self.units[kind].gather[0].resource),
            _ => Some(gather.unwrap_or(Resource::Matter)),
        };
        self.buildings[bi].queue.push(Job::Train { kind, gather });
        Ok(())
    }

    /// Whether a building can queue a unit now, and what it costs: everything
    /// `queue_train` checks, without doing it. (For buttons.)
    pub fn check_train(&self, building: u32, kind: usize) -> Result<Cost, Refusal> {
        let bi = self.building_index(building).ok_or(Refusal::NotYours)?;
        let b = &self.buildings[bi];
        if !b.complete {
            return Err(Refusal::NotBuiltYet);
        }
        if !self.building_kinds[b.kind].trains.contains(&kind) {
            return Err(Refusal::CantTrainThat);
        }
        if b.queue.len() + b.active.len() >= self.queue_limit(b) {
            return Err(Refusal::QueueFull);
        }
        self.has_buildings(b.owner, &self.units[kind].requires)?;
        let cost = self.units[kind].cost;
        if !self.can_spend(b.owner, cost) {
            return Err(Refusal::CantAfford);
        }
        Ok(cost)
    }

    /// Whether a building can queue the next level of a research now: its index,
    /// level and cost. (For buttons, and `queue_research`.)
    pub fn check_research(&self, building: u32, research_id: &str) -> Result<(usize, u32, Cost), Refusal> {
        let bi = self.building_index(building).ok_or(Refusal::NotYours)?;
        let b = &self.buildings[bi];
        let owner = b.owner;
        if !b.complete {
            return Err(Refusal::NotBuiltYet);
        }
        let k = &self.building_kinds[b.kind];
        let index = find_index(&k.research, |r| r.id == research_id).ok_or(Refusal::CantResearchThat)?;
        let r = k.research[index].clone();
        let done = self.player(owner).research.get(research_id).copied().unwrap_or(0);
        // (Queued anywhere: a building upgraded from this one shares its research.)
        let queued = self
            .buildings
            .iter()
            .filter(|b| b.owner == owner)
            .flat_map(|b| b.queue.iter().chain(b.active.iter().map(|a| &a.job)).map(move |j| (b.kind, j)))
            .filter(|(bk, j)| matches!(j, Job::Research { index: i, .. } if self.building_kinds[*bk].research[*i].id == research_id))
            .count() as u32;
        let level = done + queued + 1;
        if level > r.levels {
            return Err(Refusal::Researched);
        }
        if b.queue.len() + b.active.len() >= self.queue_limit(b) {
            return Err(Refusal::QueueFull);
        }
        self.has_buildings(owner, &r.requires)?;
        let cost = Cost {
            matter: r.cost.matter + r.cost_per_level.matter * (level - 1),
            energy: r.cost.energy + r.cost_per_level.energy * (level - 1),
        };
        if !self.can_spend(owner, cost) {
            return Err(Refusal::CantAfford);
        }
        Ok((index, level, cost))
    }

    /// The next level of a research at a building, if it can be queued.
    pub fn queue_research(&mut self, building: u32, research_id: &str) -> Result<(), Refusal> {
        let (index, level, cost) = self.check_research(building, research_id)?;
        let bi = self.building_index(building).unwrap();
        let owner = self.buildings[bi].owner;
        self.player_mut(owner).pay(cost);
        self.buildings[bi].queue.push(Job::Research { index, level });
        Ok(())
    }

    /// Whether a building can start becoming another now, and what it costs:
    /// what the new building costs. (For buttons, and `queue_upgrade`.)
    pub fn check_upgrade(&self, building: u32, into: usize) -> Result<Cost, Refusal> {
        let bi = self.building_index(building).ok_or(Refusal::NotYours)?;
        let b = &self.buildings[bi];
        if !b.complete {
            return Err(Refusal::NotBuiltYet);
        }
        if !self.building_kinds[b.kind].upgrades.contains(&into) {
            return Err(Refusal::CantUpgradeThat);
        }
        if b.queue.iter().chain(b.active.iter().map(|a| &a.job)).any(|j| matches!(j, Job::Upgrade { .. })) {
            return Err(Refusal::Upgrading);
        }
        if b.queue.len() + b.active.len() >= self.queue_limit(b) {
            return Err(Refusal::QueueFull);
        }
        self.has_buildings(b.owner, &self.building_kinds[into].requires)?;
        let cost = self.building_kinds[into].cost;
        if !self.can_spend(b.owner, cost) {
            return Err(Refusal::CantAfford);
        }
        Ok(cost)
    }

    /// How long a job takes at a building of this kind, in ticks, and what it's
    /// called: the unit, the research, or "Upgrade to" the building.
    pub fn job_ticks(&self, building_kind: usize, job: &Job) -> u32 {
        match job {
            Job::Train { kind, .. } => self.units[*kind].build_ticks,
            Job::Research { index, .. } => self.building_kinds[building_kind].research[*index].ticks,
            Job::Upgrade { into } => self.building_kinds[*into].build_ticks.max(1),
        }
    }

    pub fn job_name(&self, building_kind: usize, job: &Job) -> String {
        match job {
            Job::Train { kind, .. } => self.world.kinds[*kind].name.clone(),
            Job::Research { index, .. } => self.building_kinds[building_kind].research[*index].name.clone(),
            Job::Upgrade { into } => format!("Upgrade to {}", self.building_kinds[*into].name),
        }
    }

    /// Queues a building's upgrade into another, if it can be. It's paid now.
    pub fn queue_upgrade(&mut self, building: u32, into: usize) -> Result<(), Refusal> {
        let cost = self.check_upgrade(building, into)?;
        let bi = self.building_index(building).unwrap();
        let owner = self.buildings[bi].owner;
        self.player_mut(owner).pay(cost);
        self.buildings[bi].queue.push(Job::Upgrade { into });
        Ok(())
    }

    /// A building becomes another kind where it stands: its health keeps its
    /// share, and what's queued carries over.
    fn finish_upgrade(&mut self, bi: usize, into: usize) {
        let from = self.buildings[bi].kind;
        let (old_hp, new_hp) = (self.building_kinds[from].hp.max(1), self.building_kinds[into].hp);
        let attacks = self.building_combat[into].attacks.len();
        let old_research: Vec<String> = self.building_kinds[from].research.iter().map(|r| r.id.clone()).collect();
        let new_research: Vec<String> = self.building_kinds[into].research.iter().map(|r| r.id.clone()).collect();
        let b = &mut self.buildings[bi];
        b.kind = into;
        b.hp = (b.hp as i128 * new_hp as i128 / old_hp as i128) as i64;
        b.cooldowns = vec![0; attacks];
        for j in b.queue.iter_mut().chain(b.active.iter_mut().map(|a| &mut a.job)) {
            if let Job::Research { index, .. } = j
                && let Some(n) = new_research.iter().position(|id| *id == old_research[*index])
            {
                *index = n;
            }
        }
    }

    /// Money promised to buildings whose workers are on their way: it's paid when
    /// the building is put down.
    pub fn promised(&self, owner: u8) -> Cost {
        let mut r = Cost::default();
        for (id, t) in &self.tasks {
            if let Task::Build { kind, .. } = t
                && self.world.unit(*id).is_some_and(|u| u.owner == owner)
            {
                r.matter += self.building_kinds[*kind].cost.matter;
                r.energy += self.building_kinds[*kind].cost.energy;
            }
        }
        r
    }

    /// Whether a player can spend this and still have what's promised to
    /// buildings their workers are on the way to start: training, research,
    /// upgrades and new buildings all leave that alone (Henry, 2026-12-09),
    /// as the screen shows it spent.
    pub fn can_spend(&self, owner: u8, c: Cost) -> bool {
        let p = self.promised(owner);
        self.player(owner).can_afford(Cost { matter: c.matter + p.matter, energy: c.energy + p.energy })
    }

    /// What a player has to spend: their matter and energy less what's
    /// promised to buildings their workers are on the way to start. It's what
    /// the screen shows as their matter and energy (Henry, 2026-12-09: "we
    /// should just display the total-promised as the matter value").
    pub fn spendable(&self, owner: u8) -> (u64, u64) {
        let p = self.player(owner);
        let promised = self.promised(owner);
        (p.matter().saturating_sub(promised.matter as u64), p.energy().saturating_sub(promised.energy as u64))
    }

    /// Whether a player could order a building now, anywhere: its prerequisites,
    /// a worker to build it, and the money on top of what's promised. (For buttons.)
    pub fn check_build(&self, owner: u8, kind: usize) -> Result<Cost, Refusal> {
        if self.building_kinds[kind].faction != self.player(owner).faction {
            return Err(Refusal::NotYours);
        }
        self.has_buildings(owner, &self.building_kinds[kind].requires)?;
        let builder = self.world.units.iter().any(|u| {
            u.owner == owner && !u.hidden && self.units[u.kind].build.as_ref().is_some_and(|(_, ks)| ks.contains(&kind))
        });
        if !builder {
            return Err(Refusal::NoBuilder);
        }
        let cost = self.building_kinds[kind].cost;
        let p = self.promised(owner);
        if !self.player(owner).can_afford(Cost { matter: cost.matter + p.matter, energy: cost.energy + p.energy }) {
            return Err(Refusal::CantAfford);
        }
        Ok(cost)
    }

    /// Sends a worker to put up a building: the nearest worker that can build it,
    /// preferring one gathering matter. The cost is paid when it starts.
    pub fn order_build(&mut self, owner: u8, kind: usize, x: i32, y: i32) -> Result<u32, Refusal> {
        if self.building_kinds[kind].faction != self.player(owner).faction {
            return Err(Refusal::NotYours);
        }
        self.has_buildings(owner, &self.building_kinds[kind].requires.clone())?;
        if !self.can_place(owner, kind, x, y) {
            return Err(Refusal::BadSpot);
        }
        let site = Pos::tile_center(x, y);
        let mut best: Option<(i64, u32)> = None;
        for u in &self.world.units {
            if u.owner != owner || u.hidden {
                continue;
            }
            let Some((_, kinds)) = &self.units[u.kind].build else { continue };
            if !kinds.contains(&kind) {
                continue;
            }
            let busy = match self.tasks.get(&u.id) {
                Some(Task::Build { .. }) | Some(Task::Constructing { .. }) | Some(Task::Resume { .. }) => continue,
                Some(Task::Gather { resource: Resource::Energy, .. }) => 1,
                Some(Task::Gather { phase: GatherPhase::ToDropoff { .. }, .. }) => 1,
                // One that's been ordered off its work (sent to look at the
                // enemy, to fight, out of the way) is the last to be taken:
                // whoever sent it wants it where it's going.
                None if self.jobs.contains_key(&u.id) => 2,
                _ => 0,
            };
            let score = busy * 1_000_000_000 + u.pos.dist(site);
            if best.is_none_or(|(s, _)| score < s) {
                best = Some((score, u.id));
            }
        }
        let (_, worker) = best.ok_or(Refusal::NoBuilder)?;
        self.leave_gathering(worker);
        self.tasks.insert(worker, Task::Build { kind, x, y, waited: 0 });
        Ok(worker)
    }

    /// Changes which resource a worker gathers.
    pub fn set_job(&mut self, unit: u32, resource: Resource) {
        if let Some(job) = self.jobs.get_mut(&unit) {
            *job = resource;
            if matches!(self.tasks.get(&unit), Some(Task::Gather { .. })) {
                self.leave_gathering(unit);
                self.tasks.insert(unit, Task::Idle);
            }
        }
    }

    pub fn update_supply_caps(&mut self) {
        let max2 = (self.rules.max_supply * 2.0).round() as u32;
        for p in self.players.iter_mut() {
            p.supply_cap2 = 0;
        }
        for b in &self.buildings {
            if b.complete {
                self.players[b.owner as usize - 1].supply_cap2 += self.building_kinds[b.kind].supply_provided2;
            }
        }
        for u in &self.world.units {
            self.players[u.owner as usize - 1].supply_cap2 += self.units[u.kind].supply_provided2;
        }
        for p in self.players.iter_mut() {
            p.supply_cap2 = p.supply_cap2.min(max2);
        }
    }

    /// Advances the match one tick.
    pub fn step(&mut self) {
        self.step_buildings();
        self.update_supply_caps();
        self.step_workers();
        self.step_combat();
        self.world.step();
    }

    fn step_buildings(&mut self) {
        for bi in 0..self.buildings.len() {
            let owner = self.buildings[bi].owner;
            let kind = self.buildings[bi].kind;
            if !self.buildings[bi].complete {
                // A building whose worker stays only grows while the worker is there.
                let id = self.buildings[bi].id;
                if let Some(w) = self.buildings[bi].builder
                    && (self.world.unit(w).is_none() || self.tasks.get(&w) != Some(&Task::Constructing { building: id }))
                {
                    self.buildings[bi].builder = None;
                }
                if self.buildings[bi].needs_builder && self.buildings[bi].builder.is_none() {
                    // Left unfinished: once a second, look for a worker to carry on.
                    if (self.world.tick + id as u64).is_multiple_of(TICKS_PER_SECOND as u64) {
                        self.send_to_resume(bi);
                    }
                    continue;
                }
                let k = &self.building_kinds[kind];
                let b = &mut self.buildings[bi];
                b.build_ticks_left = b.build_ticks_left.saturating_sub(1);
                b.hp = (b.hp + k.hp * 9 / 10 / k.build_ticks as i64).min(k.hp);
                if b.build_ticks_left == 0 {
                    b.complete = true;
                    b.hp = k.hp;
                    if let Some(w) = b.builder.take() {
                        self.tasks.insert(w, Task::Idle);
                    }
                }
                continue;
            }
            // Start what's queued, while there's room. A job that's waiting for
            // supply doesn't hold up the ones behind it (an Overlord behind a Drone).
            let slots = self.building_kinds[kind].slots as usize;
            let mut qi = 0;
            while qi < self.buildings[bi].queue.len() {
                let b = &self.buildings[bi];
                let job = b.queue[qi].clone();
                let researching = b.active.iter().any(|a| !matches!(a.job, Job::Train { .. }));
                let training = b.active.iter().filter(|a| matches!(a.job, Job::Train { .. })).count();
                let room = match job {
                    Job::Train { .. } => training < slots && !researching,
                    Job::Research { .. } | Job::Upgrade { .. } => b.active.is_empty(),
                };
                if !room {
                    break;
                }
                let t = match &job {
                    Job::Research { .. } | Job::Upgrade { .. } => self.job_ticks(kind, &job),
                    Job::Train { kind: uk, .. } => {
                        let s2 = self.units[*uk].supply2;
                        let p = self.player(owner);
                        if p.supply_used2 + s2 > p.supply_cap2 {
                            self.player_mut(owner).supply_blocked_ticks += 1;
                            qi += 1;
                            continue;
                        }
                        self.player_mut(owner).supply_used2 += s2;
                        self.units[*uk].build_ticks
                    }
                };
                let b = &mut self.buildings[bi];
                b.queue.remove(qi);
                b.active.push(Active { job, ticks_left: t });
            }
            // Progress.
            let mut finished = Vec::new();
            for a in self.buildings[bi].active.iter_mut() {
                a.ticks_left = a.ticks_left.saturating_sub(1);
                if a.ticks_left == 0 {
                    finished.push(a.job.clone());
                }
            }
            self.buildings[bi].active.retain(|a| a.ticks_left > 0);
            for job in finished {
                match job {
                    Job::Train { kind: uk, gather } => {
                        let center = self.way_out(bi, uk, gather);
                        let uid = self.world.spawn(uk, owner, center);
                        if let Some(r) = gather {
                            self.jobs.insert(uid, r);
                            self.tasks.insert(uid, Task::Idle);
                        }
                    }
                    Job::Research { index, level } => {
                        let id = self.building_kinds[kind].research[index].id.clone();
                        self.player_mut(owner).research.insert(id, level);
                    }
                    Job::Upgrade { into } => self.finish_upgrade(bi, into),
                }
            }
        }
    }

    /// Releases whatever a worker holds at a node or building.
    pub(crate) fn leave_gathering(&mut self, unit: u32) {
        if let Some(Task::Gather { node: Some(n), phase, .. }) = self.tasks.get(&unit).cloned() {
            let node = &mut self.nodes[n];
            node.assigned = node.assigned.saturating_sub(1);
            if node.occupant == Some(unit) {
                node.occupant = None;
            }
            if phase == GatherPhase::Harvesting {
                node.harvesters = node.harvesters.saturating_sub(1);
            }
            if let Some(b) = node.building
                && let Some(bi) = self.building_index(b)
                && self.buildings[bi].inside == Some(unit)
            {
                self.buildings[bi].inside = None;
                if let Some(u) = self.world.unit_mut(unit) {
                    u.hidden = false;
                }
            }
        }
    }

    fn step_workers(&mut self) {
        let ids: Vec<u32> = self.tasks.keys().copied().collect();
        for id in ids {
            if self.world.unit(id).is_none() {
                self.leave_gathering(id);
                self.tasks.remove(&id);
                self.jobs.remove(&id);
                continue;
            }
            let task = self.tasks[&id].clone();
            match task {
                Task::Idle => {
                    if let Some(&r) = self.jobs.get(&id) {
                        self.tasks.insert(id, Task::Gather { resource: r, node: None, phase: GatherPhase::ToNode { waited: 0 } });
                    }
                }
                Task::Gather { resource, node, phase } => self.step_gather(id, resource, node, phase),
                Task::Build { kind, x, y, waited } => self.step_build(id, kind, x, y, waited),
                Task::Constructing { building } => {
                    if self.building(building).is_none_or(|b| b.complete) {
                        self.tasks.insert(id, Task::Idle);
                    }
                }
                Task::Resume { building, waited } => self.step_resume(id, building, waited),
            }
        }
    }

    /// Sends the nearest worker that's at work to carry on an unfinished building
    /// that has lost its worker, unless one's already coming or there are enemies
    /// in sight around it.
    fn send_to_resume(&mut self, bi: usize) {
        let (id, owner, kind) = (self.buildings[bi].id, self.buildings[bi].owner, self.buildings[bi].kind);
        if self.tasks.values().any(|t| matches!(t, Task::Resume { building, .. } if *building == id)) {
            return;
        }
        let site = self.building_center(&self.buildings[bi]);
        let danger = self.world.units.iter().any(|u| {
            u.owner != owner && u.pos.dist(site) < 8 * TILE as i64 && !self.combat_kinds[u.kind].attacks.is_empty() && self.can_see(owner, crate::combat::Target::Unit(u.id))
        });
        if danger {
            return;
        }
        let worker = self
            .world
            .units
            .iter()
            .filter(|u| u.owner == owner && !u.hidden && self.units[u.kind].build.as_ref().is_some_and(|(_, ks)| ks.contains(&kind)))
            .filter(|u| matches!(self.tasks.get(&u.id), Some(Task::Idle) | Some(Task::Gather { .. })))
            .min_by_key(|u| (u.pos.dist(site), u.id))
            .map(|u| u.id);
        if let Some(w) = worker {
            self.leave_gathering(w);
            self.tasks.insert(w, Task::Resume { building: id, waited: 0 });
        }
    }

    fn step_resume(&mut self, id: u32, building: u32, waited: u32) {
        let Some(bi) = self.building_index(building) else {
            self.tasks.insert(id, Task::Idle);
            return;
        };
        let b = &self.buildings[bi];
        if b.complete || b.builder.is_some() || waited > 60 * TICKS_PER_SECOND {
            self.tasks.insert(id, Task::Idle);
            return;
        }
        let k = &self.building_kinds[b.kind];
        let rect = (b.x * TILE, b.y * TILE, k.w * TILE, k.h * TILE);
        let u = self.world.unit(id).unwrap();
        let r = self.world.kinds[u.kind].radius as i64;
        if dist_to_rect(u.pos, rect) > reach(r) {
            if !u.is_moving() || waited == 0 {
                let p = approach_point(u.pos, rect, r);
                self.world.order_move(&[id], p);
            }
            self.tasks.insert(id, Task::Resume { building, waited: waited + 1 });
            return;
        }
        self.world.order_stop(&[id]);
        self.buildings[bi].builder = Some(id);
        self.tasks.insert(id, Task::Constructing { building });
    }

    fn step_build(&mut self, id: u32, kind: usize, x: i32, y: i32, waited: u32) {
        let k = &self.building_kinds[kind];
        let rect = (x * TILE, y * TILE, k.w * TILE, k.h * TILE);
        let u = self.world.unit(id).unwrap();
        let owner = u.owner;
        let r = self.world.kinds[u.kind].radius as i64;
        if dist_to_rect(u.pos, rect) > reach(r) {
            if !u.is_moving() || waited == 0 {
                let p = approach_point(u.pos, rect, r);
                self.world.order_move(&[id], p);
            }
            self.tasks.insert(id, Task::Build { kind, x, y, waited: waited + 1 });
            if waited > 60 * TICKS_PER_SECOND {
                self.tasks.insert(id, Task::Idle);
            }
            return;
        }
        self.world.order_stop(&[id]);
        let cost = self.building_kinds[kind].cost;
        if !self.can_place(owner, kind, x, y) {
            self.tasks.insert(id, Task::Idle);
            return;
        }
        if !self.player(owner).can_afford(cost) {
            // Wait for the money, up to a while.
            self.tasks.insert(id, Task::Build { kind, x, y, waited: waited + 1 });
            if waited > 30 * TICKS_PER_SECOND {
                self.tasks.insert(id, Task::Idle);
            }
            return;
        }
        self.player_mut(owner).pay(cost);
        let b = self.add_building(kind, owner, x, y, false);
        let ukind = self.world.unit(id).unwrap().kind;
        match self.units[ukind].build.as_ref().map(|b| b.0) {
            Some(BuildMode::UsedUp) => {
                let s2 = self.units[ukind].supply2;
                self.player_mut(owner).supply_used2 -= s2;
                self.tasks.remove(&id);
                self.jobs.remove(&id);
                self.world.despawn(id);
            }
            Some(BuildMode::Stays) => {
                let bi = self.building_index(b).unwrap();
                self.buildings[bi].builder = Some(id);
                self.buildings[bi].needs_builder = true;
                self.tasks.insert(id, Task::Constructing { building: b });
            }
            _ => {
                self.tasks.insert(id, Task::Idle);
            }
        }
    }

    /// Where a unit made in a building comes out: the open tile beside the
    /// building that's nearest where it's headed. A worker with a job is headed
    /// for the nearest of that resource; anything else, for the middle of the
    /// map. (They all came out on the east side once, whichever side their work
    /// was: a main building with its matter to the west gathered a twentieth
    /// less in its first minute than one with it to the east.)
    ///
    /// Of two patches as near the building, it's headed for the one nearer the
    /// middle of the map, and of two tiles as near where it's headed, it takes
    /// the one nearer the middle. So on a map whose two sides are each other's
    /// image, turned half way round or mirrored, a unit of one side comes out
    /// where its twin on the other side does. (The first of the two as the map
    /// lists them was the northern one for both sides: on a map turned half way
    /// round, one side's first workers started a tile off their twins' place.)
    fn way_out(&self, bi: usize, kind: usize, gather: Option<Resource>) -> Pos {
        let b = &self.buildings[bi];
        let k = &self.building_kinds[b.kind];
        let center = self.building_center(b);
        let layer = &self.world.layers[self.world.kinds[kind].layer];
        let map = &self.world.map;
        let middle = Pos::new(map.width() as i32 * TILE / 2, map.height() as i32 * TILE / 2);
        let toward = gather
            .and_then(|r| {
                self.nodes
                    .iter()
                    .filter(|n| n.resource == r && n.remaining_milli > 0)
                    .map(|n| Pos::new(n.rect.0 * TILE + n.rect.2 * TILE / 2, n.rect.1 * TILE + n.rect.3 * TILE / 2))
                    .min_by_key(|c| (c.dist(center), c.dist(middle)))
            })
            .unwrap_or(middle);
        let mut best: Option<((i64, i64), Pos)> = None;
        for ty in b.y - 1..=b.y + k.h {
            for tx in b.x - 1..=b.x + k.w {
                let beside = tx < b.x || tx >= b.x + k.w || ty < b.y || ty >= b.y + k.h;
                if beside && layer.open(tx, ty) {
                    let p = Pos::tile_center(tx, ty);
                    let d = (p.dist(toward), p.dist(middle));
                    if best.is_none_or(|(bd, _)| d < bd) {
                        best = Some((d, p));
                    }
                }
            }
        }
        best.map_or(center, |(_, p)| p)
    }

    /// The best node (index) for a worker to gather a resource from, if any.
    fn pick_node(&self, id: u32, spec: &GatherSpec) -> Option<usize> {
        let u = self.world.unit(id)?;
        let owner = u.owner;
        let layer = &self.world.layers[self.world.kinds[u.kind].layer];
        let dropoffs: Vec<Pos> = self
            .buildings
            .iter()
            .filter(|b| b.owner == owner && b.complete && self.building_kinds[b.kind].dropoff.contains(&spec.resource))
            .map(|b| self.building_center(b))
            .collect();
        let cap = if spec.sharing == Sharing::OnePerNode { 2 } else { spec.max_per_node };
        let mut best: Option<(u32, i64, usize)> = None;
        for (ni, n) in self.nodes.iter().enumerate() {
            if n.resource != spec.resource || n.remaining_milli == 0 {
                continue;
            }
            if let Some(at) = spec.at {
                // Gathered at a building on the node: it must be this player's and finished.
                let Some(b) = n.building.and_then(|b| self.building(b)) else { continue };
                if b.owner != owner || !b.complete || b.kind != at {
                    continue;
                }
            }
            // Reachable: an open tile next to it.
            let (x, y, w, h) = n.rect;
            let reachable = (x - 1..=x + w).any(|tx| (y - 1..=y + h).any(|ty| layer.open(tx, ty)));
            if !reachable {
                continue;
            }
            let c = Pos::new(x * TILE + w * TILE / 2, y * TILE + h * TILE / 2);
            // Carry-it-back workers want nodes near a dropoff; instant ones, near themselves.
            let d = if spec.deposit == Deposit::CarryBack {
                dropoffs.iter().map(|p| p.dist(c)).min().unwrap_or(i64::MAX / 4) + u.pos.dist(c) / 4
            } else {
                u.pos.dist(c)
            };
            let full = (n.assigned >= cap) as u32;
            if best.is_none_or(|(bf, bd, _)| (full, d) < (bf, bd)) {
                best = Some((full, d, ni));
            }
        }
        best.map(|(_, _, ni)| ni)
    }

    fn step_gather(&mut self, id: u32, resource: Resource, node: Option<usize>, phase: GatherPhase) {
        let ukind = self.world.unit(id).unwrap().kind;
        let Some(spec) = self.units[ukind].gather.iter().find(|g| g.resource == resource).cloned() else {
            self.tasks.insert(id, Task::Idle);
            self.jobs.remove(&id);
            return;
        };
        // Pick a node if there isn't one, or it ran dry.
        let node = match node {
            Some(n) if self.nodes[n].remaining_milli > 0 => n,
            // A load still goes home from a node that has just run dry.
            Some(n) if matches!(phase, GatherPhase::ToDropoff { .. }) => n,
            // The node ran dry under a worker gathering it: let go, and choose again.
            Some(_) if matches!(phase, GatherPhase::Working { .. } | GatherPhase::Harvesting) => {
                self.leave_gathering(id);
                self.tasks.insert(id, Task::Idle);
                return;
            }
            _ => {
                if let Some(old) = node {
                    self.nodes[old].assigned = self.nodes[old].assigned.saturating_sub(1);
                }
                let picked = self.pick_node(id, &spec).or_else(|| {
                    // No energy to be had yet: gather matter meanwhile.
                    let m = self.units[ukind].gather.iter().find(|g| g.resource == Resource::Matter)?.clone();
                    if resource == Resource::Matter { None } else { self.pick_node(id, &m) }
                });
                let Some(n) = picked else {
                    self.tasks.insert(id, Task::Gather { resource, node: None, phase: GatherPhase::ToNode { waited: 0 } });
                    return;
                };
                // Head there from the next tick. If it's matter standing in for energy,
                // the worker checks for energy again after each load.
                self.nodes[n].assigned += 1;
                self.tasks.insert(id, Task::Gather { resource: self.nodes[n].resource, node: Some(n), phase: GatherPhase::ToNode { waited: 0 } });
                return;
            }
        };
        let spec = if self.nodes[node].resource == resource {
            spec
        } else {
            self.units[ukind].gather.iter().find(|g| g.resource == self.nodes[node].resource).cloned().unwrap()
        };
        let owner = self.world.unit(id).unwrap().owner;
        let n = self.nodes[node].clone();
        let (nx, ny, nw, nh) = n.rect;
        let rect = (nx * TILE, ny * TILE, nw * TILE, nh * TILE);
        let r = self.world.kinds[ukind].radius as i64;
        let pos = self.world.unit(id).unwrap().pos;
        let set = |g: &mut Game, phase: GatherPhase| {
            g.tasks.insert(id, Task::Gather { resource: g.nodes[node].resource, node: Some(node), phase });
        };
        match phase {
            GatherPhase::ToNode { waited } => {
                if dist_to_rect(pos, rect) > reach(r) {
                    if waited > 10 * TICKS_PER_SECOND {
                        // Can't get there: pick again.
                        self.nodes[node].assigned = self.nodes[node].assigned.saturating_sub(1);
                        self.tasks.insert(id, Task::Gather { resource, node: None, phase: GatherPhase::ToNode { waited: 0 } });
                        return;
                    }
                    let u = self.world.unit(id).unwrap();
                    if !u.is_moving() {
                        self.world.order_move(&[id], approach_point(pos, rect, r));
                    }
                    set(self, GatherPhase::ToNode { waited: waited + 1 });
                    return;
                }
                match spec.deposit {
                    Deposit::Instant => {
                        if n.harvesters < spec.max_per_node {
                            self.world.order_stop(&[id]);
                            self.nodes[node].harvesters += 1;
                            set(self, GatherPhase::Harvesting);
                        } else {
                            self.try_other_node(id, node, waited, resource);
                        }
                    }
                    Deposit::CarryBack => {
                        let inside_building = spec.at.is_some();
                        let free = if inside_building {
                            n.building.and_then(|b| self.building(b)).is_some_and(|b| b.inside.is_none())
                        } else {
                            n.occupant.is_none() || n.occupant == Some(id)
                        };
                        if free {
                            self.world.order_stop(&[id]);
                            if inside_building {
                                let bi = self.building_index(n.building.unwrap()).unwrap();
                                self.buildings[bi].inside = Some(id);
                                self.world.unit_mut(id).unwrap().hidden = true;
                            } else {
                                self.nodes[node].occupant = Some(id);
                            }
                            set(self, GatherPhase::Working { ticks_left: spec.ticks });
                        } else {
                            self.try_other_node(id, node, waited, resource);
                        }
                    }
                }
            }
            GatherPhase::Working { ticks_left } => {
                if ticks_left > 1 {
                    set(self, GatherPhase::Working { ticks_left: ticks_left - 1 });
                    return;
                }
                let take = spec.amount_milli.min(self.nodes[node].remaining_milli);
                self.nodes[node].remaining_milli -= take;
                if self.nodes[node].occupant == Some(id) {
                    self.nodes[node].occupant = None;
                }
                if let Some(b) = n.building
                    && let Some(bi) = self.building_index(b)
                    && self.buildings[bi].inside == Some(id)
                {
                    self.buildings[bi].inside = None;
                    let u = self.world.unit_mut(id).unwrap();
                    u.hidden = false;
                }
                set(self, GatherPhase::ToDropoff { carrying_milli: take });
            }
            GatherPhase::ToDropoff { carrying_milli } => {
                let Some(drop) = self.nearest_dropoff(owner, pos, self.nodes[node].resource) else {
                    set(self, GatherPhase::ToDropoff { carrying_milli });
                    return;
                };
                let b = self.building(drop).unwrap();
                let k = &self.building_kinds[b.kind];
                let brect = (b.x * TILE, b.y * TILE, k.w * TILE, k.h * TILE);
                if dist_to_rect(pos, brect) > reach(r) {
                    if !self.world.unit(id).unwrap().is_moving() {
                        self.world.order_move(&[id], approach_point(pos, brect, r));
                    }
                    return;
                }
                self.world.order_stop(&[id]);
                let p = self.player_mut(owner);
                match n.resource {
                    Resource::Matter => {
                        p.matter_milli += carrying_milli;
                        p.gathered_matter_milli += carrying_milli;
                    }
                    Resource::Energy => {
                        p.energy_milli += carrying_milli;
                        p.gathered_energy_milli += carrying_milli;
                    }
                }
                // A worker filling in on matter goes back to check for energy.
                if n.resource != resource || self.jobs.get(&id) != Some(&n.resource) {
                    self.leave_gathering(id);
                    self.tasks.insert(id, Task::Idle);
                    return;
                }
                set(self, GatherPhase::ToNode { waited: 0 });
            }
            GatherPhase::Harvesting => {
                // Pushed away from the node by other units: walk back first.
                if dist_to_rect(pos, rect) > reach(r) + PUSHED {
                    self.nodes[node].harvesters = self.nodes[node].harvesters.saturating_sub(1);
                    set(self, GatherPhase::ToNode { waited: 0 });
                    return;
                }
                let take = spec.rate_milli_per_tick.min(self.nodes[node].remaining_milli);
                self.nodes[node].remaining_milli -= take;
                let p = self.player_mut(owner);
                match n.resource {
                    Resource::Matter => {
                        p.matter_milli += take;
                        p.gathered_matter_milli += take;
                    }
                    Resource::Energy => {
                        p.energy_milli += take;
                        p.gathered_energy_milli += take;
                    }
                }
                // Stop when it runs dry; a worker filling in on matter checks for its
                // own job every two seconds.
                let recheck = self.jobs.get(&id) != Some(&n.resource) && (self.world.tick + id as u64).is_multiple_of(2 * TICKS_PER_SECOND as u64);
                if self.nodes[node].remaining_milli == 0 || recheck {
                    self.leave_gathering(id);
                    self.tasks.insert(id, Task::Idle);
                }
            }
        }
    }

    /// When a worker's node is busy: wait a little, then try another.
    fn try_other_node(&mut self, id: u32, node: usize, waited: u32, resource: Resource) {
        self.world.order_stop(&[id]);
        if waited > TICKS_PER_SECOND {
            self.nodes[node].assigned = self.nodes[node].assigned.saturating_sub(1);
            self.tasks.insert(id, Task::Gather { resource, node: None, phase: GatherPhase::ToNode { waited: 0 } });
        } else {
            self.tasks.insert(id, Task::Gather { resource: self.nodes[node].resource, node: Some(node), phase: GatherPhase::ToNode { waited: waited + 1 } });
        }
    }

    fn nearest_dropoff(&self, owner: u8, pos: Pos, r: Resource) -> Option<u32> {
        self.buildings
            .iter()
            .filter(|b| b.owner == owner && b.complete && self.building_kinds[b.kind].dropoff.contains(&r))
            .min_by_key(|b| self.building_center(b).dist(pos))
            .map(|b| b.id)
    }

    /// Counts a player's units of a kind, finished or not (in production).
    pub fn count_units(&self, owner: u8, kind: usize) -> usize {
        self.world.units.iter().filter(|u| u.owner == owner && u.kind == kind).count()
            + self
                .buildings
                .iter()
                .filter(|b| b.owner == owner)
                .flat_map(|b| b.queue.iter().chain(b.active.iter().map(|a| &a.job)))
                .filter(|j| matches!(j, Job::Train { kind: k, .. } if *k == kind))
                .count()
    }

    pub fn building_kind_index(&self, faction: usize, id: &str) -> Option<usize> {
        find_index(&self.building_kinds, |k| k.faction == faction && k.id == id)
    }

    pub fn unit_kind_index(&self, faction: usize, id: &str) -> Option<usize> {
        (0..self.units.len()).find(|&i| self.units[i].faction == faction && self.world.kinds[i].id == id)
    }
}

/// Every resource node on a map: each matter tile is a patch; each connected group
/// of energy tiles is one node.
pub fn find_nodes(map: &Map, res: MapResources) -> Vec<Node> {
    let mut nodes = Vec::new();
    for (x, y, w, h) in tile_rects(map, |t| t == Tile::Matter) {
        for ty in y..y + h {
            for tx in x..x + w {
                nodes.push(node(Resource::Matter, (tx, ty, 1, 1), res.matter_per_patch));
            }
        }
    }
    for r in tile_rects(map, |t| t == Tile::Energy) {
        nodes.push(node(Resource::Energy, r, res.energy_per_node));
    }
    nodes
}

fn node(resource: Resource, rect: (i32, i32, i32, i32), amount: u32) -> Node {
    Node { resource, rect, remaining_milli: amount as u64 * MILLI, occupant: None, harvesters: 0, assigned: 0, building: None }
}

/// Connected groups of matching tiles, as bounding rectangles (x, y, w, h), in
/// reading order.
pub fn tile_rects(map: &Map, f: impl Fn(Tile) -> bool) -> Vec<(i32, i32, i32, i32)> {
    let (w, h) = (map.width() as i32, map.height() as i32);
    let mut seen = vec![false; (w * h) as usize];
    let mut out = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if seen[(y * w + x) as usize] || !f(map.tile(x as usize, y as usize)) {
                continue;
            }
            let (mut x0, mut y0, mut x1, mut y1) = (x, y, x, y);
            let mut stack = vec![(x, y)];
            seen[(y * w + x) as usize] = true;
            while let Some((cx, cy)) = stack.pop() {
                (x0, y0, x1, y1) = (x0.min(cx), y0.min(cy), x1.max(cx), y1.max(cy));
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, ny) = (cx + dx, cy + dy);
                    if nx >= 0 && ny >= 0 && nx < w && ny < h && !seen[(ny * w + nx) as usize] && f(map.tile(nx as usize, ny as usize)) {
                        seen[(ny * w + nx) as usize] = true;
                        stack.push((nx, ny));
                    }
                }
            }
            out.push((x0, y0, x1 - x0 + 1, y1 - y0 + 1));
        }
    }
    out
}

/// Distance from a point to a rectangle (x, y, w, h), all in sub-pixels.
pub fn dist_to_rect(p: Pos, r: (i32, i32, i32, i32)) -> i64 {
    let cx = p.x.clamp(r.0, r.0 + r.2);
    let cy = p.y.clamp(r.1, r.1 + r.3);
    p.dist(Pos::new(cx, cy))
}

/// The point just outside a rectangle nearest to `p`, where a unit of radius `r`
/// stands to use it.
pub fn approach_point(p: Pos, rect: (i32, i32, i32, i32), r: i64) -> Pos {
    let cx = p.x.clamp(rect.0, rect.0 + rect.2);
    let cy = p.y.clamp(rect.1, rect.1 + rect.3);
    let pad = (r + SUB as i64) as i32;
    let (mut x, mut y) = (cx, cy);
    if p.x < rect.0 {
        x = rect.0 - pad;
    } else if p.x > rect.0 + rect.2 {
        x = rect.0 + rect.2 + pad;
    }
    if p.y < rect.1 {
        y = rect.1 - pad;
    } else if p.y > rect.1 + rect.3 {
        y = rect.1 + rect.3 + pad;
    }
    if (x, y) == (cx, cy) {
        // Inside the rectangle: step out the nearest side.
        let (l, rt, t, b) = (p.x - rect.0, rect.0 + rect.2 - p.x, p.y - rect.1, rect.1 + rect.3 - p.y);
        let m = l.min(rt).min(t).min(b);
        if m == l { x = rect.0 - pad } else if m == rt { x = rect.0 + rect.2 + pad } else if m == t { y = rect.1 - pad } else { y = rect.1 + rect.3 + pad }
    }
    Pos::new(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rich(g: &mut Game, p: u8) {
        let pl = g.player_mut(p);
        pl.matter_milli = 100_000 * MILLI;
        pl.energy_milli = 100_000 * MILLI;
    }

    /// A free spot for a building near the player's main.
    fn spot(g: &Game, owner: u8, kind: usize) -> (i32, i32) {
        let (sx, sy) = g.start_tile(owner).unwrap();
        for r in 0i32..48 {
            for dy in -r..=r {
                for dx in -r..=r {
                    if (dx.abs() == r || dy.abs() == r) && g.can_place(owner, kind, sx + dx, sy + dy) {
                        return (sx + dx, sy + dy);
                    }
                }
            }
        }
        panic!("nowhere to put {}", g.building_kinds[kind].id);
    }

    /// Puts down a finished building.
    fn put(g: &mut Game, owner: u8, kind: usize) -> u32 {
        let (x, y) = spot(g, owner, kind);
        g.add_building(kind, owner, x, y, true)
    }

    fn has(g: &Game, owner: u8, kind: usize) -> bool {
        g.buildings.iter().any(|b| b.owner == owner && b.kind == kind && b.complete)
    }

    /// Puts down whichever of these buildings the player doesn't have yet.
    fn put_missing(g: &mut Game, owner: u8, kinds: &[usize]) {
        for &k in kinds {
            if !has(g, owner, k) {
                put(g, owner, k);
            }
        }
    }

    #[test]
    fn nothing_is_trained_built_or_researched_before_its_prerequisites() {
        let mut checked = 0;
        for (p, fi) in [(1u8, 0usize), (2, 1)] {
            let fresh = || {
                let mut g = Game::demo();
                rich(&mut g, p);
                g
            };
            let g0 = fresh();
            for uk in (0..g0.units.len()).filter(|&k| g0.units[k].faction == fi) {
                let Some(tk) = (0..g0.building_kinds.len()).find(|&b| g0.building_kinds[b].trains.contains(&uk)) else { continue };
                let mut g = fresh();
                let trainer = match g.buildings.iter().find(|b| b.owner == p && b.kind == tk) {
                    Some(b) => b.id,
                    None => put(&mut g, p, tk),
                };
                let requires = g.units[uk].requires.clone();
                if requires.iter().all(|&k| has(&g, p, k)) {
                    continue;
                }
                let name = g.world.kinds[uk].id.clone();
                assert!(matches!(g.queue_train(trainer, uk, None), Err(Refusal::Missing(_))), "{name} was queued without its prerequisites");
                put_missing(&mut g, p, &requires);
                assert_eq!(g.queue_train(trainer, uk, None), Ok(()), "{name} with its prerequisites");
                checked += 1;
            }
            for bk in (0..g0.building_kinds.len()).filter(|&k| g0.building_kinds[k].faction == fi) {
                let mut g = fresh();
                let requires = g.building_kinds[bk].requires.clone();
                if requires.iter().all(|&k| has(&g, p, k)) {
                    continue;
                }
                let name = g.building_kinds[bk].id.clone();
                let (x, y) = spot(&g, p, bk);
                assert!(matches!(g.order_build(p, bk, x, y), Err(Refusal::Missing(_))), "{name} was ordered without its prerequisites");
                put_missing(&mut g, p, &requires);
                let (x, y) = spot(&g, p, bk);
                assert!(g.order_build(p, bk, x, y).is_ok(), "{name} with its prerequisites");
                checked += 1;
            }
            for bk in (0..g0.building_kinds.len()).filter(|&k| g0.building_kinds[k].faction == fi) {
                for r in g0.building_kinds[bk].research.clone() {
                    let mut g = fresh();
                    let at = put(&mut g, p, bk);
                    if r.requires.iter().all(|&k| has(&g, p, k)) {
                        continue;
                    }
                    assert!(matches!(g.queue_research(at, &r.id), Err(Refusal::Missing(_))), "{} was researched without its prerequisites", r.id);
                    put_missing(&mut g, p, &r.requires);
                    assert_eq!(g.queue_research(at, &r.id), Ok(()), "{} with its prerequisites", r.id);
                    checked += 1;
                }
            }
        }
        assert!(checked > 20, "only {checked} things with prerequisites were checked");
    }

    #[test]
    fn supply_blocks_production_until_there_is_more() {
        let mut g = Game::demo();
        rich(&mut g, 2);
        g.step();
        let drone = g.unit_kind_index(1, "drone").unwrap();
        let overlord = g.unit_kind_index(1, "overlord").unwrap();
        let hatch = g.buildings.iter().find(|b| b.owner == 2).unwrap().id;
        let drones = |g: &Game| g.world.units.iter().filter(|u| u.owner == 2 && u.kind == drone).count();
        assert_eq!((drones(&g), g.player(2).supply_used2, g.player(2).supply_cap2), (4, 8, 18), "4 Drones of 9 supply");

        // Five more fill the supply exactly.
        for _ in 0..5 {
            g.queue_train(hatch, drone, Some(Resource::Matter)).unwrap();
        }
        for _ in 0..60 * TICKS_PER_SECOND {
            g.step();
        }
        assert_eq!(drones(&g), 9);
        assert_eq!(g.player(2).supply_blocked_ticks, 0);

        // A tenth waits: it's paid for and queued, but doesn't start.
        g.queue_train(hatch, drone, Some(Resource::Matter)).unwrap();
        for _ in 0..60 * TICKS_PER_SECOND {
            g.step();
        }
        assert_eq!(drones(&g), 9, "no Drone past the supply cap");
        assert!(g.player(2).supply_blocked_ticks >= 59 * TICKS_PER_SECOND as u64);
        assert_eq!(g.building(hatch).unwrap().queue.len(), 1);

        // An Overlord queued behind it isn't held up by it, and once it's out the
        // Drone starts.
        g.queue_train(hatch, overlord, None).unwrap();
        for _ in 0..60 * TICKS_PER_SECOND {
            g.step();
        }
        assert_eq!(g.world.units.iter().filter(|u| u.owner == 2 && u.kind == overlord).count(), 2);
        assert_eq!(drones(&g), 10);
        assert_eq!(g.player(2).supply_cap2, 34);
    }

    #[test]
    fn a_terran_supply_depot_counts_once_it_is_finished() {
        let mut g = Game::demo();
        rich(&mut g, 1);
        g.step();
        let cap = g.player(1).supply_cap2;
        let depot = g.building_kind_index(0, "supply_depot").unwrap();
        let (x, y) = spot(&g, 1, depot);
        g.order_build(1, depot, x, y).unwrap();
        let mut started = false;
        for _ in 0..90 * TICKS_PER_SECOND {
            g.step();
            if let Some(b) = g.buildings.iter().find(|b| b.kind == depot) {
                started = true;
                assert_eq!(g.player(1).supply_cap2 > cap, b.complete, "supply comes with the finished depot");
            }
        }
        assert!(started && g.buildings.iter().any(|b| b.kind == depot && b.complete));
        assert_eq!(g.player(1).supply_cap2, cap + 16);
    }

    /// Henry, 2026-12-09: "we should just display the total-promised as the
    /// matter value".
    #[test]
    fn whats_promised_to_a_building_on_the_way_isnt_spendable() {
        let mut g = Game::demo();
        rich(&mut g, 1);
        g.step();
        let (matter, energy) = (g.player(1).matter(), g.player(1).energy());
        assert_eq!(g.spendable(1), (matter, energy));
        let depot = g.building_kind_index(0, "supply_depot").unwrap();
        let (x, y) = spot(&g, 1, depot);
        g.order_build(1, depot, x, y).unwrap();
        let cost = g.building_kinds[depot].cost;
        assert_eq!(g.spendable(1), (matter - cost.matter as u64, energy - cost.energy as u64));
    }

    /// Asked whether training, research and upgrades should leave alone what's
    /// promised to buildings on the way, Henry said "yes" (2026-12-09).
    #[test]
    fn training_leaves_whats_promised_alone() {
        let mut g = Game::demo();
        g.step();
        let depot = g.building_kind_index(0, "supply_depot").unwrap();
        let scv = g.unit_kind_index(0, "scv").unwrap();
        let cc = g.buildings.iter().find(|b| b.owner == 1).unwrap().id;
        // Enough for the depot and not an SCV besides.
        let need = g.building_kinds[depot].cost.matter as u64 + g.units[scv].cost.matter as u64;
        g.player_mut(1).matter_milli = (need - 1) * MILLI;
        let (x, y) = spot(&g, 1, depot);
        g.order_build(1, depot, x, y).unwrap();
        assert!(matches!(g.check_train(cc, scv), Err(Refusal::CantAfford)));
    }

    #[test]
    fn an_unfinished_building_that_loses_its_worker_gets_another() {
        let mut g = Game::demo();
        rich(&mut g, 1);
        g.step();
        let depot = g.building_kind_index(0, "supply_depot").unwrap();
        let (x, y) = spot(&g, 1, depot);
        let first = g.order_build(1, depot, x, y).unwrap();
        let mut left = 0;
        for _ in 0..90 * TICKS_PER_SECOND {
            g.step();
            let Some(b) = g.buildings.iter().find(|b| b.kind == depot) else { continue };
            if b.builder == Some(first) && b.build_ticks_left < 200 {
                // Partly built: the worker dies.
                left = b.build_ticks_left;
                g.kill_unit(first);
                break;
            }
        }
        assert!(left > 0, "the depot was started");
        // It stops growing, another SCV comes, and it's finished.
        g.step();
        g.step();
        let b = g.buildings.iter().find(|b| b.kind == depot).unwrap();
        assert!(b.builder.is_none() && b.build_ticks_left >= left - 1);
        for _ in 0..60 * TICKS_PER_SECOND {
            g.step();
        }
        let b = g.buildings.iter().find(|b| b.kind == depot).unwrap();
        assert!(b.complete, "another worker finished it");

        // A worker called away stops building too, and comes back or is replaced.
        // (On open ground, so it isn't walled in by the first.)
        let (sx, sy) = g.start_tile(1).unwrap();
        let open = |x: i32, y: i32| (-2..=2).all(|oy| (-2..=2).all(|ox| g.can_place(1, depot, x + ox, y + oy)));
        let (x, y) = (0..12).flat_map(|d| [(sx + d, sy + 8), (sx + 8, sy + d)]).find(|&(x, y)| open(x, y)).unwrap();
        let second = g.order_build(1, depot, x, y).unwrap();
        for _ in 0..90 * TICKS_PER_SECOND {
            g.step();
            if g.buildings.iter().any(|b| b.kind == depot && b.builder == Some(second)) {
                break;
            }
        }
        g.order_move_units(&[second], Pos::tile_center(x + 8, y));
        g.step();
        assert!(g.buildings.iter().any(|b| b.kind == depot && !b.complete && b.builder.is_none()));
        for _ in 0..60 * TICKS_PER_SECOND {
            g.step();
        }
        assert_eq!(g.buildings.iter().filter(|b| b.kind == depot && b.complete).count(), 2);
    }

    #[test]
    fn workers_used_up_by_building_give_back_their_supply() {
        let mut g = Game::demo();
        rich(&mut g, 2);
        g.step();
        let used = g.player(2).supply_used2;
        let pool = g.building_kind_index(1, "spawning_pool").unwrap();
        let (x, y) = spot(&g, 2, pool);
        g.order_build(2, pool, x, y).unwrap();
        for _ in 0..30 * TICKS_PER_SECOND {
            g.step();
        }
        assert!(g.buildings.iter().any(|b| b.kind == pool));
        assert_eq!(g.player(2).supply_used2, used - 2);
    }

    #[test]
    fn a_drone_swims_out_to_the_lake_matter_and_gathers_it() {
        let mut g = Game::demo();
        g.step();
        let map = g.world.map.clone();
        // The lake's patches: matter with water all round.
        let lake: Vec<usize> = (0..g.nodes.len())
            .filter(|&i| {
                let (x, y, _, _) = g.nodes[i].rect;
                g.nodes[i].resource == Resource::Matter
                    && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|(dx, dy)| matches!(map.tile((x + dx) as usize, (y + dy) as usize), Tile::Water | Tile::Matter))
            })
            .collect();
        assert_eq!(lake.len(), 4);
        let (x, y, _, _) = g.nodes[lake[0]].rect;
        let drone = g.unit_kind_index(1, "drone").unwrap();
        // A Drone in the water a few tiles off.
        let (tx, ty) = g.world.layers[g.world.kinds[drone].layer].nearest_open(x + 4, y).unwrap();
        let id = g.world.spawn(drone, 2, Pos::tile_center(tx, ty));
        g.jobs.insert(id, Resource::Matter);
        g.tasks.insert(id, Task::Idle);
        let before: u64 = lake.iter().map(|&i| g.nodes[i].remaining_milli).sum();
        for _ in 0..20 * TICKS_PER_SECOND {
            g.step();
        }
        let after: u64 = lake.iter().map(|&i| g.nodes[i].remaining_milli).sum();
        assert!(before - after >= 10 * MILLI, "the Drone gathered {} from the lake", (before - after) / MILLI);
        assert_eq!(map.tile(tx as usize, ty as usize), Tile::Water);
    }

    #[test]
    fn gathering_keeps_to_its_sharing_rules_through_both_openings() {
        // Nine minutes, so that energy nodes and some matter patches run dry.
        let mut g = Game::demo();
        let mut openings = crate::opening::demo_openings();
        for _ in 0..9 * 60 * TICKS_PER_SECOND {
            crate::opening::step(&mut g, &mut openings);
            let mut working = vec![0; g.nodes.len()];
            let mut harvesting = vec![0; g.nodes.len()];
            let mut assigned = vec![0; g.nodes.len()];
            for (&id, t) in &g.tasks {
                let Task::Gather { node: Some(n), phase, .. } = t else { continue };
                assigned[*n] += 1;
                let u = g.world.unit(id).unwrap();
                match phase {
                    GatherPhase::Working { .. } => {
                        working[*n] += 1;
                        // An SCV gathering energy is out of sight inside its Refinery.
                        assert_eq!(u.hidden, g.nodes[*n].resource == Resource::Energy);
                    }
                    GatherPhase::Harvesting => {
                        harvesting[*n] += 1;
                        // Gathering happens at the node, not from afar.
                        let (x, y, w, h) = g.nodes[*n].rect;
                        let r = g.world.kinds[u.kind].radius as i64;
                        let d = dist_to_rect(u.pos, (x * TILE, y * TILE, w * TILE, h * TILE));
                        // (Checked after the movement step, so allow one tick's push.)
                        assert!(d <= r + REACH + PUSHED + 4 * SUB as i64, "a Drone harvesting from afar: {} px away, radius {} px, tick {}", d / SUB as i64, r / SUB as i64, g.world.tick);
                    }
                    _ => {}
                }
            }
            for (i, n) in g.nodes.iter().enumerate() {
                assert!(working[i] <= 1, "two SCVs working one node");
                assert!(n.harvesters <= 3, "more than three Drones on one node");
                assert_eq!(n.harvesters, harvesting[i], "node {i}'s Drone count is off");
                assert_eq!(n.assigned, assigned[i], "node {i}'s worker count is off");
            }
            for (&id, t) in &g.tasks {
                if g.world.unit(id).unwrap().hidden {
                    assert!(matches!(t, Task::Gather { phase: GatherPhase::Working { .. }, .. }), "hidden but not inside a Refinery");
                }
            }
        }
        assert!(g.nodes.iter().any(|n| n.remaining_milli == 0), "nothing ran dry, so this didn't test it");
        assert!(g.nodes.iter().any(|n| n.harvesters == 3), "no node ever had three Drones (at the end, at least)");
    }

    #[test]
    fn a_building_holds_four_orders_waiting_beside_its_slots() {
        let mut g = Game::demo();
        rich(&mut g, 1);
        rich(&mut g, 2);
        let scv = g.unit_kind_index(0, "scv").unwrap();
        let drone = g.unit_kind_index(1, "drone").unwrap();
        let cc = g.buildings.iter().find(|b| b.owner == 1).unwrap().id;
        let hatch = g.buildings.iter().find(|b| b.owner == 2).unwrap().id;
        for (b, kind, limit) in [(cc, scv, 5), (hatch, drone, 7)] {
            for _ in 0..limit {
                g.queue_train(b, kind, None).unwrap();
            }
            assert_eq!(g.queue_train(b, kind, None), Err(Refusal::QueueFull));
            g.step();
            let bd = g.building(b).unwrap();
            assert_eq!(bd.active.len() + bd.queue.len(), limit);
            assert_eq!(bd.queue.len(), 4);
        }
    }

    /// Henry, 2026-12-07: "buildings can become other buildings by researching
    /// an upgrade, and unlike units, they keep their old things they could
    /// build when they upgrade."
    #[test]
    fn a_building_upgrades_in_place_and_keeps_what_it_could_make() {
        let mut f = crate::edit::minimal_kit();
        let extra = r#"
[[unit]]
id = "knight"
name = "Knight"
health = 100
defenses = { melee = 0, ranged = 0, special = 0 }
speed = 3.0
movement = ["walk"]
sight = 7
sprite = "beetle1"
supply = 2
cost = { matter = 100 }
build_time = 20
requires = ["base"]

[[unit.attack]]
type = "melee"
damage = 10
cooldown = 1
range = 0.5
targets = "ground"

[[building]]
id = "keep"
name = "Keep"
hp = 2500
cost = { matter = 300 }
size = [4, 3]
sight = 11
supply_provided = 20
dropoff = ["matter", "energy"]
trains = ["knight"]

[[building.research]]
id = "masonry"
name = "Masonry"
cost = { matter = 50 }
time = 10
"#;
        let more = crate::data::Faction::parse(&format!("{}{extra}", crate::edit::MINIMAL_KIT)).unwrap();
        f.units = more.units;
        f.buildings = more.buildings;
        f.buildings[0].upgrades = vec!["keep".into()];
        f.buildings[0].research.push(toml::from_str("id = \"tools\"\nname = \"Tools\"\ncost = { matter = 50 }\ntime = 10").unwrap());
        let rules = crate::data::Rules::parse(crate::data::RULES_TOML).unwrap();
        let problems: Vec<String> = crate::check::check_faction(&f, &rules).into_iter().filter(|p| p.kind != crate::check::Kind::CostRule).map(|p| p.to_string()).collect();
        assert!(problems.is_empty(), "{problems:?}");
        let mut g = Game::on_demo_map_with(vec![f.clone(), f], &[0, 0]);
        rich(&mut g, 1);
        let (base, keep) = (g.building_kind_index(0, "base").unwrap(), g.building_kind_index(0, "keep").unwrap());
        let (worker, knight) = (g.unit_kind_index(0, "worker").unwrap(), g.unit_kind_index(0, "knight").unwrap());
        // The Keep can train Workers and research Tools, as the Base can, and
        // counts as a Base.
        assert_eq!(g.building_kinds[keep].trains, vec![worker, knight]);
        assert_eq!(g.building_kinds[keep].research.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["tools", "masonry"]);
        assert_eq!(g.building_kinds[keep].counts_as, vec![base, keep]);
        let b = g.buildings.iter().find(|b| b.owner == 1).unwrap().id;
        assert_eq!(g.check_train(b, knight), Err(Refusal::CantTrainThat));
        // Hurt, it upgrades, paying the Keep's cost; nothing's trained meanwhile.
        g.buildings.iter_mut().find(|x| x.id == b).unwrap().hp = 750_000;
        let before = g.player(1).matter_milli;
        g.queue_upgrade(b, keep).unwrap();
        assert_eq!(before - g.player(1).matter_milli, 300_000);
        assert_eq!(g.queue_upgrade(b, keep), Err(Refusal::Upgrading));
        g.queue_train(b, worker, None).unwrap();
        g.step();
        assert!(matches!(g.building(b).unwrap().active[..], [Active { job: Job::Upgrade { .. }, .. }]));
        let ticks = g.building_kinds[keep].build_ticks;
        for _ in 0..ticks {
            g.step();
        }
        let bd = g.building(b).unwrap();
        assert_eq!(bd.kind, keep);
        assert_eq!(bd.hp, 1_250_000, "half health stays half");
        // The Worker queued before goes ahead; the Keep's own Knight, and
        // research from both, can be had.
        assert!(matches!(bd.active[..], [Active { job: Job::Train { .. }, .. }]));
        g.check_train(b, knight).unwrap();
        g.queue_research(b, "tools").unwrap();
        g.check_research(b, "masonry").unwrap();
        assert_eq!(g.check_upgrade(b, keep), Err(Refusal::CantUpgradeThat));
        // A Knight needs a Base, and the Keep is one.
        assert_eq!(g.has_buildings(1, &[base]), Ok(()));
    }
}
