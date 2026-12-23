//! What one player knows: only what its own units and buildings can see, plus
//! what it remembers. The bot never looks at anything the player couldn't.

use std::collections::BTreeMap;

use autorts_sim::combat::{AbilityRules, Target};
use autorts_sim::game::Game;
use autorts_sim::terrain::{Pos, TILE};

/// An enemy building, as last seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Known {
    pub kind: usize,
    pub x: i32,
    pub y: i32,
    /// The tick it was first seen finished, or, seen going up, the tick it's
    /// due to be.
    pub ready_at: u64,
}

/// An enemy unit in sight right now.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub id: u32,
    pub kind: usize,
    pub pos: Pos,
    pub hp: i64,
    pub flies: bool,
    /// Its fighting strength now (see `kind_power`), scaled by its health.
    pub power: i64,
}

/// An enemy fighter as last seen.
#[derive(Clone, Copy, Debug)]
pub struct Remembered {
    pub id: u32,
    pub kind: usize,
    pub pos: Pos,
    pub hp: i64,
    pub tick: u64,
    /// Whether it may still be where it was seen: not once that place has been
    /// in sight again without it.
    pub placed: bool,
}

pub struct Intel {
    pub me: u8,
    pub enemy: u8,
    /// The middle of each side's starting building.
    pub home: Pos,
    pub enemy_home: Pos,
    /// This side's way round of reading the map, the image of the other's.
    pub frame: crate::frame::Frame,
    /// Whether what's kept here is rounded as this side reads the map, so
    /// that the bot plays from one start as the image of how it plays from
    /// the other: from level 4 (`Bot::new`). The older bots round down, west
    /// and north, as they always did.
    pub alike: bool,
    /// Enemy buildings, as last seen, by id.
    pub known: BTreeMap<u32, Known>,
    /// The enemy has shown a unit that can turn invisible.
    pub seen_invisible: bool,
    /// The enemy's been seen with everything it takes to make one: the
    /// building that trains it and what it needs first. (Bot v4 goes by this
    /// too: a detector takes longer to put up than the unit takes to arrive.)
    pub hiders_possible: bool,
    /// The cheapest such unit. (What's not been seen of the enemy's army is
    /// taken to be these: a scout doesn't see them.)
    pub hider: Option<usize>,
    /// The earliest tick one could get here, if the enemy's kind of side has
    /// any at all: had it begun on what it still needed the moment its base
    /// was last looked at. (Something that sees them has to be up by then:
    /// a base that hasn't been looked at lately may have anything in it.)
    pub hider_due: Option<u64>,
    /// The enemy's army as far as it's known: the strength of every enemy fighter
    /// seen in the last few minutes and not seen to die.
    pub enemy_power: i64,
    /// Those fighters: strength and when last seen, by unit id.
    army_seen: BTreeMap<u32, (i64, u64, usize)>,
    /// Every enemy fighter seen and not seen to die (nor lost track of for three
    /// minutes), as last seen (bot v1 goes by these; bot v0 by the shorter memory above).
    roster: BTreeMap<u32, Remembered>,
    /// What the enemy fighters seen to die had cost, in all.
    pub killed_worth: u64,
    /// The enemy's workers seen in the last two minutes and not seen to die:
    /// kind, and when last seen.
    workers: BTreeMap<u32, (usize, u64)>,
    /// Enemy units in sight, refreshed by `look`.
    pub seen: Vec<Seen>,
    /// Every kind of enemy unit seen so far, in the order they were first seen.
    pub kinds_seen: Vec<usize>,
    /// Every kind of enemy building seen so far, likewise.
    pub buildings_seen: Vec<usize>,
    /// The ones in sight at the last `update`.
    last_seen: Vec<u32>,
    /// Enemy units near this player's buildings and workers, and their strength.
    pub threat: Option<(Pos, i64)>,
    /// Each unit kind's fighting strength at full health.
    pub power: Vec<i64>,
    /// Each building kind's, for buildings that attack.
    pub building_power: Vec<i64>,
    /// Places already searched for hidden buildings, since the last was found.
    pub searched: Vec<(i32, i32)>,
    /// The tick the enemy's start was last in sight, if it ever was.
    pub scouted_at: Option<u64>,
}

