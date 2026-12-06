//! The tactical layer: runs a side's units. It works from the units' numbers alone
//! (ranges, damage, abilities by kind), never their names, so it runs any faction.
//!
//! Once a second it decides the big things: gather the army or attack, where to,
//! whether to fall back, who defends, and whether workers fight or flee. Four times
//! a second it handles the small ones: who shoots what, who steps back, and which
//! abilities to use.

use std::collections::{BTreeMap, BTreeSet};

use autorts_sim::combat::{AbilityRules, CastTarget, Order, Target};
use autorts_sim::data::{AttackType, Targets};
use autorts_sim::game::{Game, Task};
use autorts_sim::rng::Rng;
use autorts_sim::terrain::{Pos, TILE, flow_field, downhill};
use autorts_sim::world::TICKS_PER_SECOND;

use crate::intel::{Intel, Seen};

const T: i64 = TILE as i64;
/// How often the small decisions are made, in ticks.
const MICRO_EVERY: u64 = 6;
/// Grid cell for finding nearby enemies, in tiles.
const CELL: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The army gathers at the rally point and defends.
    Gather,
    /// The army is out to destroy enemy buildings.
    Attack,
    /// The army falls back to the rally point until this tick.
    Retreat(u64),
}

/// The forms a kind switches to and back from freely (a Siege Tank and its sieged
/// form, a Lurker and its burrowed one).
pub fn forms(g: &Game, kind: usize) -> Vec<usize> {
    let into = |k: usize| -> Vec<usize> {
        g.combat_kinds[k]
            .abilities
            .iter()
            .filter_map(|a| match &a.rules {
                AbilityRules::Transform { into } => Some(into.clone()),
                _ => None,
            })
            .flatten()
            .collect()
    };
    into(kind).into_iter().filter(|&f| into(f).contains(&kind)).collect()
}

fn type_index(t: AttackType) -> usize {
    match t {
        AttackType::Melee => 0,
        AttackType::Ranged => 1,
        AttackType::Special => 2,
    }
}

/// What a kind is to the tactical layer, worked out once from its numbers.
#[derive(Clone, Debug, Default)]
struct KindInfo {
    worker: bool,
    /// Has an attack (or a form with one).
    fighter: bool,
    /// No attack, but spells or healing.
    support: bool,
    detects: bool,
    mobile: bool,
    /// Longest attack range, in sub-pixels (0 with no attack).
    range: i64,
    /// The form to switch to that can't move but fights (to deploy), if any.
    deploys_to: Option<usize>,
    /// For a form that can't move: the form that can.
    packs_to: Option<usize>,
}

pub struct Tactics {
    pub me: u8,
    pub mode: Mode,
    /// The strength the army needs before it attacks.
    pub bar: i64,
    /// The units in the main army (while attacking; otherwise every fighter is).
    army: BTreeSet<u32>,
    /// Where the army is headed.
    pub objective: Pos,
    /// Units stepping back from a fight, and until when.
    pulled: BTreeMap<u32, u64>,
    /// When each unit may step back again.
    pull_rest: BTreeMap<u32, u64>,
    /// Workers called to fight, and workers running away.
    fighting_workers: BTreeSet<u32>,
    fleeing_workers: BTreeSet<u32>,
    /// When each deployed unit last had something to shoot.
    last_busy: BTreeMap<u32, u64>,
    /// Area spells cast lately: where, how wide, and until when not to repeat.
    clouds: Vec<(Pos, i64, u64)>,
    /// The walking path from home to the enemy's start, in tiles.
    path: Vec<(i32, i32)>,
    kinds: Vec<KindInfo>,
    /// Units backing away between shots.
    kiting: BTreeSet<u32>,
    /// Whether to send a unit to look at the enemy's base now and then. Off for a
    /// human player's side, whose workers aren't the bot's to send away.
    pub scouting: bool,
    /// Units out scouting: how far each has got (0 on its way in, then the legs of
    /// its lap) and when it was last sent on.
    scouts: BTreeMap<u32, (u8, u64)>,
    /// When a scout last got right up to the enemy's start.
    looked_at: Option<u64>,
    /// Scouts that don't fight, on their way home.
    returning: BTreeSet<u32>,
    next_scout: u64,
    rng: Rng,
    /// Whether stepping back when hurt is on (a switch, for tests).
    pub pull_back: bool,
    /// Whether backing away between shots is on (a switch, for tests).
    pub kite: bool,
    /// Whether choosing targets is on (a switch, for tests).
    pub focus: bool,
}

/// The strength of some units together.
fn power(g: &Game, intel: &Intel, ids: &[u32]) -> i64 {
    ids.iter().map(|&id| intel.unit_power(g, id)).sum()
}

struct Me {
    id: u32,
    kind: usize,
    pos: Pos,
    hp: i64,
    radius: i64,
}

/// Enemy units in sight, in a grid for finding the ones near a point.
struct Near<'a> {
    seen: &'a [Seen],
    cells: Vec<Vec<u32>>,
    w: i32,
    h: i32,
}

