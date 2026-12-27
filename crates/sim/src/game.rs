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
use crate::test_factions::TestFaction;
use crate::world::{Footing, TICKS_PER_SECOND, World};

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

/// How much further off than right up against a node, or the building it brings a load to
/// (`UnitKind::against`), a worker can use it from: where a walk ends, and a little over.
/// (It was `reach`: half a tile and more from its edge to the node's. Henry, 2026-12-23:
/// "I've also noticed that worker gather range usually seems unreasonably long.")
const TOUCH: i64 = crate::world::CLOSE + 2 * SUB as i64;

/// How much further off a node might as well be, for a worker that works there for so many
/// ticks and walks so far each way to unload, if there's another like it on the node already
/// and only one can work at a time. Nothing if the one's done while the other walks. If not,
/// the two bring in no more than one could that never left; so the second brings in what one
/// would by itself at a node with trips so much longer.
fn queueing(work: i64, way: i64, speed: i64) -> i64 {
    let speed = speed.max(1);
    let walk = (2 * way / speed).max(1);
    // (A trip's work and walk; and the trip that brings in 1/work - 1/trip a tick.)
    let trip = work + walk;
    if work <= walk { 0 } else { (work * trip / walk - trip) * speed / 2 }
}

/// How far a place is from the middle of the nearest of some buildings (each its middle and its
/// walls), and from that one's nearest wall: of two whose middles are as near, the one whose
/// wall is nearer. (It was the one farther west, whichever side asked. A patch with one hall
/// beside it and another above it was then a long wait from one end of a map and a short one
/// from the other.)
fn nearest_middle(buildings: &[(Pos, (i32, i32, i32, i32))], c: Pos) -> Option<(i64, i64)> {
    buildings.iter().map(|&(p, r)| (p.dist(c), dist_to_rect(c, r))).min()
}

/// How many ticks a worker with a load presses on for the wall of the hall, when it's all but
/// there and others keep it off.
const KEPT_OFF: u32 = TICKS_PER_SECOND;

/// How far past reach a gathering worker can be pushed before it walks back.
const PUSHED: i64 = 8 * SUB as i64;

/// How much further off a node counts, to a worker that gathers standing at it, for each
/// worker on it already: so they spread over the nodes about them before they double up.
const SPREAD: i64 = 4 * TILE as i64;

/// How near a node one of its side's finished buildings makes it that side's to gather
/// from, wherever on the map it is (`Game::pick_node`). The bot counts the nodes within
/// ten tiles of a main building as that base's.
const BASE_REACH: i64 = 10 * TILE as i64;

/// How near its standing spot a worker counts as on it.
const AT_SPOT: i64 = 5 * SUB as i64;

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
    /// Whether it gathers inside its side's buildings on nodes, not at the node itself.
    pub inside: bool,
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

#[derive(Clone, Copy, Debug)]
pub struct BuildingSwing {
    pub started: u64,
    pub at: u64,
    pub target: Target,
    /// Follow the target during windup, then keep facing the launch direction through recoil.
    pub aim: Pos,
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
    /// One windup per weapon. Fired shots live independently in Game::shots.
    pub swings: Vec<Option<BuildingSwing>>,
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
    /// Whether the player's idle units hold their ground, as if told to HOLD: they fire at
    /// what's in reach and never go after anything on their own. A unit screen's yard,
    /// where the player's unit does only what it's told (Henry, 2026-12-19: "the AI
    /// shouldn't control the player's unit in the unit design screen").
    pub idle_holds: bool,
    /// Whether the player sees the whole map, as a unit screen's yard shows it (Henry,
    /// 2026-12-19: "the target dummy units should be selectable"). Invisible units still
    /// need detecting.
    pub sees_all: bool,
    /// Supply given on top of what the buildings and units give, in halves: a level
    /// with no supply buildings to put up (a campaign's lane battle).
    pub extra_supply2: u32,
}

impl Player {
    /// Whether there's supply to begin a unit that takes this much (in halves).
    /// One that takes none can always be begun, however far over the limit its
    /// player is: it may be the one that gives more. (Henry, 2026-12-23: "allow
    /// it, same as Overlords." Till then nothing could be begun over the limit,
    /// and a side that had lost what gave its supply couldn't make another.)
    pub fn has_supply_for(&self, supply2: u32) -> bool {
        supply2 == 0 || self.supply_used2 + supply2 <= self.supply_cap2
    }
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
    /// Taking a load back, and for how many ticks it's been as good as there and kept off.
    ToDropoff { carrying_milli: u64, held: u32 },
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

#[derive(Clone)]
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
    /// Starting amount per matter tile, retained for the renderer even when joining mid-game.
    pub matter_per_patch_milli: u64,
    /// Workers' tasks and jobs, by unit id.
    pub tasks: BTreeMap<u32, Task>,
    pub jobs: BTreeMap<u32, Resource>,
    /// The place a worker that gathers standing at its node has taken there, by unit id: the
    /// node, and where it stands (`standing_spot`). One whose worker has another node by now
    /// counts for nothing, and is cleared when the next is taken.
    pub spots: BTreeMap<u32, (usize, Pos)>,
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
    pub(crate) pending_hits: Vec<(Target, Target, crate::data::AttackType, i64, Vec<crate::combat::EffectRules>)>,
    /// What this tick's hits heal those who dealt them (lifelink).
    pub(crate) pending_heals: Vec<(Target, i64)>,
    /// Resolved casts and strikes for views that opt in.
    pub combat_events: crate::combat_events::CombatEvents,
    /// Projectiles in the air.
    pub shots: Vec<crate::combat::Shot>,
    /// Beams showing, for drawing: their damage is done.
    pub beams: Vec<crate::combat::Beam>,
    /// Whether the map had a start for each player.
    has_start: Vec<bool>,
    /// The units that died in the last step, for whoever keeps score of a level (a
    /// campaign's waves, bounties and experience). Units taken away with
    /// `take_unit` aren't among them.
    pub deaths: Vec<Death>,
    /// Tiles nothing may be built on, one a tile, for a level whose path has to
    /// stay open (tower defense). Empty: anywhere the map allows.
    pub no_build: Vec<bool>,
}

/// A unit that died: who it was and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Death {
    pub id: u32,
    pub owner: u8,
    pub kind: usize,
    pub pos: Pos,
}

fn find_index<T>(v: &[T], f: impl Fn(&T) -> bool) -> Option<usize> {
    v.iter().position(f)
}