/// A unit kind's fighting strength, from its numbers alone: the root of damage a
/// second times health, with a bonus for range. A kind with no attack counts as
/// the form it switches to, or a little for its spells.
pub fn kind_power(g: &Game, kind: usize) -> i64 {
    let own = attack_power(&g.combat_kinds[kind].attacks, g.combat_kinds[kind].health);
    if own > 0 {
        return own;
    }
    let ck = &g.combat_kinds[kind];
    let form = ck
        .abilities
        .iter()
        .filter_map(|a| match &a.rules {
            AbilityRules::Transform { into } => into.iter().map(|&k| attack_power(&g.combat_kinds[k].attacks, g.combat_kinds[k].health)).max(),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    // Only forms it can switch to freely count (a Lurker and its burrowed form), not
    // what it could become at a price.
    let two_way = ck.abilities.iter().any(|a| match &a.rules {
        AbilityRules::Transform { into } => into.iter().any(|&k| {
            g.combat_kinds[k].abilities.iter().any(|b| matches!(&b.rules, AbilityRules::Transform { into } if into.contains(&kind)))
        }),
        _ => false,
    });
    if two_way && form > 0 {
        return form;
    }
    if ck.abilities.iter().any(|a| a.rules.mana() > 0 || matches!(a.rules, AbilityRules::Heal { .. } | AbilityRules::Buff { .. })) {
        let c = g.units[kind].cost;
        return ((c.matter + c.energy) as i64 * 10 / 6).max(50);
    }
    0
}

/// Whether a kind of unit fights: it has an attack of its own, or a form it
/// switches to and back has one (a Lurker, which only strikes dug in).
pub fn fights(g: &Game, kind: usize) -> bool {
    !g.combat_kinds[kind].attacks.is_empty() || crate::tactics::forms(g, kind).iter().any(|&f| !g.combat_kinds[f].attacks.is_empty())
}

/// Strength in tenths: a Marine is about 250.
pub fn attack_power(attacks: &[autorts_sim::combat::AttackRules], health: i64) -> i64 {
    attacks
        .iter()
        .map(|a| {
            let dps = a.damage as f64 / 1000.0 * 24.0 / a.cooldown.max(1) as f64 * if a.area.is_some() { 1.4 } else { 1.0 };
            let range = a.range as f64 / TILE as f64;
            ((dps * health as f64 / 1000.0).sqrt() * (1.0 + 0.1 * (range - 1.0).max(0.0)) * 10.0) as i64
        })
        .max()
        .unwrap_or(0)
}

impl Intel {
    pub fn new(g: &Game, me: u8) -> Intel {
        let enemy = 3 - me;
        let start = |p: u8| {
            let (x, y) = g.start_tile(p).unwrap_or((0, 0));
            Pos::new(x * TILE + 2 * TILE, y * TILE + 3 * TILE / 2)
        };
        Intel {
            me,
            enemy,
            home: start(me),
            enemy_home: start(enemy),
            frame: crate::frame::Frame::of(g, start(me), start(enemy)),
            alike: false,
            known: BTreeMap::new(),
            seen_invisible: false,
            hiders_possible: false,
            hider: None,
            hider_due: None,
            enemy_power: 0,
            army_seen: BTreeMap::new(),
            roster: BTreeMap::new(),
            killed_worth: 0,
            workers: BTreeMap::new(),
            seen: Vec::new(),
            last_seen: Vec::new(),
            kinds_seen: Vec::new(),
            buildings_seen: Vec::new(),
            threat: None,
            power: (0..g.units.len()).map(|k| kind_power(g, k)).collect(),
            building_power: (0..g.building_kinds.len())
                .map(|k| attack_power(&g.building_combat[k].attacks, g.building_kinds[k].hp))
                .collect(),
            searched: Vec::new(),
            scouted_at: None,
        }
    }

    /// What the enemy's army is made of, as far as it's known: each unit kind and
    /// the strength seen of it, strongest first.
    pub fn enemy_mix(&self) -> Vec<(usize, i64)> {
        let mut by_kind: BTreeMap<usize, i64> = BTreeMap::new();
        for (power, _, kind) in self.army_seen.values() {
            *by_kind.entry(*kind).or_insert(0) += power;
        }
        let mut mix: Vec<(usize, i64)> = by_kind.into_iter().collect();
        mix.sort_by_key(|&(k, p)| (std::cmp::Reverse(p), k));
        mix
    }

    /// What it knows, without the places, for `trace`.
    pub fn says(&self) -> String {
        format!(
            "enemy power {}, threat {:?}, buildings {:?}, fighters remembered {:?}, lately {:?}, workers {:?}, kinds seen {:?} and {:?}, hiders {:?}, killed {}",
            self.enemy_power,
            self.threat.map(|t| t.1),
            self.known.iter().map(|(id, k)| (*id, k.kind, k.ready_at)).collect::<Vec<_>>(),
            self.roster.values().map(|r| (r.id, r.kind, r.hp, r.tick, r.placed)).collect::<Vec<_>>(),
            self.army_seen,
            self.workers,
            self.kinds_seen,
            self.buildings_seen,
            (self.seen_invisible, self.hiders_possible, self.hider, self.hider_due),
            self.killed_worth
        )
    }

    /// The enemy's fighters as remembered: every one seen and not seen to die,
    /// nor lost track of for three minutes.
    pub fn roster(&self) -> impl Iterator<Item = &Remembered> {
        self.roster.values()
    }

    /// Whether one of the enemy's units is remembered at all: seen, and not seen to die.
    pub fn remembers(&self, id: u32) -> bool {
        self.roster.contains_key(&id) || self.workers.contains_key(&id)
    }

    /// The enemy's workers as remembered, by kind.
    pub fn enemy_workers(&self) -> impl Iterator<Item = usize> + '_ {
        self.workers.values().map(|w| w.0)
    }

    /// A unit's strength now.
    pub fn unit_power(&self, g: &Game, id: u32) -> i64 {
        let Some(u) = g.world.unit(id) else { return 0 };
        let Some(f) = g.fighter(id) else { return 0 };
        self.power[u.kind] * (f.hp.max(0) * 2 + g.max_hp(u.kind)) / (3 * g.max_hp(u.kind).max(1))
    }

    /// Refreshes the enemy units in sight. Cheap enough to call several times a second.
    pub fn look(&mut self, g: &Game) {
        self.seen.clear();
        for u in &g.world.units {
            if u.owner == self.me || !g.can_see(self.me, Target::Unit(u.id)) {
                continue;
            }
            if !self.kinds_seen.contains(&u.kind) {
                self.kinds_seen.push(u.kind);
            }
            let hp = g.fighter(u.id).map_or(0, |f| f.hp);
            let max = g.max_hp(u.kind).max(1);
            self.seen.push(Seen {
                id: u.id,
                kind: u.kind,
                pos: u.pos,
                hp,
                flies: g.combat_kinds[u.kind].flies,
                power: self.power[u.kind] * (hp.max(0) * 2 + max) / (3 * max),
            });
        }
    }

    /// Once a second: remembers buildings, notices invisibility, and works out
    /// whether this player's bases are under threat.
    pub fn update(&mut self, g: &Game) {
        self.look(g);
        for b in &g.buildings {
            if b.owner != self.me && g.can_see(self.me, Target::Building(b.id)) {
                if !self.buildings_seen.contains(&b.kind) {
                    self.buildings_seen.push(b.kind);
                }
                let tick = g.world.tick;
                let ready_at = if b.complete { self.known.get(&b.id).map_or(tick, |k| k.ready_at.min(tick)) } else { tick + b.build_ticks_left as u64 };
                if self.known.insert(b.id, Known { kind: b.kind, x: b.x, y: b.y, ready_at }).is_none() {
                    self.searched.clear();
                }
            }
        }
        // Forget buildings that are seen to be gone: any tile of where one
        // stood in view, and no building. (It went by the building's
        // north-west tile, which is its near corner from one end of a map and
        // its far corner from the other: of two bots walking up to where a
        // building had been, one forgot it sooner. maps/README.md, "Found
        // while drawing them", 3r.)
        let (me, alike) = (self.me, self.alike);
        self.known.retain(|id, k| {
            let kind = &g.building_kinds[k.kind];
            let in_view = if alike { (k.y..k.y + kind.h).any(|y| (k.x..k.x + kind.w).any(|x| g.visible(me, x, y))) } else { g.visible(me, k.x, k.y) };
            g.building(*id).is_some() || !in_view
        });
        if !self.seen_invisible {
            // Seeing a unit that can hide whenever it likes is warning enough. One
            // that needs research first only counts once it's been seen to vanish:
            // in sight a second ago, and now gone from a place still in view.
            let free = |k: usize| g.combat_kinds[k].abilities.iter().any(|a| matches!(a.rules, AbilityRules::Invisibility { .. }) && a.research.is_none());
            let shown = self.seen.iter().any(|s| {
                free(s.kind) || g.combat_kinds[s.kind].abilities.iter().any(|a| a.research.is_none() && matches!(&a.rules, AbilityRules::Transform { into } if into.iter().any(|&k| free(k))))
            });
            let me = self.me;
            let vanished = self.last_seen.iter().any(|&id| {
                g.invisible(id) && !g.can_see(me, Target::Unit(id)) && g.world.unit(id).is_some_and(|u| g.visible(me, u.pos.tile().0, u.pos.tile().1))
            });
            self.seen_invisible = shown || vanished;
        }
        if !self.hiders_possible {
            let faction = g.player(self.enemy).faction;
            let seen = |b: usize| self.buildings_seen.contains(&b) || (g.building_kinds[b].faction == faction && g.building_kinds[b].start_count > 0);
            let free = |k: usize| g.combat_kinds[k].abilities.iter().any(|a| matches!(a.rules, AbilityRules::Invisibility { .. }) && a.research.is_none());
            let hides = |k: usize| free(k) || g.combat_kinds[k].abilities.iter().any(|a| a.research.is_none() && matches!(&a.rules, AbilityRules::Transform { into } if into.iter().any(|&i| free(i))));
            self.hider = (0..g.units.len())
                .filter(|&u| g.units[u].faction == faction && g.units[u].gather.is_empty() && fights(g, u) && hides(u))
                // (Or with the unit itself: one seen striking is proof enough.)
                .filter(|&u| self.kinds_seen.contains(&u) || (g.units[u].requires.iter().all(|&r| seen(r)) && (0..g.building_kinds.len()).any(|b| g.building_kinds[b].trains.contains(&u) && seen(b))))
                .min_by_key(|&u| (g.units[u].cost.matter + g.units[u].cost.energy, u));
            self.hiders_possible = self.hider.is_some();
            // (What it's not been seen with takes as long as it takes to
            // build, the unit as long as it takes to make, and the way here
            // as long as it takes to walk.)
            let from = self.scouted_at.unwrap_or(0);
            let way = self.home.dist(self.enemy_home);
            self.hider_due = (0..g.units.len())
                .filter(|&u| g.units[u].faction == faction && g.units[u].gather.is_empty() && fights(g, u) && hides(u))
                .filter_map(|u| {
                    let made_in = (0..g.building_kinds.len()).filter(|&b| g.building_kinds[b].trains.contains(&u));
                    let place = if made_in.clone().any(seen) { 0 } else { made_in.map(|b| g.building_kinds[b].build_ticks).min()? };
                    let needs: u32 = g.units[u].requires.iter().filter(|&&r| !seen(r)).map(|&r| g.building_kinds[r].build_ticks).sum();
                    let speed = (g.world.kinds[u].speed as i64).max(1);
                    Some(from + (place + needs + g.units[u].build_ticks) as u64 + (way / speed) as u64)
                })
                .min();
        }
        let (hx, hy) = self.tile_of(self.enemy_home);
        if g.visible(self.me, hx, hy) {
            self.scouted_at = Some(g.world.tick);
        }
        // The enemy's army, as far as it has shown itself: workers don't count.
        let tick = g.world.tick;
        for s in self.seen.iter().filter(|s| g.units[s.kind].gather.is_empty() && self.power[s.kind] > 0) {
            self.army_seen.insert(s.id, (s.power, tick, s.kind));
            self.roster.insert(s.id, Remembered { id: s.id, kind: s.kind, pos: s.pos, hp: s.hp, tick, placed: true });
        }
        // A remembered unit is forgotten after a while, or when it's seen to die: in
        // sight a second ago, and gone now. One that dies out of sight is still
        // counted, since the player couldn't know.
        let died: Vec<u32> = self.last_seen.iter().copied().filter(|id| g.world.unit(*id).is_none()).collect();
        self.army_seen.retain(|id, (_, at, _)| !died.contains(id) && tick < *at + 150 * 24);
        self.enemy_power = self.army_seen.values().map(|v| v.0).sum();
        for s in self.seen.iter().filter(|s| !g.units[s.kind].gather.is_empty()) {
            self.workers.insert(s.id, (s.kind, tick));
        }
        self.workers.retain(|id, (_, at)| !died.contains(id) && tick < *at + 120 * 24);
        for id in &died {
            if let Some(r) = self.roster.remove(id) {
                self.killed_worth += crate::planner::worth(g, r.kind) as u64;
            }
        }
        // One that's been lost track of (not where it was, when that place was
        // next in sight) and hasn't turned up in three minutes is given up: it
        // may well have died where nobody saw. One that could still be where it
        // was last seen is kept however long ago that was.
        self.roster.retain(|_, r| r.placed || tick < r.tick + 180 * 24);
        let me = self.me;
        for r in self.roster.values_mut().filter(|r| r.placed && r.tick != tick) {
            let (x, y) = r.pos.tile();
            if g.visible(me, x, y) {
                r.placed = false;
            }
        }
        self.last_seen = self.seen.iter().map(|s| s.id).collect();
        // Threats: enemy fighters within 10 tiles of one of this player's buildings.
        let near = 10 * TILE as i64;
        let mut sum = (0i64, 0i64, 0i64, 0i64);
        for s in &self.seen {
            if self.power[s.kind] == 0 {
                continue;
            }
            let close = g.buildings.iter().any(|b| b.owner == self.me && g.building_center(b).dist(s.pos) < near);
            if close {
                sum = (sum.0 + s.pos.x as i64, sum.1 + s.pos.y as i64, sum.2 + 1, sum.3 + s.power);
            }
        }
        let frame = if self.alike { self.frame } else { crate::frame::Frame::as_drawn() };
        self.threat = (sum.2 > 0).then(|| (Pos::new(frame.x(sum.0, sum.2) as i32, frame.y(sum.1, sum.2) as i32), sum.3));
    }

    /// Where to go to destroy enemy buildings: the known one nearest to `from`; or
    /// the enemy's start, until it's been seen empty; or the next place to search.
    /// The tile a place is in: for a place exactly on the line between two
    /// tiles, as this side reads the map from level 4 (`Frame::tile`), and the
    /// eastern or southern one before.
    pub fn tile_of(&self, p: Pos) -> (i32, i32) {
        if self.alike { self.frame.tile(p) } else { p.tile() }
    }

    pub fn attack_target(&mut self, g: &Game, from: Pos) -> Pos {
        let centre = |k: &Known| {
            let bk = &g.building_kinds[k.kind];
            Pos::new(k.x * TILE + bk.w * TILE / 2, k.y * TILE + bk.h * TILE / 2)
        };
        if let Some(k) = self.known.values().min_by_key(|k| centre(k).dist(from)) {
            return centre(k);
        }
        // Search: the enemy's start, then the base spots, then the energy nodes, then
        // everywhere, nearest first. A place counts as searched once it's in sight.
        let mut places: Vec<(i32, i32)> = vec![self.tile_of(self.enemy_home)];
        let (w, h) = (g.world.map.width() as i32, g.world.map.height() as i32);
        if self.alike {
            // (The same places as below, as this side reads the map: the
            // tile at a spot's middle, the one past the first corner of a
            // patch, and a grid from the first corner of the map.)
            let read = |x: i32, y: i32| self.tile_of(self.frame.as_read(Pos::new(x * TILE + TILE / 2, y * TILE + TILE / 2), w * TILE, h * TILE));
            places.extend(g.base_spots().into_iter().map(|(x, y)| self.tile_of(Pos::new(x * TILE + 2 * TILE, y * TILE + 3 * TILE / 2))));
            places.extend(g.nodes.iter().filter(|n| n.rect.2 > 1).map(|n| {
                let (x, y) = self.frame.corner_past(n.rect);
                (x, y)
            }));
            let mut grid: Vec<(i32, i32)> = (4..h).step_by(8).flat_map(|y| (4..w).step_by(8).map(move |x| (x, y))).map(|(x, y)| read(x, y)).collect();
            grid.sort_by_key(|&(x, y)| self.frame.key(Pos::tile_center(x, y)));
            places.extend(grid);
        } else {
            places.extend(g.base_spots().into_iter().map(|(x, y)| (x + 2, y + 1)));
            places.extend(g.nodes.iter().filter(|n| n.rect.2 > 1).map(|n| (n.rect.0, n.rect.1 + n.rect.3)));
            for y in (4..h).step_by(8) {
                for x in (4..w).step_by(8) {
                    places.push((x, y));
                }
            }
        }
        let me = self.me;
        for &p in &places {
            if g.visible(me, p.0, p.1) && !self.searched.contains(&p) {
                self.searched.push(p);
            }
        }
        let first = places[0];
        if !self.searched.contains(&first) {
            return Pos::tile_center(first.0, first.1);
        }
        let next = places.iter().filter(|p| !self.searched.contains(p)).min_by_key(|p| Pos::tile_center(p.0, p.1).dist(from));
        match next {
            Some(p) => Pos::tile_center(p.0, p.1),
            None => {
                // Everything's been looked at: start again.
                self.searched.clear();
                self.enemy_home
            }
        }
    }
}