impl<'a> Near<'a> {
    fn new(g: &Game, seen: &'a [Seen]) -> Near<'a> {
        let w = (g.world.map.width() as i32 + CELL - 1) / CELL;
        let h = (g.world.map.height() as i32 + CELL - 1) / CELL;
        let mut cells = vec![Vec::new(); (w * h) as usize];
        for (i, s) in seen.iter().enumerate() {
            let (cx, cy) = ((s.pos.x / (CELL * TILE)).clamp(0, w - 1), (s.pos.y / (CELL * TILE)).clamp(0, h - 1));
            cells[(cy * w + cx) as usize].push(i as u32);
        }
        Near { seen, cells, w, h }
    }

    /// The indices of enemies within `r` of a point (centre to centre).
    fn within(&self, p: Pos, r: i64) -> Vec<usize> {
        let c = CELL * TILE;
        let (x0, y0) = (((p.x as i64 - r) / c as i64).clamp(0, self.w as i64 - 1) as i32, ((p.y as i64 - r) / c as i64).clamp(0, self.h as i64 - 1) as i32);
        let (x1, y1) = (((p.x as i64 + r) / c as i64).clamp(0, self.w as i64 - 1) as i32, ((p.y as i64 + r) / c as i64).clamp(0, self.h as i64 - 1) as i32);
        let mut out = Vec::new();
        for cy in y0..=y1 {
            for cx in x0..=x1 {
                for &i in &self.cells[(cy * self.w + cx) as usize] {
                    if self.seen[i as usize].pos.dist2(p) <= r * r {
                        out.push(i as usize);
                    }
                }
            }
        }
        out
    }
}

impl Tactics {
    pub fn new(g: &Game, intel: &Intel, seed: u64) -> Tactics {
        let mut rng = Rng::new(seed ^ 0x7ac7);
        let kinds = (0..g.units.len())
            .map(|k| {
                let ck = &g.combat_kinds[k];
                let mobile = g.world.kinds[k].mask != 0;
                let fs = forms(g, k);
                let fights = |k: usize| !g.combat_kinds[k].attacks.is_empty();
                let worker = !g.units[k].gather.is_empty();
                let fighter = !worker && (fights(k) || fs.iter().any(|&f| fights(f)));
                KindInfo {
                    worker,
                    fighter,
                    support: !worker && !fighter && ck.abilities.iter().any(|a| a.rules.mana() > 0 || matches!(a.rules, AbilityRules::Heal { .. })),
                    detects: ck.detects(),
                    mobile,
                    range: ck.attacks.iter().map(|a| a.range).max().unwrap_or(0),
                    deploys_to: if mobile { fs.iter().copied().find(|&f| g.world.kinds[f].mask == 0 && fights(f)) } else { None },
                    packs_to: if mobile { None } else { fs.iter().copied().find(|&f| g.world.kinds[f].mask != 0) },
                }
            })
            .collect();
        // The walking path to the enemy, for the rally point.
        let mut path = Vec::new();
        if let Some(walk) = g.world.layers.iter().find(|l| l.mask == autorts_sim::terrain::WALK && !l.wide) {
            let goal = walk.nearest_open(intel.enemy_home.tile().0, intel.enemy_home.tile().1 + 3);
            let start = walk.nearest_open(intel.home.tile().0, intel.home.tile().1 + 3);
            if let (Some(goal), Some(mut at)) = (goal, start) {
                let field = flow_field(walk, goal);
                path.push(at);
                while let Some(next) = downhill(walk, &field, at.0, at.1) {
                    at = next;
                    path.push(at);
                    if path.len() > 4000 {
                        break;
                    }
                }
            }
        }
        // About twenty-five Marines' worth, give or take: without having seen the
        // enemy's army, it's safer to let it come first.
        let bar = 5500 + rng.below(1500) as i64;
        Tactics {
            me: intel.me,
            mode: Mode::Gather,
            bar,
            army: BTreeSet::new(),
            objective: intel.home,
            pulled: BTreeMap::new(),
            pull_rest: BTreeMap::new(),
            fighting_workers: BTreeSet::new(),
            fleeing_workers: BTreeSet::new(),
            last_busy: BTreeMap::new(),
            clouds: Vec::new(),
            path,
            kinds,
            kiting: BTreeSet::new(),
            scouting: false,
            scouts: BTreeMap::new(),
            looked_at: None,
            returning: BTreeSet::new(),
            next_scout: (140 + rng.below(30)) * TICKS_PER_SECOND as u64,
            rng,
            pull_back: true,
            kite: true,
            focus: true,
        }
    }

    /// Where the army gathers: a little way along the path to the enemy, farther
    /// with every base taken.
    fn rally(&self, g: &Game, intel: &Intel) -> Pos {
        if self.path.is_empty() {
            return intel.home;
        }
        let bases = g.buildings.iter().filter(|b| b.owner == self.me && b.complete && !g.building_kinds[b.kind].dropoff.is_empty()).count().max(1);
        let i = (16 + 8 * (bases - 1)).min(self.path.len() / 3).min(self.path.len() - 1);
        Pos::tile_center(self.path[i].0, self.path[i].1)
    }

    fn fighters(&self, g: &Game) -> Vec<u32> {
        g.world.units.iter().filter(|u| u.owner == self.me && !u.hidden && self.kinds[u.kind].fighter && !self.scouts.contains_key(&u.id)).map(|u| u.id).collect()
    }

    /// The army's unit nearest its middle, to measure from.
    fn anchor(&self, g: &Game, ids: &[u32]) -> Option<Pos> {
        let ps: Vec<Pos> = ids.iter().filter_map(|&id| g.world.unit(id)).map(|u| u.pos).collect();
        if ps.is_empty() {
            return None;
        }
        let n = ps.len() as i64;
        let c = Pos::new((ps.iter().map(|p| p.x as i64).sum::<i64>() / n) as i32, (ps.iter().map(|p| p.y as i64).sum::<i64>() / n) as i32);
        ps.into_iter().min_by_key(|p| p.dist2(c))
    }

    /// Sends units somewhere, fighting on the way, unless they're already headed
    /// there, already there, or busy with a target.
    fn send(&self, g: &mut Game, ids: &[u32], to: Pos, close: i64) {
        let go: Vec<u32> = ids
            .iter()
            .copied()
            .filter(|&id| {
                let (Some(u), Some(f)) = (g.world.unit(id), g.fighter(id)) else { return false };
                if !self.kinds[u.kind].mobile || f.morph.is_some() || self.pulled.contains_key(&id) || self.scouts.contains_key(&id) {
                    return false;
                }
                match &f.order {
                    Order::AttackMove(p) if *p == to => false,
                    Order::Cast { .. } => false,
                    Order::Attack(_) => false,
                    _ => f.target.is_none() && u.pos.dist(to) > close,
                }
            })
            .collect();
        if !go.is_empty() {
            g.order_attack_move(&go, to);
        }
    }

    /// One tick. Call it every tick, after `intel.update` has run this second.
    pub fn act(&mut self, g: &mut Game, intel: &mut Intel) {
        let tick = g.world.tick;
        let phase = self.me as u64 * 3;
        if (tick + phase).is_multiple_of(TICKS_PER_SECOND as u64) {
            self.decide(g, intel);
        }
        if (tick + phase).is_multiple_of(MICRO_EVERY) {
            intel.look(g);
            self.micro(g, intel);
        }
    }

    /// For test fights with no bases: every fighter is the army, attacking toward
    /// `objective`, with only the small decisions made.
    pub fn skirmish(&mut self, g: &mut Game, intel: &mut Intel, objective: Pos) {
        let tick = g.world.tick;
        if !(tick + self.me as u64 * 3).is_multiple_of(MICRO_EVERY) {
            return;
        }
        self.mode = Mode::Attack;
        self.objective = objective;
        self.army = self.fighters(g).into_iter().collect();
        self.pulled.retain(|id, until| *until > tick && g.world.unit(*id).is_some());
        self.clouds.retain(|c| c.2 > tick);
        intel.look(g);
        self.micro(g, intel);
    }