impl Game {
    /// A match on a map: each player gets a faction (by index into `factions`), its
    /// starting buildings on the map's start spot, and its starting units.
    pub fn new(map: Map, res: MapResources, rules: Rules, factions: Vec<Faction>, player_factions: &[usize]) -> Game {
        let refs: Vec<&Faction> = factions.iter().collect();
        let mut world = World::with_factions(map, &refs);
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
                        Ability::Gather { resource, sharing, max_per_node, deposit, amount, time, rate, inside, .. } => {
                            gather.push(GatherSpec {
                                resource: *resource,
                                sharing: *sharing,
                                max_per_node: max_per_node.unwrap_or(1),
                                deposit: *deposit,
                                amount_milli: (amount.unwrap_or(0.0) * MILLI as f64).round() as u64,
                                ticks: ticks(time.unwrap_or(1.0)),
                                rate_milli_per_tick: (rate.unwrap_or(0.0) * MILLI as f64 / TICKS_PER_SECOND as f64).round() as u64,
                                inside: *inside,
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
        // (Found once: a player's own is asked for whenever a worker picks a patch.)
        world.homes = (1..=player_factions.len() as u8)
            .map(|p| {
                let (x, y) = tile_rects(&world.map, |t| t == Tile::Start(p)).first().map_or((0, 0), |r| (r.0, r.1));
                Pos::new(x * TILE + 2 * TILE, y * TILE + 3 * TILE / 2)
            })
            .collect();
        let has_start = (1..=player_factions.len() as u8).map(|p| !tile_rects(&world.map, |t| t == Tile::Start(p)).is_empty()).collect();
        let mut game = Game {
            world,
            rules,
            factions,
            units,
            building_kinds,
            players: Vec::new(),
            buildings: Vec::new(),
            nodes,
            matter_per_patch_milli: u64::from(res.matter_per_patch) * MILLI,
            tasks: BTreeMap::new(),
            jobs: BTreeMap::new(),
            spots: BTreeMap::new(),
            next_building: 1,
            fighters: BTreeMap::new(),
            combat_kinds,
            building_combat,
            vision,
            heights,
            combat_events: Default::default(),
            pending_hits: Vec::new(),
            pending_heals: Vec::new(),
            shots: Vec::new(),
            beams: Vec::new(),
            has_start,
            deaths: Vec::new(),
            no_build: Vec::new(),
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
                idle_holds: false,
                sees_all: false,
                extra_supply2: 0,
            });
            game.start_player(id);
        }
        game.update_supply_caps();
        game
    }

    /// The standard test match: the demo map, Terran (player 1) against Zerg (player 2).
    pub fn demo() -> Game {
        Game::test_match(&[TestFaction::Terran, TestFaction::Zerg])
    }

    /// For testing: a match on the demo map between the test factions (`test_factions`), each
    /// player's named. Both are loaded, whoever plays: Terran is faction 0 and Zerg 1.
    pub fn test_match(players: &[TestFaction]) -> Game {
        let players: Vec<usize> = players.iter().map(|&f| f as usize).collect();
        Game::on_demo_map_with(crate::test_factions::both(), &players)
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

    /// The middle of where a player's first building stands (or stood): what
    /// tells one side's twin of a place from the other's, where nothing about
    /// the map does.
    pub fn start_middle(&self, player: u8) -> Pos {
        self.world.homes.get(player as usize - 1).copied().unwrap_or(Pos::new(2 * TILE, 3 * TILE / 2))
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
        // Each of a side's first units starts on a tile of its own beside the
        // main building: the best way out for the first, the next best for
        // the next (`ways_out`). (They all started on the one best tile, and
        // units exactly on top of each other are split along a direction set
        // by their numbers: the same way up by the compass for both sides.
        // On a map turned half way round that paired one side's first four
        // workers with its patches differently from the other's, and its
        // loads came in a little sooner.)
        let mut taken: Vec<Pos> = Vec::new();
        for k in 0..self.units.len() {
            if self.units[k].faction != fi {
                continue;
            }
            for _ in 0..self.units[k].start_count {
                let center = main_index.map_or(center, |bi| {
                    let ways = self.ways_out(bi, k, (!self.units[k].gather.is_empty()).then_some(Resource::Matter));
                    ways.iter().copied().find(|p| !taken.contains(p)).or(ways.first().copied()).unwrap_or(center)
                });
                taken.push(center);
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
            swings: vec![None; self.building_combat[kind].attacks.len()],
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
        self.can_place_among(owner, kind, (x, y), |n| self.nodes[n].building.is_none(), |tx, ty| self.world.is_blocked(tx, ty), |_| true)
    }

    /// The same, with only some of what's in the way: which nodes are free, which tiles have a
    /// building on them, and which enemy units count. It's for telling a player by what they
    /// know, so that the answer gives nothing else away.
    pub fn can_place_among(
        &self, owner: u8, kind: usize, (x, y): (i32, i32), free: impl Fn(usize) -> bool, built: impl Fn(i32, i32) -> bool,
        counts: impl Fn(&crate::world::Unit) -> bool,
    ) -> bool {
        let k = &self.building_kinds[kind];
        let map = &self.world.map;
        if x < 0 || y < 0 || x + k.w > map.width() as i32 || y + k.h > map.height() as i32 {
            return false;
        }
        if let Some(r) = k.on_node {
            // Exactly over a free node of the right resource.
            return self.nodes.iter().enumerate().any(|(i, n)| n.resource == r && n.rect == (x, y, k.w, k.h) && free(i));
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
                if !ok || built(tx, ty) || self.no_build.get(ty as usize * map.width() + tx as usize).is_some_and(|&no| no) {
                    return false;
                }
            }
        }
        // No enemy ground units in the way.
        let (x0, y0, x1, y1) = (x * TILE, y * TILE, (x + k.w) * TILE, (y + k.h) * TILE);
        !self.world.units.iter().any(|u| {
            u.owner != owner && !u.hidden && !self.world.kinds[u.kind].flies() && u.pos.x >= x0 && u.pos.x < x1 && u.pos.y >= y0 && u.pos.y < y1 && counts(u)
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
        b.swings = vec![None; attacks];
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

    /// Sends a worker to put up a building: the worker that can build it nearest
    /// the middle of where it'll stand, preferring one gathering matter. The cost
    /// is paid when it starts. (It was the one nearest the building's north-west
    /// tile: of two workers as far from a building, the one to its north-west.)
    pub fn order_build(&mut self, owner: u8, kind: usize, x: i32, y: i32) -> Result<u32, Refusal> {
        if self.building_kinds[kind].faction != self.player(owner).faction {
            return Err(Refusal::NotYours);
        }
        self.has_buildings(owner, &self.building_kinds[kind].requires.clone())?;
        if !self.can_place(owner, kind, x, y) {
            return Err(Refusal::BadSpot);
        }
        // It's promised as it's placed, so the money has to be there now, on top
        // of what's already promised (Henry, 2026-12-19: "you're supposed to pay
        // for it when you place it"). The card and the bots asked before they
        // ordered; this is for whoever doesn't.
        if !self.can_spend(owner, self.building_kinds[kind].cost) {
            return Err(Refusal::CantAfford);
        }
        let site = Pos::new(x * TILE + self.building_kinds[kind].w * TILE / 2, y * TILE + self.building_kinds[kind].h * TILE / 2);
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
            p.supply_cap2 = (p.supply_cap2 + p.extra_supply2).min(max2);
        }
    }

    /// Advances the match one tick.
    pub fn step(&mut self) {
        self.deaths.clear();
        self.combat_events.expire(self.world.tick);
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
                        if !self.player(owner).has_supply_for(s2) {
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
        self.spots.remove(&unit);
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

    /// Tells the world which workers are walking to their places at a node and which
    /// are standing there gathering (`Footing`): the first walk through the second.
    fn set_footings(&mut self) {
        for u in self.world.units.iter_mut() {
            u.footing = Footing::Solid;
        }
        for (&id, &(node, _)) in &self.spots {
            let Some(Task::Gather { node: Some(n), phase, .. }) = self.tasks.get(&id) else { continue };
            let Some(u) = self.world.unit_mut(id) else { continue };
            if *n == node {
                u.footing = match phase {
                    _ if u.is_moving() => Footing::Bound,
                    GatherPhase::Harvesting => Footing::Placed,
                    _ => Footing::Solid,
                };
            }
        }
    }

    fn step_workers(&mut self) {
        self.set_footings();
        let ids: Vec<u32> = self.tasks.keys().copied().collect();
        for id in ids {
            if self.world.unit(id).is_none() {
                self.leave_gathering(id);
                self.tasks.remove(&id);
                self.jobs.remove(&id);
                continue;
            }
            if self.world.unit(id).is_some_and(|u| u.jump.is_some()) {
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
    ///
    /// A unit that needs room round it can't stand beside a building at all.
    /// It comes out on the tile it can stand on that's nearest the building's
    /// middle: of several as near, the one nearer the middle of the map, and
    /// then the one nearer its player's start. (That last was the
    /// north-western one. A Hatchery on the line down the middle of Two
    /// fronts put its Hydralisks out west of that line for both sides: toward
    /// one side's home and away from the other's.)
    fn way_out(&self, bi: usize, kind: usize, gather: Option<Resource>) -> Pos {
        self.ways_out(bi, kind, gather).first().copied().unwrap_or_else(|| {
            let b = &self.buildings[bi];
            let center = self.building_center(b);
            let layer = &self.world.layers[self.world.kinds[kind].layer];
            layer.open_near_of(center, &[], Some(self.start_middle(b.owner))).map_or(center, |(x, y)| Pos::tile_center(x, y))
        })
    }

    /// The open tiles beside a building, the best to come out on first: see
    /// `way_out`.
    fn ways_out(&self, bi: usize, kind: usize, gather: Option<Resource>) -> Vec<Pos> {
        let b = &self.buildings[bi];
        let k = &self.building_kinds[b.kind];
        let center = self.building_center(b);
        let layer = &self.world.layers[self.world.kinds[kind].layer];
        let map = &self.world.map;
        let middle = Pos::new(map.width() as i32 * TILE / 2, map.height() as i32 * TILE / 2);
        let home = self.start_middle(b.owner);
        let toward = gather
            .and_then(|r| {
                self.nodes
                    .iter()
                    .filter(|n| n.resource == r && n.remaining_milli > 0)
                    .map(|n| Pos::new(n.rect.0 * TILE + n.rect.2 * TILE / 2, n.rect.1 * TILE + n.rect.3 * TILE / 2))
                    .min_by_key(|c| (c.dist(center), c.dist(middle), c.dist(home)))
            })
            .unwrap_or(middle);
        // (Of two tiles as near where it's headed and as near the middle of
        // the map, the one nearer its player's start: a building on the line
        // through the middle of a map turned half way round has two such
        // tiles, each the twin of the other.)
        let mut ways: Vec<((i64, i64, i64), Pos)> = Vec::new();
        for ty in b.y - 1..=b.y + k.h {
            for tx in b.x - 1..=b.x + k.w {
                let beside = tx < b.x || tx >= b.x + k.w || ty < b.y || ty >= b.y + k.h;
                if beside && layer.open(tx, ty) {
                    let p = Pos::tile_center(tx, ty);
                    ways.push(((p.dist(toward), p.dist(middle), p.dist(home)), p));
                }
            }
        }
        ways.sort_by_key(|w| w.0);
        ways.into_iter().map(|w| w.1).collect()
    }

    /// The best node (index) for a worker to gather a resource from, if any.
    ///
    /// Of two as good, it takes the one with fewer workers on it, and then the
    /// one nearer the middle of the map. (It took the first of them as the map
    /// lists them, the northern one for both sides. A worker standing level
    /// with its main building's middle is as near the patch above as the one
    /// below, so on a map turned half way round the two sides' first workers
    /// paired off with their patches differently: Drones making Drones
    /// gathered 684 matter from one start in 90 seconds and 763 from the
    /// other.)
    ///
    /// A worker that stands at its node and gathers into the bank (instant deposit)
    /// takes a node only with a place to stand there free for it, and gets the place
    /// with the node (`standing_spot`). Each worker already on a node counts as four
    /// tiles further off, so such workers spread over the nodes about them before they
    /// double up. With no room anywhere it has no node, and looks again next tick.
    /// (Henry, 2026-12-17, of a Drone that stood behind two others at a patch counted
    /// as having room for three: "it should just not get stuck." It picked the nearest
    /// node with fewer workers than its most, walked up behind them out of reach, gave
    /// up after ten seconds and picked the same node again: 1 to 6% of such workers'
    /// time, by the map.)
    ///
    /// A worker that carries loads, one at a node at a time, counts one with another worker
    /// on it further off by what it'd wait there (`queueing`). (A Hauler worked at a patch for
    /// longer than it walked, and two of them took the nearest patch in turns with others free
    /// beside it, a sixth of their time stood waiting. Henry, 2026-12-23: "Hauler queueing
    /// sounds like something we should fix.")
    ///
    /// It takes a node only on its own side of the map: one nearer another player's
    /// start than its own it leaves alone, unless a finished building of its side
    /// stands within ten tiles of it (`BASE_REACH`). With nothing left on its side it
    /// has no node, and waits where it is. (Henry, 2026-12-19, of the campaign's first
    /// match, his worker one to a patch and the seven patches at home taken: "it even
    /// sends my workers to the enemy matter sites. that at least is a plain bug." The
    /// eighth took the nearest patch with room, which was beside the enemy's nest, and
    /// so did all of them once the patches at home ran dry.)
    fn pick_node(&self, id: u32, spec: &GatherSpec) -> Option<(usize, Option<Pos>)> {
        let u = self.world.unit(id)?;
        let owner = u.owner;
        let layer = &self.world.layers[self.world.kinds[u.kind].layer];
        let dropoffs: Vec<(Pos, (i32, i32, i32, i32))> = self
            .buildings
            .iter()
            .map(|b| (b, &self.building_kinds[b.kind]))
            .filter(|(b, k)| b.owner == owner && b.complete && k.dropoff.contains(&spec.resource))
            .map(|(b, k)| (self.building_center(b), (b.x * TILE, b.y * TILE, k.w * TILE, k.h * TILE)))
            .collect();
        let stands = spec.deposit == Deposit::Instant;
        let cap = if spec.sharing == Sharing::OnePerNode && !stands { 2 } else { spec.max_per_node };
        let map = &self.world.map;
        let middle = Pos::new(map.width() as i32 * TILE / 2, map.height() as i32 * TILE / 2);
        let home = self.start_middle(owner);
        let others: Vec<Pos> = (1..=self.players.len() as u8).filter(|&p| p != owner && self.has_start[p as usize - 1]).map(|p| self.start_middle(p)).collect();
        let bases: Vec<Pos> = self.buildings.iter().filter(|b| b.owner == owner && b.complete).map(|b| self.building_center(b)).collect();
        let theirs = |c: Pos| self.has_start[owner as usize - 1] && others.iter().any(|o| c.dist2(*o) < c.dist2(home)) && !bases.iter().any(|b| b.dist(c) < BASE_REACH);
        // (Full or not, how far, how many are at it, how far from the map's
        // middle, how far from the owner's start.)
        type Key = (u32, i64, u32, i64, i64);
        let mut order: Vec<(Key, usize)> = Vec::new();
        for (ni, n) in self.nodes.iter().enumerate() {
            if n.resource != spec.resource || n.remaining_milli == 0 {
                continue;
            }
            if spec.inside {
                // Gathered inside a building on the node: it must be this player's and finished.
                let Some(b) = n.building.and_then(|b| self.building(b)) else { continue };
                if b.owner != owner || !b.complete {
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
            if theirs(c) {
                continue;
            }
            // Carry-it-back workers want nodes near a dropoff; instant ones, near themselves.
            let d = if spec.deposit == Deposit::CarryBack {
                let near = nearest_middle(&dropoffs, c);
                let queue = near.filter(|_| n.assigned > 0 && spec.sharing == Sharing::OnePerNode).map_or(0, |(_, wall)| {
                    // (From where it stands at the one to where it stands at the other.)
                    let way = wall - (w.min(h) * TILE / 2) as i64 - 2 * self.world.kinds[u.kind].against() as i64;
                    queueing(spec.ticks as i64, way.max(0), self.world.kinds[u.kind].speed as i64)
                });
                near.map_or(i64::MAX / 4, |(d, _)| d) + u.pos.dist(c) / 4 + queue
            } else {
                u.pos.dist(c) + n.assigned as i64 * SPREAD
            };
            order.push((((n.assigned >= cap) as u32, d, n.assigned, c.dist2(middle), c.dist2(home)), ni));
        }
        // (Of two as good, the first as the map lists them, as it always was.)
        order.sort();
        if !stands {
            return order.first().map(|&(_, ni)| (ni, None));
        }
        order.iter().take_while(|(key, _)| key.0 == 0).find_map(|&(_, ni)| Some((ni, Some(self.standing_spot(id, ni)?))))
    }

    /// Where a unit of a kind can stand to gather at a node, on the spot: against the
    /// node, as many along each side as fit shoulder to shoulder and one off each
    /// corner, each on open ground level with the node. All are within the unit's
    /// reach of it (`reach`).
    ///
    /// None for a unit on the ground a tile wide or more: it can't stand beside
    /// anything blocked (`UnitKind::clearance`), so it has never been able to gather
    /// (`pick_node`). One that flies can, whatever its width (the Skyfleet's Tender is
    /// 34 pixels across), and has its places over any ground.
    pub fn standing_spots(&self, node: usize, ukind: usize) -> Vec<Pos> {
        let (nx, ny, nw, nh) = self.nodes[node].rect;
        let (x0, y0, w, h) = (nx * TILE, ny * TILE, nw * TILE, nh * TILE);
        let kind = &self.world.kinds[ukind];
        let layer = &self.world.layers[kind.layer];
        if kind.wide() && !kind.flies() {
            return Vec::new();
        }
        let (r, pad) = (kind.radius, kind.radius + SUB);
        let mut out = Vec::new();
        for (len, along_x) in [(w, true), (h, false)] {
            let fit = (len / (2 * r).max(1)).max(1);
            for i in 0..fit {
                // (The same from either end of the side, to the sub-pixel.)
                let from_end = |i: i32| len * (2 * i + 1) / (2 * fit);
                let at = if 2 * i + 1 == fit { len / 2 } else if i < fit / 2 { from_end(i) } else { len - from_end(fit - 1 - i) };
                if along_x {
                    out.extend([Pos::new(x0 + at, y0 - pad), Pos::new(x0 + at, y0 + h + pad)]);
                } else {
                    out.extend([Pos::new(x0 - pad, y0 + at), Pos::new(x0 + w + pad, y0 + at)]);
                }
            }
        }
        out.extend([Pos::new(x0 - pad, y0 - pad), Pos::new(x0 + w + pad, y0 - pad), Pos::new(x0 - pad, y0 + h + pad), Pos::new(x0 + w + pad, y0 + h + pad)]);
        // Where the unit can be (on the map, and for one on the ground on open ground),
        // with no wall between it and the node. (One exactly on the line between two
        // tiles is on both: it's a place if both are, so that it's one from both ends
        // of the map or from neither.)
        out.retain(|&p| {
            tiles_of(p).all(|(tx, ty)| {
                let (bx, by) = (tx.clamp(nx, nx + nw - 1), ty.clamp(ny, ny + nh - 1));
                layer.open(tx, ty) && (kind.flies() || (layer.crossable(bx, by, tx, by) && layer.crossable(bx, by, bx, ty) && layer.crossable(tx, by, tx, ty) && layer.crossable(bx, ty, tx, ty)))
            })
        });
        out
    }

    /// The place nearest a unit where it's right up against a node or a building
    /// (`UnitKind::against`) and that it can walk to: straight on from where it is if it can
    /// stand there, or else on the nearest of the tiles round it. Of two as near, the one
    /// nearer the middle of the map and then its side's start. None with no such place that's
    /// clear of what's `taken`: others' places, and how big they are.
    pub(crate) fn place_against(&self, id: u32, rect: (i32, i32, i32, i32), taken: &[(Pos, i64)]) -> Option<Pos> {
        let u = self.world.unit(id)?;
        let kind = &self.world.kinds[u.kind];
        let (x0, y0, x1, y1) = (rect.0, rect.1, rect.0 + rect.2, rect.1 + rect.3);
        let pad = kind.against();
        // Out from the nearest point of the rectangle to a place, so far along the line to it.
        let out = |p: Pos| -> Option<Pos> {
            let c = Pos::new(p.x.clamp(x0, x1), p.y.clamp(y0, y1));
            let d = p.dist(c);
            (d > 0).then(|| Pos::new(c.x + ((p.x - c.x) as i64 * pad as i64 / d) as i32, c.y + ((p.y - c.y) as i64 * pad as i64 / d) as i32))
        };
        let r = kind.radius as i64;
        let clear = |p: Pos| taken.iter().all(|&(q, rq)| p.dist2(q) >= (r + rq).pow(2)) && self.can_walk_to(id, p);
        if let Some(p) = out(u.pos).filter(|&p| dist_to_rect(p, rect) <= pad as i64 + SUB as i64 && clear(p)) {
            return Some(p);
        }
        let map = &self.world.map;
        let middle = Pos::new(map.width() as i32 * TILE / 2, map.height() as i32 * TILE / 2);
        let home = self.start_middle(u.owner);
        // The tiles round it that the unit can stand on, and on each the nearest place to it
        // that's against the rectangle. (A sub-pixel in from the tile's edges, where a place
        // would be on the next tile too.)
        let n = if kind.flies() { 0 } else { kind.clearance() };
        let (tx0, ty0, tx1, ty1) = (x0.div_euclid(TILE), y0.div_euclid(TILE), (x1 - 1).div_euclid(TILE), (y1 - 1).div_euclid(TILE));
        let mut best: Option<((i64, i64, i64), Pos)> = None;
        for ty in ty0 - n - 1..=ty1 + n + 1 {
            for tx in tx0 - n - 1..=tx1 + n + 1 {
                if (tx0 - n..=tx1 + n).contains(&tx) && (ty0 - n..=ty1 + n).contains(&ty) {
                    continue;
                }
                let on = |p: Pos| Pos::new(p.x.clamp(tx * TILE + 1, (tx + 1) * TILE - 1), p.y.clamp(ty * TILE + 1, (ty + 1) * TILE - 1));
                // (Off a corner, a big one can't stand near enough to be against it.)
                let Some(p) = out(on(u.pos)).map(on).filter(|&p| dist_to_rect(p, rect) <= pad as i64 + SUB as i64 && clear(p)) else { continue };
                let key = (p.dist2(u.pos), p.dist2(middle), p.dist2(home));
                if best.is_none_or(|(k, _)| key < k) {
                    best = Some((key, p));
                }
            }
        }
        best.map(|(_, p)| p)
    }

    /// Whether a worker's right up against a node or a building, or no more than so much
    /// further off. One that has no room anywhere to be (a big one, at a node with others
    /// round it) does with as near as it could walk.
    fn touches(&self, id: u32, rect: (i32, i32, i32, i32), slack: i64) -> bool {
        let Some(u) = self.world.unit(id) else { return false };
        let kind = &self.world.kinds[u.kind];
        let d = dist_to_rect(u.pos, rect) - slack;
        d <= kind.against() as i64 + TOUCH || (d <= reach(kind.radius as i64) && !u.is_moving() && self.place_against(id, rect, &[]).is_none())
    }

    /// Sends a worker right up to a node or a building.
    fn walk_up_to(&mut self, id: u32, rect: (i32, i32, i32, i32)) {
        if let Some(p) = self.place_against(id, rect, &[]) {
            self.world.order_up_to(id, p);
        } else if let Some(u) = self.world.unit(id) {
            let p = approach_point(u.pos, rect, self.world.kinds[u.kind].radius as i64);
            self.world.order_move(&[id], p);
        }
    }

    /// Whether a unit can stand at a place and walk there from where it is: the place is
    /// on open ground (both tiles', if it's on the line between two), the same stretch
    /// of it as the unit is on. One that flies can, anywhere.
    fn can_walk_to(&self, id: u32, p: Pos) -> bool {
        let Some(u) = self.world.unit(id) else { return false };
        let kind = &self.world.kinds[u.kind];
        if kind.flies() {
            return true;
        }
        let layer = &self.world.layers[kind.layer];
        // The ground it's on: where it's been pushed off any, the nearest.
        let (ux, uy) = u.pos.tile();
        let Some(ground) = layer.ground(ux, uy).or_else(|| layer.open_near(u.pos, &[]).and_then(|(tx, ty)| layer.ground(tx, ty))) else { return false };
        tiles_of(p).all(|(tx, ty)| layer.ground(tx, ty) == Some(ground))
    }

    /// The place a worker takes to stand and gather at a node: of the node's standing
    /// spots (`standing_spots`), one it can walk to that overlaps no place another worker
    /// has taken, at this node or the next. Of several it's the nearest the worker, then
    /// the nearest the middle of the map, then the nearest its side's start. (Only two
    /// places as far from all three are left to the order they're listed in: a worker,
    /// its start and the middle of the map all on the line through a node's middle.)
    fn standing_spot(&self, id: u32, node: usize) -> Option<Pos> {
        let u = self.world.unit(id)?;
        let kind = &self.world.kinds[u.kind];
        let r = kind.radius as i64;
        let (nx, ny, nw, nh) = self.nodes[node].rect;
        let rect = (nx * TILE, ny * TILE, nw * TILE, nh * TILE);
        let near = reach(r) + 4 * TILE as i64;
        let taken: Vec<(Pos, i64)> = self
            .spots
            .iter()
            .filter(|&(&w, &(n, p))| w != id && dist_to_rect(p, rect) <= near && matches!(self.tasks.get(&w), Some(Task::Gather { node: Some(m), .. }) if *m == n))
            .filter_map(|(&w, &(_, p))| Some((p, self.world.kinds[self.world.unit(w)?.kind].radius as i64)))
            .collect();
        let map = &self.world.map;
        let middle = Pos::new(map.width() as i32 * TILE / 2, map.height() as i32 * TILE / 2);
        let home = self.start_middle(u.owner);
        self.standing_spots(node, u.kind)
            .into_iter()
            .filter(|&p| self.can_walk_to(id, p))
            .filter(|p| taken.iter().all(|&(q, rq)| p.dist2(q) >= (r + rq) * (r + rq)))
            .min_by_key(|p| (u.pos.dist2(*p), p.dist2(middle), p.dist2(home)))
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
                let Some((n, spot)) = picked else {
                    self.tasks.insert(id, Task::Gather { resource, node: None, phase: GatherPhase::ToNode { waited: 0 } });
                    return;
                };
                // Head there from the next tick. If it's matter standing in for energy,
                // the worker checks for energy again after each load.
                self.nodes[n].assigned += 1;
                // Its place there is its own, and the places of workers gone elsewhere are free.
                let tasks = &self.tasks;
                self.spots.retain(|w, (m, _)| *w != id && matches!(tasks.get(w), Some(Task::Gather { node: Some(k), .. }) if k == m));
                if let Some(p) = spot {
                    self.spots.insert(id, (n, p));
                }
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
        let pos = self.world.unit(id).unwrap().pos;
        let moving = self.world.unit(id).unwrap().is_moving();
        let set = |g: &mut Game, phase: GatherPhase| {
            g.tasks.insert(id, Task::Gather { resource: g.nodes[node].resource, node: Some(node), phase });
        };
        // Its own place to stand there, if it gathers standing.
        let spot = self.spots.get(&id).filter(|s| s.0 == node).map(|s| s.1);
        let at_node = |slack: i64| self.touches(id, rect, slack) || spot.is_some_and(|s| pos.dist(s) <= AT_SPOT);
        if let Some(s) = spot
            && !self.can_walk_to(id, s)
        {
            // A building has gone up on its place or across its way there: it lets
            // go, and picks again.
            self.leave_gathering(id);
            self.tasks.insert(id, Task::Gather { resource, node: None, phase: GatherPhase::ToNode { waited: 0 } });
            return;
        }
        match phase {
            GatherPhase::ToNode { waited } => {
                // (One with a place of its own there walks until it's there: it can walk to it,
                // and no worker of its side's keeps it out. Fighters standing round it can, and
                // then it gathers from where it's got to, and goes on walking.)
                if !at_node(if spot.is_some() && waited > 10 * TICKS_PER_SECOND { PUSHED } else { 0 }) {
                    if spot.is_none() && waited > 10 * TICKS_PER_SECOND {
                        // Can't get there: pick again.
                        self.nodes[node].assigned = self.nodes[node].assigned.saturating_sub(1);
                        self.tasks.insert(id, Task::Gather { resource, node: None, phase: GatherPhase::ToNode { waited: 0 } });
                        return;
                    }
                    if !moving {
                        match spot {
                            Some(s) => self.world.order_chase(id, s),
                            None => self.walk_up_to(id, rect),
                        }
                    }
                    set(self, GatherPhase::ToNode { waited: waited + 1 });
                    return;
                }
                match spec.deposit {
                    Deposit::Instant => {
                        if n.harvesters < spec.max_per_node {
                            // It gathers from here on. One with a place of its own
                            // there walks on to it as it does.
                            if spot.is_none() {
                                self.world.order_stop(&[id]);
                            }
                            self.nodes[node].harvesters += 1;
                            set(self, GatherPhase::Harvesting);
                        } else {
                            self.try_other_node(id, node, waited, resource);
                        }
                    }
                    Deposit::CarryBack => {
                        let inside_building = spec.inside;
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
                set(self, GatherPhase::ToDropoff { carrying_milli: take, held: 0 });
            }
            GatherPhase::ToDropoff { carrying_milli, held } => {
                let Some(drop) = self.nearest_dropoff(owner, pos, self.nodes[node].resource) else {
                    set(self, GatherPhase::ToDropoff { carrying_milli, held: 0 });
                    return;
                };
                let b = self.building(drop).unwrap();
                let k = &self.building_kinds[b.kind];
                let brect = (b.x * TILE, b.y * TILE, k.w * TILE, k.h * TILE);
                // (Its side's fighters, standing against the wall, can keep it a pixel or two short
                // for as long as they stand there. Then it unloads from where it's got to.)
                let kept_off = dist_to_rect(pos, brect) <= reach(self.world.kinds[ukind].radius as i64);
                if !self.touches(id, brect, 0) && !(kept_off && held >= KEPT_OFF) {
                    set(self, GatherPhase::ToDropoff { carrying_milli, held: if kept_off { held + 1 } else { 0 } });
                    if !self.world.unit(id).unwrap().is_moving() {
                        self.walk_up_to(id, brect);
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
                if !at_node(PUSHED) {
                    self.nodes[node].harvesters = self.nodes[node].harvesters.saturating_sub(1);
                    set(self, GatherPhase::ToNode { waited: 0 });
                    return;
                }
                // Short of its own place, or pushed off it: it goes back, gathering still.
                if let Some(s) = spot
                    && !moving
                    && pos.dist(s) > AT_SPOT
                {
                    self.world.order_chase(id, s);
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

/// The tiles a point is in: one, or both where it's exactly on the line between two,
/// or all four at a corner.
fn tiles_of(p: Pos) -> impl Iterator<Item = (i32, i32)> {
    let (tx, ty) = p.tile();
    let (west, north) = (p.x.rem_euclid(TILE) == 0, p.y.rem_euclid(TILE) == 0);
    [((tx, ty), true), ((tx - 1, ty), west), ((tx, ty - 1), north), ((tx - 1, ty - 1), west && north)].into_iter().filter(|t| t.1).map(|t| t.0)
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

    /// A side over its supply limit can still make what takes no supply: one that
    /// has lost its Overlords can make another, and then the rest.
    #[test]
    fn a_unit_that_takes_no_supply_starts_over_the_limit() {
        let mut g = Game::demo();
        rich(&mut g, 2);
        g.step();
        let drone = g.unit_kind_index(1, "drone").unwrap();
        let overlord = g.unit_kind_index(1, "overlord").unwrap();
        let hatch = g.buildings.iter().find(|b| b.owner == 2).unwrap().id;
        assert_eq!(g.units[overlord].supply2, 0);
        let gone: Vec<u32> = g.world.units.iter().filter(|u| u.owner == 2 && u.kind == overlord).map(|u| u.id).collect();
        for id in gone {
            g.kill_unit(id);
        }
        let at = g.start_middle(2);
        for _ in 0..3 {
            g.spawn_unit(2, drone, at);
        }
        g.step();
        let p = g.player(2);
        assert!(p.supply_used2 > p.supply_cap2, "{} of {}", p.supply_used2, p.supply_cap2);

        g.queue_train(hatch, drone, Some(Resource::Matter)).unwrap();
        g.queue_train(hatch, overlord, None).unwrap();
        for _ in 0..60 * TICKS_PER_SECOND {
            g.step();
        }
        assert_eq!(g.count_units(2, overlord), 1);
        assert_eq!(g.count_units(2, drone), 8, "and with its supply, the Drone that waited");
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

    /// Henry, 2026-12-19: "you're supposed to pay for it when you place it". The
    /// card and the bots ask `check_build` first; an order that doesn't is
    /// refused all the same, instead of sending a worker to wait for money.
    #[test]
    fn a_building_cant_be_ordered_without_the_money_for_it() {
        let mut g = Game::demo();
        g.step();
        let depot = g.building_kind_index(0, "supply_depot").unwrap();
        let cost = g.building_kinds[depot].cost.matter as u64;
        let (x, y) = spot(&g, 1, depot);
        g.player_mut(1).matter_milli = (cost - 1) * MILLI;
        assert!(matches!(g.order_build(1, depot, x, y), Err(Refusal::CantAfford)));
        assert!(g.tasks.values().all(|t| !matches!(t, Task::Build { .. })), "no worker was sent");
        // Enough for one and not two: the first is promised, so the second is refused.
        g.player_mut(1).matter_milli = (2 * cost - 1) * MILLI;
        g.order_build(1, depot, x, y).unwrap();
        let (x2, y2) = (0..g.world.map.width() as i32).flat_map(|x| (0..g.world.map.height() as i32).map(move |y| (x, y))).find(|&(a, b)| (a - x).abs() + (b - y).abs() > 6 && g.can_place(1, depot, a, b)).expect("a second spot");
        assert!(matches!(g.order_build(1, depot, x2, y2), Err(Refusal::CantAfford)));
        assert_eq!(g.tasks.values().filter(|t| matches!(t, Task::Build { .. })).count(), 1);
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
                        let near = g.world.kinds[u.kind].against() as i64 + TOUCH;
                        let d = dist_to_rect(u.pos, (x * TILE, y * TILE, w * TILE, h * TILE));
                        // (Checked after the movement step, so allow one tick's push.)
                        assert!(d <= near + PUSHED + 4 * SUB as i64, "a Drone harvesting from afar: {} px away where {} is near, tick {}", d / SUB as i64, near / SUB as i64, g.world.tick);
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

    /// A worker that carries loads works right at its patch, and brings them right to the
    /// building that takes them in.
    #[test]
    fn a_worker_works_and_unloads_right_up_against_things() {
        for (name, mut g, _) in maps_with_twins() {
            let near = |g: &Game, id: u32, r: (i32, i32, i32, i32)| {
                let u = g.world.unit(id).unwrap();
                dist_to_rect(u.pos, (r.0 * TILE, r.1 * TILE, r.2 * TILE, r.3 * TILE)) - g.world.kinds[u.kind].radius as i64
            };
            let (mut worked, mut unloaded) = (0, 0);
            for _ in 0..60 * TICKS_PER_SECOND {
                let before = g.tasks.clone();
                let halls: Vec<(u8, (i32, i32, i32, i32))> = g.buildings.iter().map(|b| (b.owner, (b.x, b.y, g.building_kinds[b.kind].w, g.building_kinds[b.kind].h))).collect();
                let at: BTreeMap<u32, i64> = g.world.units.iter().map(|u| (u.id, halls.iter().filter(|h| h.0 == u.owner).map(|h| near(&g, u.id, h.1)).min().unwrap())).collect();
                g.step();
                for (id, t) in &g.tasks {
                    let was = before.get(id);
                    if let Task::Gather { node: Some(n), phase: GatherPhase::Working { .. }, .. } = t {
                        let d = near(&g, *id, g.nodes[*n].rect);
                        assert!(d <= 10 * SUB as i64, "{name}: worker {id} works from {} px off", d / SUB as i64);
                        worked += 1;
                    }
                    if matches!(was, Some(Task::Gather { phase: GatherPhase::ToDropoff { .. }, .. })) && matches!(t, Task::Gather { phase: GatherPhase::ToNode { .. }, .. }) {
                        assert!(at[id] <= 10 * SUB as i64, "{name}: worker {id} unloads from {} px off", at[id] / SUB as i64);
                        unloaded += 1;
                    }
                }
            }
            assert!(worked > 100 && unloaded > 10, "{name}: {worked} and {unloaded}");
        }
    }

    /// A side's own fighters crowded round its hall and its patches don't stop its workers for
    /// good: each brings its load in, or gathers, from where it's got to.
    #[test]
    fn fighters_standing_about_dont_stop_the_workers() {
        for (test, fighter) in [(TestFaction::Terran, "marine"), (TestFaction::Zerg, "zergling")] {
            let faction = test as usize;
            for dir in 0..8 {
                let mut g = Game::test_match(&[test, test]);
                let hall = g.buildings.iter().find(|b| b.owner == 1).unwrap();
                let centre = g.building_center(hall);
                let middle = |n: &Node| Pos::new((2 * n.rect.0 + n.rect.2) * TILE / 2, (2 * n.rect.1 + n.rect.3) * TILE / 2);
                let patch = g.nodes.iter().filter(|n| n.resource == Resource::Matter).map(middle).min_by_key(|p| p.dist(centre)).unwrap();
                let kind = g.unit_kind_index(faction, fighter).unwrap();
                for at in [centre, patch] {
                    let (dx, dy) = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)][dir];
                    let from = Pos::new(at.x + dx * 6 * TILE, at.y + dy * 6 * TILE);
                    let ids: Vec<u32> = (0..30).map(|i| g.spawn_unit(1, kind, Pos::new(from.x + (i % 6 - 3) * TILE / 2, from.y + (i / 6 - 2) * TILE / 2))).collect();
                    g.world.order_move(&ids, at);
                }
                let mut stuck: BTreeMap<u32, u32> = BTreeMap::new();
                for _ in 0..60 * TICKS_PER_SECOND {
                    g.step();
                    for (id, t) in &g.tasks {
                        let waits = matches!(t, Task::Gather { phase: GatherPhase::ToDropoff { held, .. }, .. } if *held > 0) || matches!(t, Task::Gather { phase: GatherPhase::ToNode { waited }, .. } if *waited > 15 * TICKS_PER_SECOND);
                        let n = stuck.entry(*id).or_default();
                        *n = if waits { *n + 1 } else { 0 };
                        assert!(*n <= 2 * TICKS_PER_SECOND, "{fighter}s from {dir}: worker {id} is kept from {t:?}");
                    }
                }
            }
        }
    }

    /// Two workers that would wait for each other don't take one patch with others free beside
    /// it, however near it is: four that load slowly have four patches. (The Hauler as it was
    /// until 2026-12-24, 12 a trip in 5.5 seconds. With 10 in 3.92 it's done in about the time
    /// it walks, and two at a near patch hardly wait.)
    #[test]
    fn slow_loaders_dont_queue_with_patches_free() {
        // (Work and walk in ticks, at 4 px a tick: nothing to wait for if the walk's as long.)
        let px = SUB as i64;
        assert_eq!(queueing(48, 100 * px, 4 * px), 0);
        assert_eq!(queueing(50, 100 * px, 4 * px), 0);
        // (Two that work 100 and walk 50 bring in 1/100 a tick and not 2/150: the second a
        // 300th, as at a patch with trips of 300 ticks, and so 150 more, 300 px each way.)
        assert_eq!(queueing(100, 100 * px, 4 * px), 300 * px);
        let deck = (0..).map(crate::cards::Deck::drafted).find(|d| d.worker == "hauler").unwrap();
        let mut team = crate::cards::faction(&deck).unwrap();
        let hauler = team.units.iter_mut().find(|u| u.id == "hauler").unwrap();
        for a in &mut hauler.abilities {
            if let crate::data::Ability::Gather { resource: Resource::Matter, amount, time, .. } = a {
                (*amount, *time) = (Some(12.0), Some(5.5));
            }
        }
        for (name, mut g, _) in maps_with_twins_of(&team.to_toml()) {
            for _ in 0..60 * TICKS_PER_SECOND {
                g.step();
                let most = g.nodes.iter().map(|n| n.assigned).max().unwrap();
                assert!(most <= 1, "{name}: {most} at a patch at {} s", g.world.tick / TICKS_PER_SECOND as u64);
            }
            assert_eq!(g.nodes.iter().filter(|n| n.assigned == 1).count(), 8, "{name}: all eight at work");
        }
    }

    /// A patch as near the middle of the hall beside it as of the one above it is as long a walk
    /// to unload from as its twin is: with the whole turned over, east to west and north to
    /// south, the answer's the same.
    #[test]
    fn a_patch_between_two_halls_is_as_far_from_them_as_its_twin() {
        // (Halls four tiles by three, five tiles west of the patch and five north of it.)
        let hall = |mx: i32, my: i32| (Pos::new(mx * TILE, my * TILE), ((mx - 2) * TILE, my * TILE - 3 * TILE / 2, 4 * TILE, 3 * TILE));
        let patch = Pos::new(20 * TILE, 20 * TILE);
        let ways = [(1, 1), (-1, 1), (1, -1), (-1, -1)].map(|(x, y)| nearest_middle(&[hall(20 - 5 * x, 20), hall(20, 20 - 5 * y)], patch));
        assert_eq!(ways, [Some((5 * TILE as i64, 3 * TILE as i64)); 4]);
    }

    /// Every sort of worker that carries matter keeps bringing it in, on every map, the wide
    /// ones that fly too.
    #[test]
    fn every_worker_that_carries_brings_loads_in() {
        let decks = ["hauler", "runner"].map(|w| (0..).map(crate::cards::Deck::drafted).find(|d| d.worker == w).unwrap());
        let mut teams: Vec<String> = decks.iter().map(|d| crate::cards::faction(d).unwrap().to_toml()).collect();
        teams.extend([crate::test_factions::TERRAN_TOML, include_str!("../../../data/teams/skyfleet.toml"), include_str!("../../../data/teams/covenant.toml")].map(String::from));
        let mut widest = 0;
        for text in &teams {
            for (name, mut g, twin) in maps_with_twins_of(text) {
                let kind = worker_kind(&g);
                let spec = g.units[kind].gather.iter().find(|s| s.resource == Resource::Matter).unwrap();
                if spec.deposit != Deposit::CarryBack {
                    continue;
                }
                widest = widest.max(g.world.kinds[kind].radius);
                let ids = crowd(&mut g, &twin, 6, Resource::Matter);
                let mut loads: BTreeMap<u32, u32> = BTreeMap::new();
                for _ in 0..90 * TICKS_PER_SECOND {
                    let carried: Vec<u32> = g.tasks.iter().filter(|(_, t)| matches!(t, Task::Gather { phase: GatherPhase::ToDropoff { .. }, .. })).map(|(id, _)| *id).collect();
                    g.step();
                    for id in carried {
                        if !matches!(g.tasks.get(&id), Some(Task::Gather { phase: GatherPhase::ToDropoff { .. }, .. })) {
                            *loads.entry(id).or_default() += 1;
                        }
                    }
                }
                for id in ids.into_iter().flat_map(|(a, b)| [a, b]) {
                    let n = loads.get(&id).copied().unwrap_or(0);
                    assert!(n >= 4, "{} on {name}: worker {id} brought in {n} loads in a minute and a half", g.world.kinds[kind].id);
                }
            }
        }
        assert!(widest > TILE / 2, "none was a tile wide: {} px", widest / SUB);
    }

    #[test]
    fn a_worker_that_gathers_inside_does_so_in_any_of_its_sides_buildings_on_nodes() {
        // Henry, 2026-12-18: "every worker with the collection type can gather inside
        // every building with the building type. there's no need for a wire." A second
        // building on energy nodes, which no gather ability names.
        use crate::test_factions::{TERRAN_TOML, ZERG_TOML};
        let mut terran = Faction::parse(TERRAN_TOML).unwrap();
        let mut well = terran.building("refinery").unwrap().clone();
        well.id = "well".into();
        well.name = "Well".into();
        terran.buildings.push(well);
        let mut g = Game::on_demo_map_with(vec![terran, Faction::parse(ZERG_TOML).unwrap()], &[0, 1]);
        g.step();
        let well = g.building_kind_index(0, "well").unwrap();
        let b = put(&mut g, 1, well);
        let node = g.building(b).unwrap().node.expect("on an energy node");
        let scv = g.unit_kind_index(0, "scv").unwrap();
        let (sx, sy) = g.start_tile(1).unwrap();
        let id = g.world.spawn(scv, 1, Pos::tile_center(sx, sy));
        g.jobs.insert(id, Resource::Energy);
        g.tasks.insert(id, Task::Idle);
        let before = g.nodes[node].remaining_milli;
        let mut inside = false;
        for _ in 0..30 * TICKS_PER_SECOND {
            g.step();
            inside |= g.building(b).unwrap().inside == Some(id);
        }
        assert!(inside, "the SCV never went inside the Well");
        assert!(g.nodes[node].remaining_milli < before, "nothing was gathered from the Well's node");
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

    /// Each of the game's maps, Terran against Terran with nobody playing, and
    /// what turns a place into its twin on the other side: Two fronts is
    /// mirrored west to east, and the rest are turned half way round.
    fn maps_with_twins() -> Vec<Twinned> {
        maps_with_twins_of(crate::test_factions::TERRAN_TOML)
    }

    /// A map's name, a game on it, and what turns a place into its twin.
    type Twinned = (&'static str, Game, Box<dyn Fn(Pos) -> Pos>);

    /// The same, with both sides a team of one's choosing.
    fn maps_with_twins_of(team: &str) -> Vec<Twinned> {
        MAPS.iter()
            .map(|(name, text, resources)| {
                let g = Game::on_map_with(text, resources, vec![Faction::parse(team).unwrap()], &[0, 0]).unwrap();
                let (w, h) = (g.world.map.width() as i32 * TILE, g.world.map.height() as i32 * TILE);
                let homes = [1u8, 2].map(|p| g.building_center(g.buildings.iter().find(|b| b.owner == p).unwrap()));
                let mirrored = homes[0].y == homes[1].y;
                let twin: Box<dyn Fn(Pos) -> Pos> = Box::new(move |p| Pos::new(w - p.x, if mirrored { p.y } else { h - p.y }));
                (*name, g, twin)
            })
            .collect()
    }

    /// A unit made in a building on the line through the middle of a map comes
    /// out on its own side's side of it, whichever side's it is.
    ///
    /// A unit that needs room round it can't stand beside a building, so it
    /// comes out on the nearest tile it can stand on, and of two as near and as
    /// near the middle of the map it took the north-western. A building on the
    /// middle line has two such tiles, each the other's twin. A Hatchery on the
    /// base in the middle of Two fronts put its Hydralisks out west of the line
    /// for both sides, 13 minutes into a match (maps/README.md, "Found while
    /// drawing them", 3r).
    #[test]
    fn a_unit_made_on_the_middle_line_comes_out_on_its_own_sides_side() {
        let (mut needing_room, mut on_the_line) = (0, 0);
        for ((name, mut g1, twin), (_, mut g2, _)) in maps_with_twins_of(crate::test_factions::ZERG_TOML).into_iter().zip(maps_with_twins_of(crate::test_factions::ZERG_TOML)) {
            let (w, h) = (g1.world.map.width() as i32, g1.world.map.height() as i32);
            let hall = g1.buildings.iter().find(|b| b.owner == 1).unwrap().kind;
            let (kw, kh) = (g1.building_kinds[hall].w, g1.building_kinds[hall].h);
            let mirrored = twin(Pos::new(0, 0)).y == 0;
            // One side's on the map's middle column, and the other's where
            // its twin is: the same tiles, on a map that's mirrored.
            let x = w / 2 - kw / 2;
            let twin_y = |y: i32| if mirrored { y } else { h - y - kh };
            let Some(y) = (0..h).find(|&y| g1.can_place(1, hall, x, y) && g2.can_place(2, hall, x, twin_y(y))) else { continue };
            let (b1, b2) = (g1.add_building(hall, 1, x, y, true), g2.add_building(hall, 2, x, twin_y(y), true));
            let (b1, b2) = (g1.building_index(b1).unwrap(), g2.building_index(b2).unwrap());
            for kind in (0..g1.world.kinds.len()).filter(|&k| g1.world.kinds[k].mask != 0) {
                let (out_1, out_2) = (g1.way_out(b1, kind, None), g2.way_out(b2, kind, None));
                assert_eq!(twin(out_1), out_2, "{name}: where a {} comes out of a building on the middle line, and its twin", g1.world.kinds[kind].id);
                needing_room += g1.ways_out(b1, kind, None).is_empty() as u32;
                on_the_line += (twin(out_1).tile() != out_1.tile() && twin(out_1).y == out_1.y) as u32;
            }
        }
        assert!(needing_room > 0 && on_the_line > 0, "no unit that needs room came out of a building on a middle line");
    }

    /// A unit sent to a place it can't stand goes where its twin on the other
    /// side would, and to the side of the place its own group is on.
    ///
    /// It went to the first open tile found looking east, then west, south and
    /// north. The middle of a main building is in the eastern of its two middle
    /// columns, so everything sent at one ended against its east wall: on Two
    /// fronts that's among the workers at the west base and behind the building
    /// at the east one (maps/README.md, "Found while drawing them", 3l).
    #[test]
    fn a_unit_sent_where_it_cant_stand_goes_where_its_twin_would() {
        for (name, g, twin) in maps_with_twins() {
            let layer = &g.world.layers[g.world.kinds[g.world.units[0].kind].layer];
            let tile_twin = |t: (i32, i32)| twin(Pos::tile_center(t.0, t.1)).tile();
            let hall = g.buildings.iter().find(|b| b.owner == 1).unwrap();
            let k = &g.building_kinds[hall.kind];
            let mid = g.building_center(hall);
            // Places in start 1's main building: its middle, and each tile's.
            let mut places = vec![mid];
            places.extend((hall.y..hall.y + k.h).flat_map(|y| (hall.x..hall.x + k.w).map(move |x| Pos::tile_center(x, y))));
            // Sent from eight sides, from nowhere in particular, and as a pair.
            let around: Vec<Pos> = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)].iter().map(|&(dx, dy)| Pos::new(mid.x + dx * 7 * TILE + 300, mid.y + dy * 6 * TILE - 170)).collect();
            let mut groups: Vec<Vec<Pos>> = around.iter().map(|p| vec![*p]).collect();
            groups.push(Vec::new());
            groups.push(vec![around[0], around[4]]);
            for at in &places {
                assert!(!layer.open_at(*at), "{name}: {at:?} is in a building");
                for from in &groups {
                    let here = layer.open_near(*at, from).unwrap();
                    let there = layer.open_near(twin(*at), &from.iter().map(|p| twin(*p)).collect::<Vec<_>>()).unwrap();
                    assert!(layer.open(here.0, here.1) && layer.open(there.0, there.1), "{name}: {at:?} from {from:?}");
                    assert_eq!(tile_twin(here), there, "{name}: sent to {at:?} from {from:?}, and the twins of both");
                }
            }
            // Sent at the building's middle from the west, it's a tile on the
            // building's west half; from the east, one on its east half.
            let west = layer.open_near(mid, &[around[3]]).unwrap();
            let east = layer.open_near(mid, &[around[4]]).unwrap();
            assert!(Pos::tile_center(west.0, west.1).x < mid.x && Pos::tile_center(east.0, east.1).x > mid.x, "{name}: {west:?} and {east:?} about {mid:?}");
            // A place a unit can stand is where it goes.
            let beside = layer.open_near(mid, &[]).unwrap();
            assert_eq!(layer.open_near(Pos::tile_center(beside.0, beside.1), &around), Some(beside), "{name}");
        }
    }

    /// A unit that turns into one too big for where it stands steps the way its
    /// twin on the other side would. One on the map's diagonal has two tiles as
    /// near, and as near the middle of the map: it took the first by the
    /// compass, and a match on Causeways parted from its own image there.
    #[test]
    fn a_unit_that_grows_steps_aside_as_its_twin_would() {
        let mut stepped = 0;
        for (name, g, twin) in maps_with_twins_of(crate::test_factions::ZERG_TOML).into_iter().filter(|(name, ..)| matches!(*name, "two-fronts" | "causeways")) {
            let mut w = g.world;
            let kinds = &w.kinds;
            let walks = |k: &usize| !kinds[*k].flies();
            let small = (0..kinds.len()).filter(walks).min_by_key(|&k| kinds[k].clearance()).unwrap();
            let big = (0..kinds.len()).filter(walks).max_by_key(|&k| kinds[k].clearance()).unwrap();
            assert!(kinds[big].clearance() > kinds[small].clearance());
            let (little, large) = (w.kinds[small].layer, w.kinds[big].layer);
            for y in 0..w.map.height() as i32 {
                for x in 0..w.map.width() as i32 {
                    let at = Pos::tile_center(x, y);
                    if !w.layers[little].open(x, y) || w.layers[large].open(x, y) || !w.layers[little].open_at(twin(at)) {
                        continue;
                    }
                    let ids = [w.spawn(small, 1, at), w.spawn(small, 2, twin(at))];
                    let [a, b] = ids.map(|id| {
                        w.set_kind(id, big);
                        w.unit(id).unwrap().pos
                    });
                    assert_eq!(twin(a), b, "{name}: where the one at {at:?} went, and its twin");
                    stepped += (a != at) as u32;
                }
            }
        }
        assert!(stepped > 100, "only {stepped} units had to step aside");
    }

    /// Of two ways as long as each other, a unit takes the one its twin on the
    /// other side would: the way that keeps nearer where it's going, then the
    /// one it's nearer already. It was the first by the compass, east before
    /// south before west before north, which is one way round for one side and
    /// the other way round for its twin.
    ///
    /// Tried on the maps whose ground is exactly its own image: Two fronts,
    /// mirrored, and Causeways, turned half way round. (On the other turned
    /// maps a cliff that faces north has no row of rock and its twin, facing
    /// south, has one, so a way round one isn't a way round the other:
    /// maps/README.md, "Found while drawing them", 1.)
    #[test]
    fn a_unit_takes_the_way_its_twin_would() {
        use crate::terrain::{downhill_toward, flow_field};
        let mut tried = Vec::new();
        for (name, g, twin) in maps_with_twins() {
            let layer = &g.world.layers[g.world.kinds[g.world.units[0].kind].layer];
            let tile_twin = |t: (i32, i32)| twin(Pos::tile_center(t.0, t.1)).tile();
            let (w, h) = (g.world.map.width() as i32, g.world.map.height() as i32);
            let own_image = (0..h).all(|y| {
                (0..w).all(|x| {
                    let t = tile_twin((x, y));
                    layer.open(x, y) == layer.open(t.0, t.1)
                })
            });
            if !own_image {
                continue;
            }
            tried.push(name);
            // Places spread over the map that a unit can stand on.
            let spread = |every: (i32, i32), off: (i32, i32)| -> Vec<(i32, i32)> {
                (0..h).filter(|y| y % every.1 == off.1).flat_map(|y| (0..w).filter(move |x| x % every.0 == off.0).map(move |x| (x, y))).filter(|&(x, y)| layer.open(x, y)).collect()
            };
            let (goals, starts) = (spread((31, 23), (7, 5)), spread((9, 7), (4, 3)));
            assert!(goals.len() >= 6 && starts.len() >= 60, "{name}: {} goals, {} starts", goals.len(), starts.len());
            let mut forks = 0;
            for &goal in &goals {
                let (field, field_twin) = (flow_field(layer, goal), flow_field(layer, tile_twin(goal)));
                let to = Pos::tile_center(goal.0, goal.1);
                for &start in &starts {
                    // (A unit a little off the middle of its tile.)
                    let from = Pos::new(start.0 * TILE + TILE / 2 + 700, start.1 * TILE + TILE / 2 - 450);
                    let (mut at, mut at_twin) = (start, tile_twin(start));
                    for _ in 0..600 {
                        let next = downhill_toward(layer, &field, at.0, at.1, &[to, from]);
                        let next_twin = downhill_toward(layer, &field_twin, at_twin.0, at_twin.1, &[twin(to), twin(from)]);
                        assert_eq!(next.map(tile_twin), next_twin, "{name}: from {start:?} to {goal:?}, at {at:?}");
                        let Some(next) = next else { break };
                        // (How many ways on were as short: a fork.)
                        let least = field[(next.1 * w + next.0) as usize];
                        let ways = crate::terrain::NEIGHBOURS.iter().filter(|&&(dx, dy, _)| crate::terrain::step_ok(layer, at.0, at.1, dx, dy) && field[((at.1 + dy) * w + at.0 + dx) as usize] == least).count();
                        forks += (ways > 1) as u32;
                        (at, at_twin) = (next, next_twin.unwrap());
                    }
                }
            }
            assert!(forks > 0, "{name}: no walk came to a fork, so nothing was tried");
        }
        assert_eq!(tried, ["two-fronts", "causeways"], "the maps whose ground is its own image");
    }

    /// The worker sent to put up a building is the one nearest the middle of
    /// where it'll stand, not the one nearest its north-west tile.
    #[test]
    fn the_worker_nearest_a_buildings_middle_puts_it_up() {
        let mut g = Game::demo();
        rich(&mut g, 1);
        let depot = g.building_kind_index(0, "command_center").unwrap();
        let scv = g.world.units.iter().find(|u| u.owner == 1).unwrap().kind;
        let (bw, bh) = (g.building_kinds[depot].w, g.building_kinds[depot].h);
        assert_eq!((bw, bh), (4, 3));
        // An open spot out in the map, well away from both mains.
        let (x, y) = (20..70).flat_map(|y| (20..70).map(move |x| (x, y))).find(|&(x, y)| (y - 3..y + bh + 3).all(|ty| (x - 6..x + bw + 6).all(|tx| g.world.layers[g.world.kinds[scv].layer].open(tx, ty))) && g.can_place(1, depot, x, y)).expect("an open spot");
        // One worker three tiles west of the building's north-west tile, and
        // one a tile and a half east of its east wall, level with its middle.
        let near_corner = g.world.spawn(scv, 1, Pos::new((x - 3) * TILE + TILE / 2, y * TILE + TILE / 2));
        let near_middle = g.world.spawn(scv, 1, Pos::new((x + bw + 1) * TILE + TILE / 2, y * TILE + bh * TILE / 2));
        let corner = Pos::tile_center(x, y);
        let middle = Pos::new(x * TILE + bw * TILE / 2, y * TILE + bh * TILE / 2);
        let at = |id: u32| g.world.unit(id).unwrap().pos;
        assert!(at(near_corner).dist(corner) < at(near_middle).dist(corner) && at(near_middle).dist(middle) < at(near_corner).dist(middle));
        assert_eq!(g.order_build(1, depot, x, y), Ok(near_middle));
    }

    /// A side's first units each start on a tile of their own, the two sides'
    /// as each other's twins, and with nobody playing they stay twins: every
    /// worker is where its twin is, tick for tick, and both sides have
    /// gathered the same.
    ///
    /// The four first workers all started on one tile and were split apart
    /// along a direction set by their numbers, the same way up by the compass
    /// for both sides. On a map turned half way round that isn't the same thing
    /// at both starts, and start 2's side was one load of 8 ahead at 20, 30, 60
    /// and 100 seconds on the demo map and on Mesa (maps/README.md, "Found
    /// while drawing them", 3, "Known").
    #[test]
    fn a_sides_first_units_start_and_stay_as_their_twins() {
        use crate::test_factions::{TERRAN_TOML, ZERG_TOML};
        let both = maps_with_twins_of(TERRAN_TOML).into_iter().map(|m| ("Terran", m)).chain(maps_with_twins_of(ZERG_TOML).into_iter().map(|m| ("Zerg", m)));
        for (team, (map, mut g, twin)) in both {
            let name = format!("{team} on {map}");
            let places = |g: &Game, p: u8| -> Vec<Pos> { g.world.units.iter().filter(|u| u.owner == p).map(|u| u.pos).collect() };
            let ours = places(&g, 1);
            assert!(ours.len() >= 4, "{name}");
            for (i, a) in ours.iter().enumerate() {
                assert!(ours[..i].iter().all(|b| b != a), "{name}: two of a side's first units start at {a:?}");
            }
            for tick in 0..100 * TICKS_PER_SECOND {
                let (ours, theirs) = (places(&g, 1), places(&g, 2));
                assert_eq!(ours.iter().map(|p| twin(*p)).collect::<Vec<_>>(), theirs, "{name}: the two sides' units at tick {tick}");
                assert_eq!(g.player(1).matter_milli, g.player(2).matter_milli, "{name}: matter at tick {tick}");
                g.step();
            }
            assert!(g.player(1).matter_milli > 200 * MILLI, "{name}: something was gathered");
        }
    }

    /// A team's worker: the first of its units that gathers.
    fn worker_kind(g: &Game) -> usize {
        g.units.iter().position(|u| !u.gather.is_empty()).unwrap()
    }

    /// `n` more workers a side, told to gather a resource: one side's on the open
    /// tiles nearest its start, the other's where their twins are. A pair at a time,
    /// so the two of a pair are made one after the other.
    fn crowd(g: &mut Game, twin: &dyn Fn(Pos) -> Pos, n: usize, job: Resource) -> Vec<(u32, u32)> {
        let kind = worker_kind(g);
        let layer = g.world.layers[g.world.kinds[kind].layer].clone();
        let (sx, sy) = g.start_tile(1).unwrap();
        let open = |p: Pos| layer.open_at(p);
        let mut tiles: Vec<(i32, i32)> = (-10..=10).flat_map(|dy| (-10..=10).map(move |dx| (sx + dx, sy + dy))).collect();
        tiles.retain(|&(x, y)| open(Pos::tile_center(x, y)) && open(twin(Pos::tile_center(x, y))));
        tiles.sort_by_key(|&(x, y)| (x - sx).pow(2) + (y - sy).pow(2));
        assert!(tiles.len() >= n, "room for {n} workers round a start");
        tiles[..n]
            .iter()
            .map(|&(x, y)| {
                let p = Pos::tile_center(x, y);
                let pair = (g.world.spawn(kind, 1, p), g.world.spawn(kind, 2, twin(p)));
                for id in [pair.0, pair.1] {
                    g.jobs.insert(id, job);
                    g.tasks.insert(id, Task::Idle);
                }
                pair
            })
            .collect()
    }

    /// Every team with a worker that gathers standing at a node, what it gathers so,
    /// and how many more a side the tests give that job. Matter, forty: Drones (three
    /// to a patch), the Gleaners' Laborers (twelve) and the Swarm's Grubs (two).
    /// Energy, straight from the node, as many as one node takes, since a start has
    /// one or two and a worker with none fills in on matter: Grubs and the Raiders'
    /// Drovers (three), and the Skyfleet's Tenders (two), which fly. (Drones gather
    /// energy so too, at an Extractor.)
    fn standers() -> [(&'static str, &'static str, Resource, usize); 6] {
        use Resource::{Energy, Matter};
        [
            ("Zerg", crate::test_factions::ZERG_TOML, Matter, 40),
            ("Gleaners", include_str!("../../../data/teams/gleaners.toml"), Matter, 40),
            ("Swarm", include_str!("../../../data/teams/swarm.toml"), Matter, 40),
            ("Swarm", include_str!("../../../data/teams/swarm.toml"), Energy, 3),
            ("Raiders", include_str!("../../../data/teams/raiders.toml"), Energy, 3),
            ("Skyfleet", include_str!("../../../data/teams/skyfleet.toml"), Energy, 2),
        ]
    }

    /// Henry, 2026-12-17, of a Drone standing behind two others at a patch that
    /// counted as having room for three: "it should just not get stuck."
    ///
    /// Forty-four workers a side that gather standing at their patches (Drones, three
    /// to a patch, and the Gleaners' Laborers, twelve), on every map, for a minute and
    /// a half. Each with a patch has a place of its own there, within its reach of the
    /// patch and overlapping nobody else's; from taking the patch to gathering it never
    /// stops walking; and it gathers from the tick it's within reach.
    #[test]
    fn a_worker_that_gathers_standing_always_gets_to_its_patch() {
        for (team, text, job, more) in standers() {
            for (map, mut g, twin) in maps_with_twins_of(text) {
                let name = format!("{team} gathering {job:?} on {map}");
                let crowd = crowd(&mut g, &twin, more, job);
                let kind = worker_kind(&g);
                let r = g.world.kinds[kind].radius as i64;
                let spec = g.units[kind].gather.iter().find(|s| s.resource == job).unwrap().clone();
                assert!(spec.deposit == Deposit::Instant && !spec.inside, "{name}: it gathers standing at the node itself");
                let most = spec.max_per_node;
                let mut last: BTreeMap<u32, Pos> = BTreeMap::new();
                let mut still: BTreeMap<u32, u32> = BTreeMap::new();
                let mut longest_still = 0;
                for tick in 0..90 * TICKS_PER_SECOND {
                    g.step();
                    let mut places: Vec<Pos> = Vec::new();
                    for (&id, t) in &g.tasks {
                        let u = g.world.unit(id).unwrap();
                        // (The side's first workers gather matter, some teams' by carrying it.)
                        let Task::Gather { node: Some(n), phase, .. } = t else {
                            last.insert(id, u.pos);
                            still.remove(&id);
                            continue;
                        };
                        if g.units[kind].gather.iter().find(|s| s.resource == g.nodes[*n].resource).unwrap().deposit != Deposit::Instant {
                            continue;
                        }
                        let (x, y, w, h) = g.nodes[*n].rect;
                        let rect = (x * TILE, y * TILE, w * TILE, h * TILE);
                        let &(of, place) = g.spots.get(&id).unwrap_or_else(|| panic!("{name}, tick {tick}: worker {id} has a patch and no place at it"));
                        assert_eq!(of, *n, "{name}, tick {tick}: worker {id}'s place is at another patch");
                        // (Off a corner, half as far again as beside it.)
                        let near = g.world.kinds[kind].against() as i64;
                        assert!(dist_to_rect(place, rect) <= 3 * near / 2, "{name}, tick {tick}: worker {id}'s place is out of reach of its patch");
                        assert!(places.iter().all(|q| q.dist2(place) >= 4 * r * r), "{name}, tick {tick}: worker {id}'s place overlaps another's");
                        places.push(place);
                        match phase {
                            GatherPhase::ToNode { .. } => {
                                // (Looked at after it's walked this tick: a step inside its reach at most.)
                                assert!(dist_to_rect(u.pos, rect) > near + TOUCH - 2 * g.world.kinds[kind].speed as i64, "{name}, tick {tick}: worker {id} is at its patch and not gathering");
                                if last.get(&id) == Some(&u.pos) {
                                    let s = still.entry(id).or_default();
                                    *s += 1;
                                    longest_still = longest_still.max(*s);
                                } else {
                                    still.remove(&id);
                                }
                            }
                            _ => {
                                still.remove(&id);
                            }
                        }
                        last.insert(id, u.pos);
                    }
                    for n in g.nodes.iter().filter(|n| n.resource == job) {
                        assert!(n.harvesters <= most, "{name}, tick {tick}: more gathering at a patch than its most");
                    }
                }
                // (A tick or two: the one it's told to go on, and one more where two
                // walking workers meet head on.)
                assert!(longest_still <= TICKS_PER_SECOND / 2, "{name}: a worker on its way to its patch stood still for {longest_still} ticks");
                // And every one of them is gathering what it was told to.
                for id in crowd.iter().flat_map(|&(a, b)| [a, b]) {
                    assert!(
                        matches!(g.tasks.get(&id), Some(Task::Gather { resource, node: Some(_), phase: GatherPhase::Harvesting }) if *resource == job),
                        "{name}: after a minute and a half worker {id} is {:?}",
                        g.tasks.get(&id)
                    );
                }
            }
        }
    }

    /// The two sides' workers take their patches and their places at them as each
    /// other's twins, and stay twins: on the two maps that are exactly their own
    /// image (design/even-sides.md), with a crowd of forty more a side, for a minute.
    #[test]
    fn workers_that_gather_standing_take_their_places_as_their_twins() {
        for (team, text, job, more) in standers() {
            for (map, mut g, twin) in maps_with_twins_of(text) {
                if !["two-fronts", "causeways"].contains(&map) {
                    continue;
                }
                let name = format!("{team} gathering {job:?} on {map}");
                let pairs = crowd(&mut g, &twin, more, job);
                for tick in 0..60 * TICKS_PER_SECOND {
                    g.step();
                    for &(a, b) in &pairs {
                        let (ua, ub) = (g.world.unit(a).unwrap(), g.world.unit(b).unwrap());
                        assert_eq!(twin(ua.pos), ub.pos, "{name}, tick {tick}: workers {a} and {b}");
                        let place = |id: u32| g.spots.get(&id).map(|s| s.1);
                        assert_eq!(place(a).map(&twin), place(b), "{name}, tick {tick}: the places of workers {a} and {b}");
                    }
                }
                assert_eq!(g.player(1).gathered_matter_milli, g.player(2).gathered_matter_milli, "{name}: matter gathered");
                assert_eq!(g.player(1).energy_milli, g.player(2).energy_milli, "{name}: energy gathered");
                for id in pairs.iter().flat_map(|&(a, b)| [a, b]) {
                    assert!(g.spots.contains_key(&id), "{name}: worker {id} has a place");
                }
            }
        }
    }

    /// Henry's match of 2026-12-17: three Drones came up to a patch in single file,
    /// level with its middle, and the third stood behind the other two out of reach
    /// for the rest of the match. Now each takes a patch of its own of the three in
    /// that row, and gathers.
    #[test]
    fn drones_in_single_file_at_a_patch_all_gather() {
        use crate::test_factions::ZERG_TOML;
        let (_, text, resources) = MAPS.iter().find(|m| m.0 == "back-door").unwrap();
        let mut g = Game::on_map_with(text, resources, vec![Faction::parse(ZERG_TOML).unwrap()], &[0, 0]).unwrap();
        // (The side's first Drones stay out of it.)
        g.tasks.clear();
        g.jobs.clear();
        let drone = g.unit_kind_index(0, "drone").unwrap();
        let row: Vec<usize> = (0..g.nodes.len()).filter(|&i| g.nodes[i].rect.0 == 5 && [11, 13, 15].contains(&g.nodes[i].rect.1)).collect();
        assert_eq!(row.len(), 3, "the three patches west of start 1, a tile between them");
        let ids: Vec<u32> = [6 * TILE, 6 * TILE + TILE / 2, 7 * TILE].iter().map(|&x| g.world.spawn(drone, 1, Pos::new(x + SUB, 13 * TILE + TILE / 2))).collect();
        for &id in &ids {
            g.jobs.insert(id, Resource::Matter);
            g.tasks.insert(id, Task::Idle);
        }
        for _ in 0..10 * TICKS_PER_SECOND {
            g.step();
        }
        let mut theirs: Vec<usize> = ids
            .iter()
            .map(|id| match g.tasks.get(id) {
                Some(Task::Gather { node: Some(n), phase: GatherPhase::Harvesting, .. }) => *n,
                t => panic!("Drone {id} isn't gathering after ten seconds: {t:?}"),
            })
            .collect();
        theirs.sort();
        assert_eq!(theirs, row, "a patch each");
        let r = g.world.kinds[drone].radius as i64;
        for &id in &ids {
            let (u, place) = (g.world.unit(id).unwrap(), g.spots[&id].1);
            assert!(u.pos.dist(place) <= AT_SPOT, "Drone {id} is {} px from its place", u.pos.dist(place) / SUB as i64);
            assert!(ids.iter().all(|&o| o == id || g.world.unit(o).unwrap().pos.dist(u.pos) >= 2 * r - SUB as i64), "two Drones overlap");
        }
    }

    /// A worker walking to its place at a patch goes through its own side's workers
    /// gathering at theirs, and doesn't move them: here down a passage one tile wide
    /// with one standing in the middle of it. It doesn't go through anything else:
    /// the same walk shoves a unit that isn't gathering along ahead of it.
    #[test]
    fn a_worker_walks_through_its_sides_gatherers_to_its_place() {
        use crate::test_factions::ZERG_TOML;
        let zerg = Faction::parse(ZERG_TOML).unwrap();
        let run = |standing: Footing, owner: u8| {
            let mut w = World::with_factions(Map::parse("#########\n.........\n#########").unwrap(), &[&zerg]);
            let drone = w.kind_index("drone").unwrap();
            let (walker, stander) = (w.spawn(drone, 1, Pos::tile_center(0, 1)), w.spawn(drone, owner, Pos::tile_center(4, 1)));
            w.order_move(&[walker], Pos::tile_center(7, 1));
            let mut ticks = 0;
            while w.unit(walker).unwrap().is_moving() && ticks < 20 * TICKS_PER_SECOND {
                w.unit_mut(walker).unwrap().footing = Footing::Bound;
                w.unit_mut(stander).unwrap().footing = standing;
                w.step();
                ticks += 1;
            }
            (w.unit(walker).unwrap().pos, w.unit(stander).unwrap().pos)
        };
        let (walker, stander) = run(Footing::Placed, 1);
        assert_eq!(stander, Pos::tile_center(4, 1), "the one gathering wasn't moved");
        assert!(walker.dist(Pos::tile_center(7, 1)) <= 12 * SUB as i64, "the one walking got there");
        for (what, standing, owner) in [("one of its side's that isn't gathering", Footing::Solid, 1), ("the other side's gatherer", Footing::Placed, 2)] {
            let (_, stander) = run(standing, owner);
            assert!(stander.x > Pos::tile_center(4, 1).x + TILE / 2, "{what} was shoved along");
        }
    }
}