    // ---- Once a second ----

    fn decide(&mut self, g: &mut Game, intel: &mut Intel) {
        let tick = g.world.tick;
        let me = self.me;
        let fighters = self.fighters(g);
        let rally = self.rally(g, intel);
        self.army.retain(|id| fighters.contains(id));
        self.pulled.retain(|id, until| *until > tick && g.world.unit(*id).is_some());
        self.clouds.retain(|c| c.2 > tick);
        let all_power = power(g, intel, &fighters);

        // The army and the reserve.
        if self.mode != Mode::Attack {
            self.army = fighters.iter().copied().collect();
        }
        let army: Vec<u32> = self.army.iter().copied().collect();
        let reserve: Vec<u32> = fighters.iter().copied().filter(|id| !self.army.contains(id)).collect();
        let anchor = self.anchor(g, &army);

        // Enemy strength around the army: units in sight, and buildings that shoot.
        let local_enemy = |at: Pos| -> i64 {
            let units: i64 = intel.seen.iter().filter(|s| s.pos.dist(at) < 12 * T && g.units[s.kind].gather.is_empty()).map(|s| s.power).sum();
            let towers: i64 = g
                .buildings
                .iter()
                .filter(|b| b.owner != me && b.complete && intel.known.contains_key(&b.id) && g.can_see(me, Target::Building(b.id)) && g.building_center(b).dist(at) < 11 * T)
                .map(|b| intel.building_power[b.kind])
                .sum();
            units + towers
        };

        match self.mode {
            Mode::Gather => {
                let pl = g.player(me);
                let maxed = pl.supply_used2 as f64 >= g.rules.max_supply * 2.0 * 0.92;
                // Having looked at the enemy lately, it's enough to be clearly the
                // stronger. Without that, wait for a big army.
                let looked = self.looked_at.is_some_and(|t| tick < t + 40 * TICKS_PER_SECOND as u64);
                let enough = (self.bar / 2).max(intel.enemy_power * 14 / 10);
                let ready = if looked { all_power >= enough } else { all_power >= self.bar.max(intel.enemy_power * 13 / 10) };
                // Strong enough on what's known, but it's old news: look first.
                if self.scouting && !looked && all_power >= enough && self.scouts.is_empty() {
                    self.next_scout = self.next_scout.min(tick);
                }
                if intel.threat.is_none() && !fighters.is_empty() && (ready || maxed) {
                    self.mode = Mode::Attack;
                    self.army = fighters.iter().copied().collect();
                }
            }
            Mode::Attack => {
                match anchor {
                    None => self.mode = Mode::Gather,
                    Some(at) => {
                        let mine: i64 = army.iter().filter(|&&id| g.world.unit(id).is_some_and(|u| u.pos.dist(at) < 12 * T)).map(|&id| intel.unit_power(g, id)).sum();
                        let theirs = local_enemy(at);
                        // Falling back only works before the fight is joined: once
                        // the enemy is on top of the army, running just gets it shot
                        // in the back.
                        let joined = army.iter().filter(|&&id| g.world.unit(id).is_some_and(|u| intel.seen.iter().any(|s| s.pos.dist(u.pos) < 3 * T))).count();
                        if theirs > 0 && mine * 10 < theirs * 8 && joined * 4 < army.len() {
                            // Losing: fall back, and come again stronger.
                            self.bar = (self.bar * 13 / 10).max(theirs * 3 / 2);
                            self.mode = Mode::Retreat(tick + 25 * TICKS_PER_SECOND as u64);
                        } else if let Some((_, threat)) = intel.threat {
                            // A serious attack at home that the reserve can't handle: come back.
                            let home: i64 = power(g, intel, &reserve);
                            if threat * 10 > home * 12 && threat * 10 > all_power * 3 {
                                self.mode = Mode::Gather;
                            }
                        }
                    }
                }
            }
            Mode::Retreat(until) => {
                let back = anchor.is_none_or(|at| at.dist(rally) < 6 * T);
                if back || tick >= until {
                    self.mode = Mode::Gather;
                }
            }
        }

        // Orders for the army.
        let threat_at = intel.threat.map(|(p, _)| {
            let (tx, ty) = p.tile();
            Pos::tile_center(tx, ty)
        });
        match self.mode {
            Mode::Gather => {
                self.objective = threat_at.unwrap_or(rally);
                let close = if threat_at.is_some() { 2 * T } else { 3 * T + (fighters.len() as i64).min(60) * T / 12 };
                self.send(g, &fighters, self.objective, close);
            }
            Mode::Attack => {
                let at = anchor.unwrap_or(rally);
                let target = intel.attack_target(g, at);
                // Keep together on the way: if the army is strung out and nothing's
                // in sight, close up on its middle first.
                let mut spread: Vec<i64> = army.iter().filter_map(|&id| g.world.unit(id)).filter(|u| self.kinds[u.kind].mobile).map(|u| u.pos.dist(at)).collect();
                spread.sort();
                let wide = spread.get(spread.len() * 4 / 5).copied().unwrap_or(0);
                let quiet = !intel.seen.iter().any(|s| s.pos.dist(at) < 12 * T);
                let limit = 6 * T + (army.len() as i64).min(80) * T / 8;
                let gathered = at.dist(target) < 10 * T;
                self.objective = if quiet && wide > limit && !gathered { at } else { target };
                self.send(g, &army, self.objective, 2 * T);
                // The reserve defends, or waits at the rally point until it's worth sending.
                if let Some(t) = threat_at {
                    self.send(g, &reserve, t, 2 * T);
                } else {
                    self.send(g, &reserve, rally, 4 * T);
                    let rp = power(g, intel, &reserve);
                    let ap = power(g, intel, &army);
                    if rp > 0 && (rp * 4 >= ap || rp >= self.bar / 2) {
                        self.army.extend(reserve.iter().copied());
                    }
                }
            }
            Mode::Retreat(_) => {
                self.objective = rally;
                let go: Vec<u32> = army
                    .iter()
                    .copied()
                    .filter(|&id| g.world.unit(id).is_some_and(|u| self.kinds[u.kind].mobile && u.pos.dist(rally) > 4 * T) && !matches!(g.fighter(id).map(|f| &f.order), Some(Order::Move(p)) if *p == rally))
                    .collect();
                if !go.is_empty() {
                    g.order_move_units(&go, rally);
                }
            }
        }

        self.support(g, intel, anchor.unwrap_or(rally), rally);
        self.workers(g, intel);
        self.scout(g, intel, tick);
    }

    /// Turns a unit into a scout: it goes to look at the enemy's base, runs a lap
    /// around the enemy's first building, and comes back, or turns back early if
    /// it gets hurt. Any unit that can move will do.
    pub fn make_scout(&mut self, g: &mut Game, intel: &Intel, id: u32) -> Result<(), &'static str> {
        self.can_scout(g, id)?;
        g.order_move_units(&[id], intel.enemy_home);
        self.scouts.insert(id, (0, g.world.tick));
        self.returning.remove(&id);
        self.army.remove(&id);
        self.fighting_workers.remove(&id);
        self.fleeing_workers.remove(&id);
        Ok(())
    }

    /// Whether a unit could be made a scout now, and if not, why not.
    pub fn can_scout(&self, g: &Game, id: u32) -> Result<(), &'static str> {
        let Some(u) = g.world.unit(id) else { return Err("NO SUCH UNIT") };
        if u.owner != self.me {
            return Err("NOT YOURS");
        }
        if self.scouts.contains_key(&id) {
            return Err("ALREADY SCOUTING");
        }
        if !self.kinds[u.kind].mobile || u.hidden || g.fighter(id).is_some_and(|f| f.morph.is_some()) {
            return Err("CAN'T MOVE");
        }
        if matches!(g.tasks.get(&id), Some(Task::Build { .. } | Task::Constructing { .. } | Task::Resume { .. })) {
            return Err("BUSY BUILDING");
        }
        Ok(())
    }

    /// Whether a unit is out scouting.
    pub fn is_scout(&self, id: u32) -> bool {
        self.scouts.contains_key(&id)
    }

    /// Runs the scouts. With `scouting` on, it also sends one now and then by
    /// itself: a fast fighter if there are a few, otherwise a worker.
    fn scout(&mut self, g: &mut Game, intel: &Intel, tick: u64) {
        let me = self.me;
        if self.scouting && self.scouts.is_empty() && tick >= self.next_scout && self.mode != Mode::Attack {
            let fighters: Vec<&autorts_sim::world::Unit> = g.world.units.iter().filter(|u| u.owner == me && !u.hidden && self.kinds[u.kind].fighter && self.kinds[u.kind].mobile).collect();
            let pick = if fighters.len() >= 6 {
                fighters.iter().max_by_key(|u| (g.world.kinds[u.kind].speed, u.id)).map(|u| u.id)
            } else {
                g.world
                    .units
                    .iter()
                    .filter(|u| u.owner == me && !u.hidden && self.kinds[u.kind].worker && g.jobs.contains_key(&u.id) && matches!(g.tasks.get(&u.id), Some(Task::Gather { .. })))
                    .min_by_key(|u| (u.pos.dist(intel.enemy_home), u.id))
                    .map(|u| u.id)
            };
            if let Some(id) = pick {
                let _ = self.make_scout(g, intel, id);
            }
            return;
        }
        // Once a scout is there it runs a lap around the enemy's first building,
        // since it can't see far: only then has it had a proper look.
        let lap = [(5, 0), (0, 5), (-5, 0), (0, -5)];
        let (hx, hy) = intel.enemy_home.tile();
        for (id, (leg, since)) in self.scouts.clone() {
            let again = tick + (80 + self.rng.below(40)) * TICKS_PER_SECOND as u64;
            let Some((pos, kind, moving)) = g.world.unit(id).map(|u| (u.pos, u.kind, u.is_moving())) else {
                self.scouts.remove(&id);
                self.next_scout = again;
                continue;
            };
            let hp = g.fighter(id).map_or(0, |f| f.hp);
            let goal = match leg {
                0 => intel.enemy_home,
                n => Pos::tile_center(hx + lap[n as usize - 1].0, hy + lap[n as usize - 1].1),
            };
            let hurt = hp * 10 < g.max_hp(kind) * 5;
            let arrived = pos.dist(goal) < if leg == 0 { 5 * T } else { 2 * T };
            // Stopped short: it can't get any nearer. (Not just setting off.)
            let stuck = !moving && tick > since + TICKS_PER_SECOND as u64;
            if (arrived || stuck) && !hurt && leg < 4 {
                if leg + 1 >= 3 {
                    self.looked_at = Some(tick);
                }
                let (dx, dy) = lap[leg as usize];
                g.order_move_units(&[id], Pos::tile_center(hx + dx, hy + dy));
                self.scouts.insert(id, (leg + 1, tick));
            } else if arrived || hurt || stuck {
                if arrived {
                    self.looked_at = Some(tick);
                }
                self.scouts.remove(&id);
                self.next_scout = again;
                // Fighters go back to the army by themselves; the rest go home.
                if !self.kinds[kind].fighter {
                    g.order_move_units(&[id], intel.home);
                    self.returning.insert(id);
                }
            }
        }
        // Workers that were scouts go back to work once they're home.
        let home: Vec<u32> = self.returning.iter().copied().filter(|&id| g.world.unit(id).is_none_or(|u| u.pos.dist(intel.home) < 10 * T || !u.is_moving())).collect();
        for id in home {
            self.returning.remove(&id);
            g.resume_work(id);
        }
    }

    /// Units with no attack. Healers and casters follow the army's middle; a
    /// detector goes too once the enemy has shown invisibility; the rest stay home.
    fn support(&mut self, g: &mut Game, intel: &Intel, anchor: Pos, rally: Pos) {
        let me = self.me;
        let with_army = if self.mode == Mode::Gather { intel.threat.map_or(rally, |t| t.0) } else { anchor };
        // Stand a little behind the army, on the side away from where it's headed.
        let d = with_army.dist(self.objective).max(1);
        let back = if d > 3 * T { 2 * T } else { 0 };
        let spot = Pos::new(with_army.x - ((self.objective.x - with_army.x) as i64 * back / d) as i32, with_army.y - ((self.objective.y - with_army.y) as i64 * back / d) as i32);
        let (tx, ty) = spot.tile();
        let spot = Pos::tile_center(tx, ty);
        let mut followers: Vec<u32> = g.world.units.iter().filter(|u| u.owner == me && !u.hidden && self.kinds[u.kind].support && self.kinds[u.kind].mobile && !self.scouts.contains_key(&u.id)).map(|u| u.id).collect();
        if intel.seen_invisible && self.mode == Mode::Attack {
            let has = followers.iter().any(|&id| self.kinds[g.world.unit(id).unwrap().kind].detects);
            if !has
                && let Some(d) = g
                    .world
                    .units
                    .iter()
                    .filter(|u| u.owner == me && self.kinds[u.kind].detects && self.kinds[u.kind].mobile && !self.kinds[u.kind].fighter && !self.kinds[u.kind].worker)
                    .min_by_key(|u| u.pos.dist(anchor))
            {
                followers.push(d.id);
            }
        }
        let go: Vec<u32> = followers
            .into_iter()
            .filter(|&id| {
                let (u, f) = (g.world.unit(id).unwrap(), g.fighter(id).unwrap());
                !matches!(f.order, Order::Cast { .. }) && f.healing.is_none() && u.pos.dist(spot) > 3 * T && !matches!(&f.order, Order::AttackMove(p) if *p == spot)
            })
            .collect();
        if !go.is_empty() {
            g.order_attack_move(&go, spot);
        }
    }

    /// Workers near a threat fight if that would win it, flee to another base if
    /// there is one, and otherwise fight anyway. They go back to work afterwards.
    fn workers(&mut self, g: &mut Game, intel: &Intel) {
        let me = self.me;
        let Some((at, threat)) = intel.threat else {
            for id in std::mem::take(&mut self.fighting_workers).into_iter().chain(std::mem::take(&mut self.fleeing_workers)) {
                g.resume_work(id);
            }
            return;
        };
        // Only threats that workers can reach count as theirs to fight.
        let ground_threat = intel.seen.iter().any(|s| !s.flies && s.pos.dist(at) < 10 * T && intel.power[s.kind] > 0);
        let near: Vec<(i64, u32, usize)> = g
            .world
            .units
            .iter()
            .filter(|u| u.owner == me && !u.hidden && self.kinds[u.kind].worker && u.pos.dist(at) < 9 * T && g.jobs.contains_key(&u.id) && !self.scouts.contains_key(&u.id))
            // Not the ones putting up buildings.
            .filter(|u| !matches!(g.tasks.get(&u.id), Some(Task::Build { .. } | Task::Constructing { .. } | Task::Resume { .. })))
            .map(|u| (u.pos.dist(at), u.id, u.kind))
            .collect();
        let defenders: i64 = self.fighters(g).iter().filter(|&&id| g.world.unit(id).is_some_and(|u| u.pos.dist(at) < 12 * T)).map(|&id| intel.unit_power(g, id)).sum();
        let towers: i64 = g.buildings.iter().filter(|b| b.owner == me && b.complete && g.building_center(b).dist(at) < 9 * T).map(|b| intel.building_power[b.kind]).sum();
        let held = defenders + towers;
        if held * 10 >= threat * 9 {
            // The army has it: workers already fighting carry on, nobody new joins.
            return;
        }
        let each = near.first().map_or(0, |n| intel.power[n.2] * 7 / 10);
        let need = threat * 12 / 10 - held;
        let already = self.fighting_workers.len() as i64;
        let enough = each > 0 && ground_threat && (near.len() as i64 + already) * each >= need;
        let elsewhere = g
            .buildings
            .iter()
            .filter(|b| b.owner == me && b.complete && !g.building_kinds[b.kind].dropoff.is_empty() && g.building_center(b).dist(at) > 16 * T)
            .map(|b| g.building_center(b))
            .max_by_key(|c| c.dist(at));
        if enough || (elsewhere.is_none() && ground_threat && each > 0) {
            // Just enough of the nearest, plus one.
            let count = if enough { ((need + each - 1) / each.max(1) + 1 - already).max(0) as usize } else { near.len() };
            let mut near = near;
            near.sort();
            let ids: Vec<u32> = near.iter().map(|n| n.1).filter(|id| !self.fighting_workers.contains(id)).take(count).collect();
            if !ids.is_empty() {
                g.order_attack_move(&ids, at);
                self.fighting_workers.extend(ids);
            }
        } else if let Some(safe) = elsewhere {
            let ids: Vec<u32> = near.iter().map(|n| n.1).filter(|id| !self.fleeing_workers.contains(id) && !self.fighting_workers.contains(id)).collect();
            if !ids.is_empty() {
                g.order_move_units(&ids, safe);
                // Invisible, if they can be.
                for &id in &ids {
                    self.hide(g, id);
                }
                self.fleeing_workers.extend(ids);
            }
        }
        // Fighting workers that have finished their target go for the next.
        let idle: Vec<u32> = self.fighting_workers.iter().copied().filter(|&id| g.fighter(id).is_some_and(|f| f.order == Order::Idle && f.target.is_none())).collect();
        if !idle.is_empty() {
            g.order_attack_move(&idle, at);
        }
        self.fighting_workers.retain(|id| g.world.unit(*id).is_some());
        self.fleeing_workers.retain(|id| g.world.unit(*id).is_some());
    }

    /// Turns a unit invisible, if it can now.
    fn hide(&self, g: &mut Game, id: u32) -> bool {
        let Some(u) = g.world.unit(id) else { return false };
        if g.invisible(id) {
            return false;
        }
        let Some(ai) = g.combat_kinds[u.kind].ability_where(|r| matches!(r, AbilityRules::Invisibility { .. })) else { return false };
        if !g.can_use(id, ai) {
            return false;
        }
        let name = g.combat_kinds[u.kind].abilities[ai].name.clone();
        g.cast(id, &name, CastTarget::Myself).is_ok()
    }

    // ---- Four times a second ----

    /// Target choice, stepping back, and abilities, for every unit near an enemy.
    pub fn micro(&mut self, g: &mut Game, intel: &Intel) {
        let tick = g.world.tick;
        let me = self.me;
        let near = Near::new(g, &intel.seen);
        let retreating = matches!(self.mode, Mode::Retreat(_));
        // Health each enemy has left after the shots already promised this round.
        let mut left: Vec<i64> = intel.seen.iter().map(|s| s.hp).collect();
        // How many melee attackers are already on each enemy.
        let mut crowd: Vec<u32> = vec![0; intel.seen.len()];
        let mine: Vec<Me> = g
            .world
            .units
            .iter()
            .filter(|u| u.owner == me && !u.hidden)
            .map(|u| Me { id: u.id, kind: u.kind, pos: u.pos, hp: g.fighter(u.id).map_or(0, |f| f.hp), radius: g.world.kinds[u.kind].radius as i64 })
            .collect();
        let visible_buildings: Vec<(u32, Pos)> = g
            .buildings
            .iter()
            .filter(|b| b.owner != me && g.can_see(me, Target::Building(b.id)))
            .map(|b| (b.id, g.building_center(b)))
            .collect();
        let mut claimed: BTreeSet<u32> = BTreeSet::new();

        for m in &mine {
            let info = self.kinds[m.kind].clone();
            let Some(f) = g.fighter(m.id).cloned() else { continue };
            if f.morph.is_some() || f.locked > 0 || matches!(f.order, Order::Cast { .. }) {
                continue;
            }
            if (info.worker && !self.fighting_workers.contains(&m.id)) || self.scouts.contains_key(&m.id) {
                continue;
            }
            let max_hp = g.max_hp(m.kind).max(1);
            let reach = info.range + m.radius;

            // Deploying and packing up.
            if let Some(form) = info.deploys_to
                && !retreating
                && self.deploy(g, intel, m, form, &near, &visible_buildings)
            {
                continue;
            }
            if let Some(form) = info.packs_to {
                self.pack(g, intel, m, form, &near, &visible_buildings, tick);
            }

            // Spells and healing.
            if (info.support || g.combat_kinds[m.kind].abilities.iter().any(|a| a.rules.mana() > 0 && a.rules.range().is_some()))
                && (self.cast_spells(g, intel, m, &near, &mut claimed, tick) || info.support)
            {
                continue;
            }
            if !info.fighter && !info.worker {
                continue;
            }

            // Units stepping back: carry on until the time's up or nothing's near.
            if let Some(&until) = self.pulled.get(&m.id) {
                let danger = !near.within(m.pos, 5 * T).is_empty();
                if tick < until && danger {
                    continue;
                }
                self.pulled.remove(&m.id);
                self.pull_rest.insert(m.id, tick + 4 * TICKS_PER_SECOND as u64);
                g.order_attack_move(&[m.id], self.objective);
            }
            if retreating && self.army.contains(&m.id) {
                continue;
            }

            let close = near.within(m.pos, reach + 4 * T);
            if close.is_empty() {
                continue;
            }
            let nearest = close.iter().map(|&i| intel.seen[i].pos.dist(m.pos) - m.radius).min().unwrap_or(i64::MAX);

            // Boosts: when there's something in range to use them on.
            if nearest <= info.range + 2 * T
                && f.stim.is_none()
                && f.hp * 10 >= max_hp * 6
                && let Some(ai) = g.combat_kinds[m.kind].ability_where(|r| matches!(r, AbilityRules::Stim { .. }))
                && g.can_use(m.id, ai)
            {
                let name = g.combat_kinds[m.kind].abilities[ai].name.clone();
                let _ = g.cast(m.id, &name, CastTarget::Myself);
            }
            // Invisibility: to close in unseen, when the enemy is near but out of range.
            if nearest > info.range + T && nearest < 9 * T && !info.worker && self.mode != Mode::Gather {
                self.hide(g, m.id);
            }

            // Stepping back when badly hurt, if others are there to carry on.
            let ranged = info.range >= 2 * T;
            if self.pull_back
                && ranged
                && info.mobile
                && m.hp * 100 < max_hp * 35
                && nearest < 5 * T
                && self.pull_rest.get(&m.id).is_none_or(|&t| tick >= t)
            {
                let friends = mine.iter().filter(|o| o.id != m.id && self.kinds[o.kind].fighter && o.pos.dist(m.pos) < 5 * T).count();
                // Not worth it if poison will finish the unit anyway.
                let poison: i64 = f.poisons.iter().map(|p| p.0 * p.1 as i64).sum();
                // Nor if a healer is at hand: better to be healed where it stands.
                let healer = mine.iter().any(|o| o.pos.dist(m.pos) < 7 * T && g.combat_kinds[o.kind].heals().is_some() && g.fighter(o.id).is_some_and(|h| h.mana > 5_000));
                if friends >= 3 && poison * 2 < m.hp && !healer {
                    let foe = close.iter().map(|&i| intel.seen[i].pos).min_by_key(|p| p.dist(m.pos)).unwrap();
                    let d = foe.dist(m.pos).max(1);
                    let away = Pos::new(m.pos.x + ((m.pos.x - foe.x) as i64 * 4 * T / d) as i32, m.pos.y + ((m.pos.y - foe.y) as i64 * 4 * T / d) as i32);
                    g.order_move_units(&[m.id], away);
                    self.hide(g, m.id);
                    self.pulled.insert(m.id, tick + 2 * TICKS_PER_SECOND as u64);
                    continue;
                }
            }

            // Backing away between shots, from enemies that are slower and can't
            // reach as far: fire, step back while the weapon readies, fire again.
            let was_kiting = self.kiting.remove(&m.id);
            if self.kite && ranged && info.mobile && !f.cooldowns.is_empty() {
                let cd = f.cooldowns.iter().copied().min().unwrap_or(0) as u64;
                let my_speed = g.combat_kinds[m.kind].speed * g.world.unit(m.id).map_or(100, |u| u.speed_percent) as f64;
                let chaser = close
                    .iter()
                    .map(|&i| &intel.seen[i])
                    .filter(|s| {
                        let k = &self.kinds[s.kind];
                        let their_speed = g.combat_kinds[s.kind].speed * g.world.unit(s.id).map_or(100, |u| u.speed_percent) as f64;
                        let gap = s.pos.dist(m.pos) - m.radius - g.world.kinds[s.kind].radius as i64;
                        intel.power[s.kind] > 0 && k.range + T < info.range && their_speed * 1.1 <= my_speed && gap <= k.range + 2 * T
                    })
                    .min_by_key(|s| s.pos.dist(m.pos));
                if cd > MICRO_EVERY + 2
                    && let Some(s) = chaser
                {
                    let d = s.pos.dist(m.pos).max(1);
                    let away = Pos::new(m.pos.x + ((m.pos.x - s.pos.x) as i64 * 3 * T / d) as i32, m.pos.y + ((m.pos.y - s.pos.y) as i64 * 3 * T / d) as i32);
                    g.order_move_units(&[m.id], away);
                    self.kiting.insert(m.id);
                    continue;
                }
            }

            if !self.focus || g.combat_kinds[m.kind].attacks.is_empty() {
                if was_kiting {
                    g.order_attack_move(&[m.id], self.objective);
                }
                continue;
            }
            // Choosing a target.
            let attacks: Vec<(i64, i64, i64, usize, bool, bool)> = g.combat_kinds[m.kind]
                .attacks
                .iter()
                .map(|a| (g.attack_range(me, m.kind, a), a.min_range, g.attack_damage(me, m.kind, a), type_index(a.kind), a.hits(false), a.hits(true)))
                .collect();
            let current = match f.order {
                Order::Attack(Target::Unit(id)) => Some(id),
                _ => match f.target {
                    Some(Target::Unit(id)) => Some(id),
                    _ => None,
                },
            };
            let mut best: Option<(i64, usize, i64)> = None;
            for &i in &close {
                let s = &intel.seen[i];
                if left[i] <= 0 {
                    continue;
                }
                let gap = (s.pos.dist(m.pos) - m.radius - g.world.kinds[s.kind].radius as i64).max(0);
                // The damage one hit of the best attack that fits would do.
                let Some(u) = g.world.unit(s.id) else { continue };
                let def = g.unit_defenses(s.id, u.owner, s.kind);
                let slack = if ranged { T } else { 5 * T };
                let dmg = attacks
                    .iter()
                    .filter(|a| (if s.flies { a.5 } else { a.4 }) && gap <= a.0 + slack && gap >= a.1)
                    .map(|a| a.2 * (1000 - def[a.3]) / 1000)
                    .max();
                let Some(dmg) = dmg else { continue };
                if dmg <= 0 {
                    continue;
                }
                let score = if ranged {
                    // The most dangerous for the health it has left; a bonus for the
                    // target already chosen, and for one this shot would finish.
                    let mut sc = (intel.power[s.kind].max(20)) * 1_000_000 / left[i].max(1);
                    if current == Some(s.id) {
                        sc = sc * 12 / 10;
                    }
                    if left[i] <= dmg {
                        sc = sc * 15 / 10;
                    }
                    // Anything in range now comes far ahead of anything that isn't.
                    if gap > attacks.iter().map(|a| a.0).max().unwrap_or(0) {
                        sc /= 1000;
                    }
                    sc
                } else {
                    // Melee: the nearest with room around it.
                    let room = ((g.world.kinds[s.kind].radius as i64 + m.radius) * 22 / (m.radius * 10)).clamp(2, 8) as u32;
                    if crowd[i] >= room && current != Some(s.id) {
                        continue;
                    }
                    let mut sc = 1_000_000_000 / (gap + T).max(1);
                    if current == Some(s.id) {
                        sc = sc * 13 / 10;
                    }
                    sc
                };
                if best.is_none_or(|(b, _, _)| score > b) {
                    best = Some((score, i, dmg));
                }
            }
            if let Some((_, i, dmg)) = best {
                // Only a shot that's about to be fired counts against the target's
                // health. Hits land at once, so the next unit to choose knows whether
                // this one will have finished it.
                if f.cooldowns.iter().any(|c| *c as u64 <= MICRO_EVERY) {
                    left[i] -= dmg;
                }
                crowd[i] += 1;
                let t = Target::Unit(intel.seen[i].id);
                if f.order != Order::Attack(t) {
                    g.order_attack(&[m.id], t);
                }
            } else if (was_kiting || matches!(f.order, Order::Idle)) && f.target.is_none() && (self.army.contains(&m.id) || self.mode == Mode::Gather) && info.mobile && !info.worker {
                g.order_attack_move(&[m.id], self.objective);
            }
        }
    }

    /// Switches a unit to the form that can't move, if there's something for that
    /// form to shoot and nothing too close. Returns whether it did.
    fn deploy(&mut self, g: &mut Game, intel: &Intel, m: &Me, form: usize, near: &Near, buildings: &[(u32, Pos)]) -> bool {
        let fk = &g.combat_kinds[form];
        let range = fk.attacks.iter().map(|a| a.range).max().unwrap_or(0);
        let min = fk.attacks.iter().map(|a| a.min_range).max().unwrap_or(0);
        let hits = |flies: bool| fk.attacks.iter().any(|a| a.hits(flies));
        let foes = near.within(m.pos, range + 2 * T);
        let in_band = foes.iter().any(|&i| {
            let s = &intel.seen[i];
            let d = s.pos.dist(m.pos) - m.radius;
            hits(s.flies) && d <= range - T && d >= min + T / 2
        }) || (hits(false) && self.mode == Mode::Attack && buildings.iter().any(|(_, c)| c.dist(m.pos) <= range - T / 2));
        let too_close = foes.iter().filter(|&&i| intel.seen[i].pos.dist(m.pos) - m.radius < min + T).count();
        let can_fight_here = !g.combat_kinds[m.kind].attacks.is_empty();
        if !in_band || (too_close > 0 && can_fight_here) {
            return false;
        }
        let id = g.world.kinds[form].id.clone();
        if g.transform(m.id, &id).is_ok() {
            self.last_busy.insert(m.id, g.world.tick);
            return true;
        }
        false
    }

    /// Switches a deployed unit back to the form that moves, once it's had nothing
    /// to shoot for a few seconds.
    #[allow(clippy::too_many_arguments)]
    fn pack(&mut self, g: &mut Game, intel: &Intel, m: &Me, form: usize, near: &Near, buildings: &[(u32, Pos)], tick: u64) {
        let ck = &g.combat_kinds[m.kind];
        let range = ck.attacks.iter().map(|a| a.range).max().unwrap_or(0);
        let hits = |flies: bool| ck.attacks.iter().any(|a| a.hits(flies));
        let busy = near.within(m.pos, range + 2 * T).iter().any(|&i| hits(intel.seen[i].flies))
            || (hits(false) && self.mode == Mode::Attack && buildings.iter().any(|(_, c)| c.dist(m.pos) <= range + T));
        if busy {
            self.last_busy.insert(m.id, tick);
            return;
        }
        let since = *self.last_busy.entry(m.id).or_insert(tick);
        let leaving = matches!(self.mode, Mode::Retreat(_)) && self.army.contains(&m.id);
        if tick >= since + 4 * TICKS_PER_SECOND as u64 || leaving {
            let id = g.world.kinds[form].id.clone();
            if g.transform(m.id, &id).is_ok() {
                self.last_busy.remove(&m.id);
            }
        }
    }

    /// Uses a caster's spells where they're worth their mana. One spell a round.
    fn cast_spells(&mut self, g: &mut Game, intel: &Intel, m: &Me, near: &Near, claimed: &mut BTreeSet<u32>, tick: u64) -> bool {
        let me = self.me;
        let abilities: Vec<(usize, String, AbilityRules)> = g.combat_kinds[m.kind].abilities.iter().enumerate().map(|(i, a)| (i, a.name.clone(), a.rules.clone())).collect();
        for (ai, name, rules) in abilities {
            let Some(range) = rules.range() else { continue };
            if matches!(rules, AbilityRules::Heal { .. }) || !g.can_use(m.id, ai) {
                continue;
            }
            // Enemies it could walk a little way to reach.
            let foes: Vec<usize> = near.within(m.pos, range + m.radius + 4 * T);
            let cloud_free = |c: Pos, r: i64, clouds: &[(Pos, i64, u64)]| !clouds.iter().any(|(p, pr, _)| p.dist(c) < (r + pr) * 2 / 3);
            let mut cloud = None;
            let target = match &rules {
                AbilityRules::Lockdown { condition, .. } => foes
                    .iter()
                    .map(|&i| &intel.seen[i])
                    .filter(|s| !claimed.contains(&s.id) && intel.power[s.kind] >= 500 && g.lockdown_fits(s.id, *condition) && g.fighter(s.id).is_some_and(|f| f.locked == 0))
                    .max_by_key(|s| (s.power, s.id))
                    .map(|s| (CastTarget::Unit(s.id), Some(s.id))),
                AbilityRules::Matrix { .. } => {
                    // A strong friend that's hurt and in the fight.
                    g.world
                        .units
                        .iter()
                        .filter(|u| u.owner == me && !u.hidden && u.id != m.id && u.pos.dist(m.pos) < range + 4 * T && intel.power[u.kind] >= 300 && !claimed.contains(&u.id))
                        .filter(|u| g.fighter(u.id).is_some_and(|f| f.matrix.is_none() && f.hp * 4 < g.max_hp(u.kind) * 3) && !near.within(u.pos, 6 * T).is_empty())
                        .max_by_key(|u| (intel.power[u.kind], u.id))
                        .map(|u| (CastTarget::Unit(u.id), Some(u.id)))
                }
                AbilityRules::Emp { radius, .. } => {
                    // Where the most enemy mana is.
                    let mana = |c: Pos| -> i64 { near.within(c, *radius).iter().map(|&i| g.fighter(intel.seen[i].id).map_or(0, |f| f.mana)).sum() };
                    foes.iter().map(|&i| &intel.seen[i]).map(|s| (mana(s.pos), s)).filter(|(v, _)| *v >= 150_000).max_by_key(|(v, s)| (*v, s.id)).map(|(_, s)| (CastTarget::Unit(s.id), None))
                }
                AbilityRules::PoisonCloud { radius, per_tick, ticks, .. } => {
                    let total = per_tick * *ticks as i64;
                    let worth = |c: Pos| -> i64 { near.within(c, *radius).iter().map(|&i| intel.seen[i].hp.min(total)).sum() };
                    foes.iter()
                        .map(|&i| &intel.seen[i])
                        .filter(|s| cloud_free(s.pos, *radius, &self.clouds))
                        .map(|s| (worth(s.pos), s))
                        .filter(|(v, _)| *v >= 240_000.min(total * 9 / 10))
                        .max_by_key(|(v, s)| (*v, s.id))
                        .map(|(_, s)| {
                            cloud = Some((s.pos, *radius, tick + *ticks as u64 / 2));
                            (CastTarget::Unit(s.id), None)
                        })
                }
                AbilityRules::SlowCloud { radius, ticks, .. } => {
                    let worth = |c: Pos| -> i64 { near.within(c, *radius).iter().map(|&i| intel.seen[i].power).sum() };
                    foes.iter()
                        .map(|&i| &intel.seen[i])
                        .filter(|s| cloud_free(s.pos, *radius, &self.clouds))
                        .map(|s| (worth(s.pos), s))
                        .filter(|(v, _)| *v >= 1200)
                        .max_by_key(|(v, s)| (*v, s.id))
                        .map(|(_, s)| {
                            cloud = Some((s.pos, *radius, tick + *ticks as u64 * 2 / 3));
                            (CastTarget::Unit(s.id), None)
                        })
                }
                AbilityRules::SpellAttack { damage, kind, .. } => foes
                    .iter()
                    .map(|&i| &intel.seen[i])
                    .filter(|s| !claimed.contains(&s.id))
                    .filter_map(|s| {
                        let def = g.unit_defenses(s.id, intel.enemy, s.kind)[type_index(*kind)];
                        let hit = damage * (1000 - def) / 1000;
                        // Most of the damage must count, on something worth it.
                        (s.hp * 10 >= hit * 6 && intel.power[s.kind] >= 600).then_some((s.hp.min(hit), s))
                    })
                    .max_by_key(|(v, s)| (*v, s.id))
                    .map(|(_, s)| (CastTarget::Unit(s.id), Some(s.id))),
                AbilityRules::Deathtouch { permille, targets, .. } => foes
                    .iter()
                    .map(|&i| &intel.seen[i])
                    .filter(|s| !claimed.contains(&s.id) && match targets {
                        Targets::Ground => !s.flies,
                        Targets::Air => s.flies,
                        Targets::Both => true,
                    })
                    .filter_map(|s| {
                        let def = g.unit_defenses(s.id, intel.enemy, s.kind)[2];
                        let hit = g.max_hp(s.kind) * permille / 1000 * (1000 - def) / 1000;
                        (hit >= 50_000 && s.hp * 10 >= hit * 8).then_some((hit, s))
                    })
                    .max_by_key(|(v, s)| (*v, s.id))
                    .map(|(_, s)| (CastTarget::Unit(s.id), Some(s.id))),
                _ => None,
            };
            if let Some((t, claim)) = target
                && g.cast(m.id, &name, t).is_ok()
            {
                if let Some(c) = claim {
                    claimed.insert(c);
                }
                self.clouds.extend(cloud);
                return true;
            }
        }
        false
    }
}
