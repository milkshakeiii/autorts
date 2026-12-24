//! Which spells a unit casts, and when: bot v5's way.
//!
//! Every spell a unit could cast now is reckoned at what it would come to, in thousandths
//! of a resource: damage at what the health it takes is worth, a stun or a slow at the
//! damage its target won't do meanwhile, a shield at the health it saves, a boost at the
//! damage it adds. Off that come the blows the caster misses meanwhile, its mana, and what
//! a better spell of its own would have made of that mana. The best is cast, if anything's
//! left of it.
//!
//! Bot v4 and those before it (`Tactics::cast_spells`) cast the first of a card's spells
//! that comes up to a mark of its own, by its target's strength. Cheap units that shoot and
//! fliers never came up to the marks, though they're worth the most for their health, and a
//! weak spell written first on a card took the mana of a strong one. In even fights between
//! drafted armies this way, with what else bot v5 does better in a fight (`Tactics::micro`),
//! wins 67% and 72% of the time (the `microlab` example, two runs, 2026-12-22). In whole
//! matches it's worth less, and that isn't certain: 53.6% of 224, 1.8 points either way.
//! There it kills 148 of the enemy's army for each 100 it loses, and not 118.
//!
//! High ground isn't in it. In the rules it gives sight and nothing else: whoever's below
//! can't see up, and so can't shoot. That's one strike in 27 on a side's fighters, by one
//! they can't see and nearly always from above, and half of those were already fighting
//! something they could see (2026-12-22).

use super::*;

/// What a point of mana is worth, in thousandths of a resource. (Between 100 and 700 it
/// made no difference, 2026-12-22.)
const MANA: i64 = 300;
/// How far round a unit counts as the fight it's in.
const ABOUT: i64 = 12 * T;
const SEC: i64 = TICKS_PER_SECOND as i64;

/// A spell on its way: cast and not yet taken effect, or its caster still walking up.
pub(super) struct Underway {
    caster: u32,
    target: CastTarget,
    /// For one that takes in all round its target: where that is, and how far round.
    round: Option<(Pos, i64)>,
}

/// How a unit has been hurt of late.
#[derive(Clone, Copy, Debug)]
pub(super) struct Hurt {
    /// Its health at the last look.
    hp: i64,
    /// What it's losing in a second, going by the last second or so.
    rate: i64,
}

/// A spell aimed at something: what it would come to, how far off it is, and where.
#[derive(Clone, Copy)]
struct Aim {
    value: i64,
    gap: i64,
    at: Pos,
    target: CastTarget,
}

/// A caster, what's about it, and what things are worth there.
struct Scene<'a> {
    t: &'a Tactics,
    g: &'a Game,
    intel: &'a Intel,
    m: &'a Me,
    near: &'a Near<'a>,
    /// The health each enemy has left after what's already on its way to it.
    left: &'a [i64],
    underway: &'a [Underway],
    /// This side's fighters about, itself among them.
    friends: Vec<&'a Me>,
    /// What a point of health is worth on average, the enemy's and this side's.
    theirs: i64,
    ours: i64,
    /// What each does in a second on average, and what health an enemy has.
    their_dps: i64,
    our_dps: i64,
    their_hp: i64,
    /// How long the fight has left, in ticks: the enemy's health about, over what this
    /// side's units about take of it.
    lasts: i64,
    /// Whether the caster has something to hit where it stands.
    busy: bool,
    retreating: bool,
}

/// So much health, in thousandths, at so much a point.
fn of_health(hp: i64, dense: i64) -> i64 {
    hp.max(0) * dense / 1000
}

/// What's done in so many ticks at so much a second, likewise.
fn of_time(dps: i64, ticks: i64, dense: i64) -> i64 {
    of_health(dps * ticks.max(0) / SEC, dense)
}

/// How far round its target a spell takes effect, if it's one that does.
fn round_of(rules: &AbilityRules) -> Option<i64> {
    match *rules {
        AbilityRules::Emp { radius, .. } | AbilityRules::PoisonCloud { radius, .. } | AbilityRules::SlowCloud { radius, .. } => Some(radius),
        _ => None,
    }
}

/// Whether an ability's one of the spells and boosts weighed here. (Blinking and turning
/// invisible go with where a unit's going, and changing form with what it's to fight.)
fn weighed(rules: &AbilityRules) -> bool {
    !matches!(rules, AbilityRules::Blink { .. } | AbilityRules::Invisibility { .. } | AbilityRules::Transform { .. })
}

/// Whether a side has done the research an ability needs, if it needs any.
fn researched(g: &Game, owner: u8, a: &AbilityInfo) -> bool {
    a.research.as_ref().is_none_or(|r| g.player(owner).research.get(r).is_some_and(|n| *n > 0))
}

impl Tactics {
    /// The spells of this side's on their way.
    pub(super) fn underway(&self, g: &Game) -> Vec<Underway> {
        let mut out = Vec::new();
        for (&caster, f) in &g.fighters {
            let (ability, target) = match (&f.casting, &f.order) {
                (Some(c), _) => (c.ability, c.target),
                (None, Order::Cast { ability, target }) => (*ability, *target),
                _ => continue,
            };
            let Some(u) = g.world.unit(caster).filter(|u| u.owner == self.me) else { continue };
            out.push(Underway { caster, target, round: Self::lands(g, u.kind, ability, target) });
        }
        out
    }

    /// Where a spell lands and how far round it takes effect, if it's one that does.
    fn lands(g: &Game, kind: usize, ability: usize, target: CastTarget) -> Option<(Pos, i64)> {
        let r = round_of(&g.combat_kinds[kind].abilities[ability].rules)?;
        let at = match target {
            CastTarget::Unit(id) => g.world.unit(id)?.pos,
            CastTarget::Point(p) => p,
            _ => return None,
        };
        Some((at, r))
    }

    /// Keeps up how each of this side's units is being hurt, at every look.
    pub(super) fn feel(&mut self, g: &Game, mine: &[Me]) {
        for m in mine {
            let h = self.hurt.entry(m.id).or_insert(Hurt { hp: m.hp, rate: 0 });
            let lost = (h.hp - m.hp).max(0) * SEC / MICRO_EVERY as i64;
            h.rate = (h.rate * 3 + lost) / 4;
            h.hp = m.hp;
        }
        self.hurt.retain(|id, _| g.world.unit(*id).is_some());
    }

    /// Turns a unit's blows that cost something on or off.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pays(&self, g: &mut Game, intel: &Intel, m: &Me, near: &Near, mine: &[Me], left: &[i64], max_hp: i64) {
        let ck = &g.combat_kinds[m.kind];
        if !ck.abilities.iter().any(|a| a.rules.switches()) {
            return;
        }
        let Some(f) = g.fighter(m.id) else { return };
        let mut turn: Vec<(usize, bool)> = Vec::new();
        {
            let scene = Scene::of(self, g, intel, m, near, mine, left, &[], false);
            let fight = scene.as_ref().is_some_and(|s| near.within(m.pos, ABOUT).iter().any(|&i| left[i] > 0 && s.info(intel.seen[i].kind).fighter));
            for (ai, a) in ck.abilities.iter().enumerate() {
                let AbilityRules::EnhancedAttack { mana, health, damage_percent, ref effects } = a.rules else { continue };
                if !a.rules.switches() {
                    continue;
                }
                let on = f.switched_off & (1 << ai) == 0;
                let want = scene.as_ref().is_some_and(|s| {
                    let blow = ck.attacks.iter().map(|x| x.damage).max().unwrap_or(0);
                    let more = damage_percent.max(if effects.is_empty() { 0 } else { 40 });
                    let adds = of_health(blow * more / 100, s.theirs);
                    // The mana its spells want is theirs, unless its blows make more of it.
                    let best = ck.abilities.iter().map(|o| s.usual(&o.rules)).max().unwrap_or(0);
                    let keep = if mana > 0 && adds * 1000 / mana >= best { 0 } else { ck.abilities.iter().map(|a| a.rules.mana()).max().unwrap_or(0) };
                    let spare = mana == 0 || f.mana >= keep + mana;
                    let healthy = health == 0 || (m.hp * 100 >= max_hp * if on { 25 } else { 35 } && adds > of_health(health, s.info(m.kind).dense));
                    fight && spare && healthy
                });
                if on != want {
                    turn.push((ai, want));
                }
            }
        }
        for (ai, on) in turn {
            g.switch(m.id, ai, on);
        }
    }

    /// Casts the best of what a unit could cast now, if it's worth casting. `walking` is
    /// what it's already on its way to cast, if anything. Whether it's casting.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn cast_best(&mut self, g: &mut Game, intel: &Intel, m: &Me, near: &Near, mine: &[Me], left: &[i64], underway: &mut Vec<Underway>, retreating: bool, walking: Option<(usize, CastTarget)>) -> bool {
        let ck = &g.combat_kinds[m.kind];
        if !ck.abilities.iter().enumerate().any(|(ai, a)| a.cast.is_some() && weighed(&a.rules) && g.can_use(m.id, ai)) {
            return false;
        }
        let best = Scene::of(self, g, intel, m, near, mine, left, underway, retreating).and_then(|s| s.best(walking));
        let Some((ai, target)) = best else {
            // (What it was walking up to cast isn't worth it any more.)
            if walking.is_some() {
                g.order_stop_units(&[m.id]);
            }
            return false;
        };
        if walking == Some((ai, target)) {
            return true;
        }
        let round = Self::lands(g, m.kind, ai, target);
        let name = g.combat_kinds[m.kind].abilities[ai].name.clone();
        if g.cast(m.id, &name, target).is_err() {
            return false;
        }
        self.sent.insert(m.id, (ai, target));
        underway.retain(|u| u.caster != m.id);
        underway.push(Underway { caster: m.id, target, round });
        true
    }

    /// Whether a healer that fights is to mend somebody while its weapon readies, instead
    /// of going after the next enemy. (Healing goes on under orders to hold, and not under
    /// orders to attack.) It's worth less than its blows, so it's only between them.
    pub(super) fn mends_between_blows(&self, g: &Game, m: &Me, mine: &[Me]) -> bool {
        let Some((ai, _, _, reach)) = g.combat_kinds[m.kind].heals() else { return false };
        let Some(f) = g.fighter(m.id) else { return false };
        f.mana >= 2_000
            && f.swings.is_empty()
            && f.ability_cooldowns[ai] as u64 <= MICRO_EVERY
            && f.cooldowns.iter().all(|c| *c as u64 > MICRO_EVERY)
            && mine.iter().any(|o| o.id != m.id && o.hp < g.max_hp(o.kind) && o.pos.dist(m.pos) - o.radius - m.radius <= reach)
    }

    /// Whether a unit has the mana to blink and still cast the dearest of its spells.
    pub(super) fn mana_to_blink(g: &Game, m: &Me) -> bool {
        let Some(owner) = g.world.unit(m.id).map(|u| u.owner) else { return false };
        let dearest = |blinks: bool| {
            let costs = g.combat_kinds[m.kind].abilities.iter().filter(|a| matches!(a.rules, AbilityRules::Blink { .. }) == blinks && a.rules.range().is_some() && researched(g, owner, a));
            costs.map(|a| a.rules.mana()).max().unwrap_or(0)
        };
        g.fighter(m.id).is_some_and(|f| f.mana >= dearest(true) + dearest(false))
    }
}

impl<'a> Scene<'a> {
    /// `None` with no enemy about.
    #[allow(clippy::too_many_arguments)]
    fn of(t: &'a Tactics, g: &'a Game, intel: &'a Intel, m: &'a Me, near: &'a Near<'a>, mine: &'a [Me], left: &'a [i64], underway: &'a [Underway], retreating: bool) -> Option<Scene<'a>> {
        let foes: Vec<usize> = near.within(m.pos, ABOUT).into_iter().filter(|&i| left[i] > 0).collect();
        if foes.is_empty() {
            return None;
        }
        let friends: Vec<&Me> = mine.iter().filter(|o| t.kinds[o.kind].fighter && o.pos.dist(m.pos) < ABOUT).collect();
        let (mut theirs, mut their_dps, mut their_hp) = (0, 0, 0);
        for &i in &foes {
            let k = &t.kinds[intel.seen[i].kind];
            theirs += k.dense;
            their_dps += k.dps;
            their_hp += left[i];
        }
        let (mut ours, mut our_dps) = (0, 0);
        for o in &friends {
            ours += t.kinds[o.kind].dense;
            our_dps += t.kinds[o.kind].dps;
        }
        let (n, of) = (foes.len() as i64, (friends.len() as i64).max(1));
        let info = &t.kinds[m.kind];
        // (Its units strike about half the time. In even fights it made no difference to go
        // by this: it's so that a stun isn't spent on the last of them. 2026-12-22.)
        let lasts = (their_hp * 2 * SEC / our_dps.max(1)).min(60 * SEC);
        let busy = foes.iter().any(|&i| {
            let s = &intel.seen[i];
            s.pos.dist(m.pos) - m.radius - g.world.kinds[s.kind].radius as i64 <= info.range + T / 4
        });
        Some(Scene { t, g, intel, m, near, left, underway, friends, theirs: theirs / n, ours: ours / of, their_dps: their_dps / n, our_dps: our_dps / of, their_hp: their_hp / n, lasts, busy, retreating })
    }

    fn info(&self, kind: usize) -> &KindInfo {
        &self.t.kinds[kind]
    }

    fn foe(&self, i: usize) -> &Seen {
        &self.intel.seen[i]
    }

    fn radius(&self, kind: usize) -> i64 {
        self.g.world.kinds[kind].radius as i64
    }

    fn to_foe(&self, i: usize) -> i64 {
        let s = self.foe(i);
        s.pos.dist(self.m.pos) - self.m.radius - self.radius(s.kind)
    }

    fn to_friend(&self, o: &Me) -> i64 {
        o.pos.dist(self.m.pos) - o.radius - self.m.radius
    }

    /// One that's nearly dead does less in the time: a third of what it would for certain,
    /// and the rest by its health. In thousandths.
    fn life(&self, hp: i64, kind: usize) -> i64 {
        let max = self.g.max_hp(kind).max(1);
        (hp.max(0) * 2 + max) * 1000 / (3 * max)
    }

    /// How much of a fight it is, in thousandths: something that'll be dead in a moment
    /// anyway isn't worth a spell. (With three seconds for a moment, and mana worth keeping
    /// even when it's full, half the spells there were enemies for in matches' small fights
    /// weren't cast: a Deathtouch 2.9 times a match and not 6.2, for no more matches won.
    /// 2026-12-22.)
    fn doubt(&self) -> i64 {
        (self.lasts * 1000 / SEC).min(1000)
    }

    /// What damage to an enemy comes to: what it takes of the health it has left.
    fn taken(&self, i: usize, damage: i64) -> i64 {
        let info = self.info(self.foe(i).kind);
        let v = of_health(self.left[i].min(damage), info.dense) * self.doubt() / 1000;
        // A worker doesn't hit back.
        if info.worker { v / 3 } else { v }
    }

    /// What it comes to that an enemy does nothing for a while.
    fn stops(&self, s: &Seen, ticks: i64) -> i64 {
        of_time(self.info(s.kind).dps, ticks.min(self.lasts), self.ours)
    }

    /// What a friend does in a while. (It isn't at it all the time.)
    fn gives(&self, o: &Me, ticks: i64) -> i64 {
        of_time(self.info(o.kind).dps, ticks.min(self.lasts), self.theirs) * self.life(o.hp, o.kind) / 1000 * 7 / 10
    }

    /// Whether an enemy is in the fight, or about to be.
    fn engaged(&self, s: &Seen) -> bool {
        let reach = self.info(s.kind).range + self.radius(s.kind) + 2 * T;
        self.friends.iter().any(|o| o.pos.within(s.pos, reach + o.radius))
    }

    /// What a spell usually comes to, for each point of its mana.
    fn usual(&self, rules: &AbilityRules) -> i64 {
        let dps = self.info(self.m.kind).dps;
        let v = match rules {
            AbilityRules::SpellAttack { damage, .. } => of_health(*damage, self.theirs) * 8 / 10,
            AbilityRules::Deathtouch { permille, .. } => of_health(self.their_hp * permille / 1000, self.theirs) * 3 / 2,
            AbilityRules::Lockdown { ticks, .. } => of_time(self.their_dps, *ticks as i64, self.ours),
            AbilityRules::PoisonCloud { per_tick, ticks, .. } => of_health(per_tick * *ticks as i64, self.theirs) * 3 / 2,
            AbilityRules::SlowCloud { attack_percent, ticks, .. } => of_time(self.their_dps, *ticks as i64, self.ours) * attack_percent / 100 * 5 / 2,
            AbilityRules::Matrix { absorbs, .. } => of_health(*absorbs, self.ours),
            AbilityRules::Buff { on, raises, ticks, .. } if *on != BuffOn::Aura => {
                let each = of_time(self.our_dps, *ticks as i64, self.theirs) * (raises.damage_percent + raises.attack_percent) / 100 / 2;
                each * if *on == BuffOn::Area { 3 } else { 1 }
            }
            AbilityRules::Stim { attack_percent, ticks, .. } => of_time(dps, *ticks as i64, self.theirs) * attack_percent / 100 * 7 / 10,
            _ => return 0,
        };
        v / (rules.mana() / 1000).max(1)
    }

    /// The better of two aims at a spell: of two worth the same the nearer, and then by how
    /// this side reads the map.
    fn better(&self, a: &Aim, b: &Aim) -> std::cmp::Ordering {
        let key = |x: &Aim| (x.value, -x.gap, std::cmp::Reverse(self.intel.frame.key(x.at)));
        key(a).cmp(&key(b))
    }

    /// The spell to cast now and at what, if any's worth casting.
    fn best(&self, walking: Option<(usize, CastTarget)>) -> Option<(usize, CastTarget)> {
        let abilities = &self.g.combat_kinds[self.m.kind].abilities;
        // (Nothing waits for one that's still to be researched.)
        let rates: Vec<i64> = abilities.iter().map(|a| if a.rules.mana() > 0 && researched(self.g, self.t.me, a) { self.usual(&a.rules) } else { 0 }).collect();
        let has = self.g.fighter(self.m.id).map_or(0, |f| f.mana);
        let most = self.g.max_mana(self.t.me, self.m.kind).max(1);
        let mut best: Option<(i64, usize, CastTarget)> = None;
        for (ai, a) in abilities.iter().enumerate() {
            let Some(cast) = a.cast.as_ref().filter(|_| self.g.can_use(self.m.id, ai)) else { continue };
            let Some(aim) = self.aim(ai, &a.rules, cast.1.ticks_to(0) as i64) else { continue };
            // Its mana is worth keeping, less so the more there is of it, and full it's worth
            // nothing: no more comes in.
            let mana = a.rules.mana();
            let keep = mana / 1000 * MANA * (most - has).max(0) / most;
            // And a spell that comes to more shouldn't have to wait for it. (Nor ever for a
            // boost, which takes the mana again the moment it's there: where Stim shares a
            // card with a stun, that scored 46 in even fights. 2026-12-22.)
            let short = |o: &AbilityInfo| (o.rules.mana() - (has - mana)).clamp(0, mana) / 1000;
            let waits = abilities.iter().zip(&rates).filter(|(o, r)| o.rules.mana() > 0 && **r > rates[ai]).map(|(o, r)| short(o) * r).max().unwrap_or(0);
            if waits > 0 && matches!(a.rules, AbilityRules::Stim { .. }) {
                continue;
            }
            let mut value = aim.value - keep - waits;
            // (What it's already walking up to cast, unless something's clearly better.)
            if walking == Some((ai, aim.target)) {
                value = value * 5 / 4 + 1;
            }
            if value > 0 && best.is_none_or(|b| value > b.0) {
                best = Some((value, ai, aim.target));
            }
        }
        best.map(|(_, ai, target)| (ai, target))
    }

    /// What's already being cast at by another.
    fn claimed(&self, id: u32) -> bool {
        self.underway.iter().any(|u| u.caster != self.m.id && u.round.is_none() && u.target == CastTarget::Unit(id))
    }

    /// The best place to cast a spell from here, and what it comes to there less the blows
    /// its caster misses meanwhile.
    fn aim(&self, ai: usize, rules: &AbilityRules, windup: i64) -> Option<Aim> {
        let (m, g) = (self.m, self.g);
        let info = self.info(m.kind);
        let range = rules.range().unwrap_or(0);
        // Only so far out of its way, further with nothing to hit where it stands, and not a
        // step with the army leaving. (For one with something to hit, a tile lost to two in
        // even fights and three were no better; for one with nothing, eight tiles were no
        // better than five. 2026-12-22.)
        let walk = match () {
            _ if self.retreating => 0,
            _ if info.support => 4 * T,
            _ if !self.busy => 5 * T,
            _ => 2 * T,
        };
        let speed = (g.world.kinds[m.kind].speed as i64).max(1);
        // (One with nothing to hit would be walking anyway.)
        let misses = |gap: i64| {
            let ticks = if self.busy { windup + (gap - range).max(0) / speed } else { windup / 2 };
            of_time(info.dps, ticks, self.theirs)
        };
        let at_foe = |i: usize, v: i64| Aim { value: v - misses(self.to_foe(i)), gap: self.to_foe(i), at: self.foe(i).pos, target: CastTarget::Unit(self.foe(i).id) };
        let at_friend = |o: &Me, v: i64| Aim { value: v - misses(self.to_friend(o)), gap: self.to_friend(o), at: o.pos, target: CastTarget::Unit(o.id) };
        let on_self = |v: i64| Aim { value: v - misses(0), gap: 0, at: m.pos, target: CastTarget::Myself };
        // (Nothing's cast at a worker but on a raid. One caught in a cloud counts.)
        let raids = self.t.raiding(m.id);
        let fits = |i: usize| self.left[i] > 0 && self.to_foe(i) <= range + walk && (raids || !self.info(self.foe(i).kind).worker);
        let in_walk: Vec<usize> = self.near.within(m.pos, range + m.radius + walk + 2 * T).into_iter().filter(|&i| fits(i)).collect();
        // The best one enemy to cast at, that no other caster has claimed.
        let one = |value: &dyn Fn(usize, &Seen) -> Option<i64>| -> Option<Aim> {
            let open = in_walk.iter().filter(|&&i| !self.claimed(self.foe(i).id));
            open.filter_map(|&i| value(i, self.foe(i)).map(|v| at_foe(i, v))).max_by(|a, b| self.better(a, b))
        };
        // The best enemy to cast round, where no other cloud's on its way. (It lands on that
        // enemy wherever it's got to by then. A place between several, and allowing for how
        // each of the others was moving, caught no more worth having: 2026-12-22.)
        let round = |r: i64, value: &dyn Fn(usize, &Seen) -> i64| -> Option<Aim> {
            let clear = |p: Pos| !self.underway.iter().any(|u| u.caster != m.id && u.round.is_some_and(|(at, of)| at.dist(p) < (r + of) * 2 / 3));
            // (What each is worth catching is worked out once, not again for every place it
            // could be caught from: with ninety in a fight and a caster of slow clouds in it,
            // that was three quarters of the half second the fight took to try. 2026-12-22.)
            let mut worths: Vec<Option<i64>> = vec![None; self.left.len()];
            let mut sum = |c: Pos| -> i64 {
                let caught = self.near.within(c, r + 3 * T).into_iter().filter(|&j| self.left[j] > 0 && self.foe(j).pos.within(c, r + self.radius(self.foe(j).kind)));
                caught.map(|j| *worths[j].get_or_insert_with(|| value(j, self.foe(j)))).sum()
            };
            in_walk.iter().filter(|&&i| clear(self.foe(i).pos)).map(|&i| at_foe(i, sum(self.foe(i).pos))).max_by(|a, b| self.better(a, b))
        };
        match rules {
            AbilityRules::SpellAttack { damage, kind, .. } => one(&|i, s| Some(self.taken(i, damage * (1000 - g.unit_defenses(s.id, self.intel.enemy, s.kind)[type_index(*kind)]) / 1000))),
            AbilityRules::Deathtouch { permille, targets, .. } => one(&|i, s| {
                let fits = match targets {
                    Targets::Ground => !s.flies,
                    Targets::Air => s.flies,
                    Targets::Both => true,
                };
                fits.then(|| self.taken(i, g.max_hp(s.kind) * permille / 1000 * (1000 - g.unit_defenses(s.id, self.intel.enemy, s.kind)[2]) / 1000))
            }),
            // (Its whole time out of the fight, whether it's hurt or not and in the fight yet
            // or not: counting either against it was worse, 2026-12-22.)
            AbilityRules::Lockdown { ticks, condition, .. } => one(&|_, s| {
                let free = g.lockdown_fits(s.id, *condition) && g.fighter(s.id).is_some_and(|f| f.locked == 0);
                free.then(|| self.stops(s, *ticks as i64))
            }),
            AbilityRules::ManaBurn { amount, per_mana, .. } => one(&|i, s| {
                let burnt = g.fighter(s.id).map_or(0, |f| f.mana).min(*amount);
                Some(burnt / 1000 * MANA + self.taken(i, burnt * per_mana / 1000))
            }),
            AbilityRules::Emp { radius, .. } => round(*radius, &|_, s| g.fighter(s.id).map_or(0, |f| f.mana) / 1000 * MANA),
            AbilityRules::PoisonCloud { radius, per_tick, ticks, .. } => round(*radius, &|i, s| {
                // (What it's dying of already isn't there to take. The next two seconds of a
                // poison that can kill are off what it has `left` as it is.)
                let dying: i64 = g.fighter(s.id).map_or(0, |f| f.poisons.iter().map(|p| p.0 * (p.1 as i64 - if p.2 { 48 } else { 0 }).max(0)).sum());
                self.taken(i, (per_tick * *ticks as i64).min(self.left[i] - dying)) * 8 / 10
            }),
            AbilityRules::SlowCloud { radius, move_percent, attack_percent, ticks, .. } => round(*radius, &|_, s| {
                if !self.engaged(s) || g.fighter(s.id).is_some_and(|f| f.slow.is_some_and(|x| x.2 > 12)) {
                    return 0;
                }
                let melee = self.info(s.kind).range < 2 * T;
                self.stops(s, *ticks as i64) * self.life(s.hp, s.kind) / 1000 * (attack_percent + if melee { move_percent / 3 } else { 0 }) / 100
            }),
            // On one that's being hit: losing a fiftieth of its health a second or more. (At
            // anything over nothing, one shield in 24 went on a unit that hadn't been hit for
            // three seconds, since what it lost is let go of slowly. 2026-12-22.)
            AbilityRules::Matrix { absorbs, .. } => {
                let losing = |o: &Me| self.t.hurt.get(&o.id).is_some_and(|h| h.rate > g.max_hp(o.kind) / 50);
                self.friends
                    .iter()
                    .filter(|o| !self.claimed(o.id) && self.to_friend(o) <= range + walk)
                    .filter(|o| losing(o) && g.fighter(o.id).is_some_and(|f| f.matrix.is_none()))
                    .map(|o| at_friend(o, of_health(*absorbs, self.info(o.kind).dense).min(worth(g, o.kind) as i64 * 1000) * self.doubt() / 1000))
                    .max_by(|a, b| self.better(a, b))
            }
            AbilityRules::Stim { health, attack_percent, ticks, .. } => {
                let f = g.fighter(m.id)?;
                let nearest = self.near.within(m.pos, ABOUT).into_iter().filter(|&i| self.left[i] > 0).map(|i| self.to_foe(i)).min()?;
                let v = self.gives(m, *ticks as i64) * attack_percent / 100 - of_health(*health, info.dense);
                (f.stim.is_none() && f.hp > health * 2 && nearest <= info.range + 2 * T).then(|| Aim { value: v, gap: 0, at: m.pos, target: CastTarget::Myself })
            }
            AbilityRules::Buff { on, radius, raises, ticks, .. } => {
                let ticks = *ticks as i64;
                let value = |o: &Me| -> i64 {
                    let has = g.fighter(o.id).is_some_and(|f| f.buffs.iter().any(|b| (b.kind, b.ability) == (m.kind, ai)));
                    if has || !g.world.unit(o.id).is_some_and(|u| self.t.helps(g, self.near, self.intel, u, raises)) {
                        return 0;
                    }
                    let k = self.info(o.kind);
                    let hits = self.gives(o, ticks) * (raises.damage_percent + raises.attack_percent + raises.range * 5 / T + raises.move_percent / 4) / 100;
                    // (It's hit about as hard as it hits, say.)
                    let saves = of_time(k.dps, ticks.min(self.lasts), k.dense) * raises.defenses.iter().sum::<i64>() / 6000 + of_health(raises.regen * ticks, k.dense) / 2;
                    hits + saves
                };
                // (What each is worth raising is worked out once, as for the clouds above: a
                // hundred in a fight with twenty that cast took a fifth of a second.)
                let mut worths: Vec<Option<i64>> = vec![None; self.friends.len()];
                let mut all = |c: Pos| -> i64 {
                    let near = self.friends.iter().enumerate().filter(|(_, o)| o.pos.dist(c) - o.radius <= *radius);
                    near.map(|(i, o)| *worths[i].get_or_insert_with(|| value(o))).sum()
                };
                let reach = || self.friends.iter().filter(|o| self.to_friend(o) <= range + walk);
                match on {
                    BuffOn::Myself => Some(on_self(value(m))),
                    BuffOn::Ally => reach().filter(|o| !self.claimed(o.id)).map(|o| at_friend(o, value(o))).max_by(|a, b| self.better(a, b)),
                    BuffOn::Area if range == 0 => Some(on_self(all(m.pos))),
                    BuffOn::Area => reach().map(|o| at_friend(o, all(o.pos))).max_by(|a, b| self.better(a, b)),
                    BuffOn::Aura => None,
                }
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{begun, lab_game};
    use autorts_sim::data::{Ability, LockdownCondition, Mana, Unit};
    use autorts_sim::fights::{FieldLike, place};

    /// Player 1's tactical layer on a flat field: a unit that casts these, plain ones to
    /// fight beside it and against it and strong ones.
    struct Field {
        g: Game,
        intel: Intel,
        t: Tactics,
    }

    impl Field {
        /// The two factions alike: the minimal kit, and these three units.
        fn units(spells: &[Ability]) -> Game {
            let caster = |u: &mut Unit| {
                u.mana = Some(Mana { start: 100.0, max: 100.0, regen: 1.0 });
                u.abilities.extend(spells.iter().cloned());
            };
            let strong = |u: &mut Unit| {
                u.attacks[0].damage = 24.0;
                u.health = 100.0;
                u.cost.matter = 150;
            };
            lab_game(&[("caster", &caster), ("plain", &|_: &mut Unit| ()), ("strong", &strong)])
        }

        fn new(spells: &[Ability]) -> Field {
            let g = FieldLike::of(&Field::units(spells)).make(48, 24);
            let mut intel = Intel::new(&g, 1);
            intel.alike = true;
            let mut t = Tactics::new(&g, &intel, 1);
            t.set_level(5);
            t.sim = false;
            t.skirmish_phase = Some(0);
            Field { g, intel, t }
        }

        fn put(&mut self, owner: u8, kind: &str, n: u32, at: (i32, i32)) -> Vec<u32> {
            let ids = place(&mut self.g, owner, kind, n, at);
            for id in &ids {
                let kind = self.g.world.unit(*id).unwrap().kind;
                let most = self.g.max_mana(owner, kind);
                self.g.fighters.get_mut(id).unwrap().mana = most;
            }
            self.g.see_now();
            ids
        }

        /// What a unit's casting, or on its way to cast, once its side has looked: which of
        /// its abilities, and at what.
        fn casts(&mut self, id: u32) -> Option<(usize, CastTarget)> {
            self.t.skirmish(&mut self.g, &mut self.intel, Pos::tile_center(40, 12));
            let f = self.g.fighter(id).unwrap();
            match (&f.casting, &f.order) {
                (Some(c), _) => Some((c.ability, c.target)),
                (None, Order::Cast { ability, target }) => Some((*ability, *target)),
                _ => None,
            }
        }
    }

    fn shield() -> Ability {
        Ability::DefensiveMatrix { name: "Shield".into(), mana_cost: 50.0, range: 5.0, absorbs: 60.0, duration: 15.0, cooldown: 5.0, research: None }
    }

    fn stun(range: f64) -> Ability {
        Ability::Lockdown { name: "Stun".into(), mana_cost: 50.0, range, duration: 5.0, condition: LockdownCondition::Ground, cooldown: 10.0, research: None }
    }

    fn cloud() -> Ability {
        Ability::PoisonCloud { name: "Cloud".into(), mana_cost: 75.0, range: 5.0, radius: 1.5, damage: 40.0, duration: 5.0, can_kill: true, cooldown: 10.0, research: None }
    }

    fn bolt() -> Ability {
        Ability::SpellAttack { name: "Bolt".into(), mana_cost: 50.0, range: 6.0, damage: 45.0, attack_type: AttackType::Special, cooldown: 5.0, research: None }
    }

    #[test]
    fn a_shield_goes_on_the_one_being_hurt() {
        let mut f = Field::new(&[shield()]);
        let caster = f.put(1, "caster", 1, (10, 12))[0];
        let friends = [(13, 10), (13, 12), (13, 14)].map(|at| f.put(1, "strong", 1, at)[0]);
        f.put(2, "strong", 4, (17, 12));
        assert_eq!(f.casts(caster), None, "nobody's hurt yet");
        // (One that was hurt before the fight isn't being hurt.)
        f.g.fighters.get_mut(&friends[0]).unwrap().hp /= 2;
        f.t.hurt.clear();
        assert_eq!(f.casts(caster), None, "nobody's being hurt");
        f.g.fighters.get_mut(&friends[2]).unwrap().hp -= 20_000;
        assert_eq!(f.casts(caster), Some((0, CastTarget::Unit(friends[2]))));
    }

    #[test]
    fn a_stun_goes_on_the_one_worth_most_and_no_two_on_one() {
        let mut f = Field::new(&[stun(5.0)]);
        let casters = [(10, 11), (10, 13)].map(|at| f.put(1, "caster", 1, at)[0]);
        f.put(1, "plain", 3, (11, 12));
        f.put(2, "plain", 4, (14, 12));
        let strong = [(16, 11), (16, 13)].map(|at| f.put(2, "strong", 1, at)[0]);
        let mut at = casters.map(|c| f.casts(c).expect("a stun").1);
        at.sort_by_key(|t| format!("{t:?}"));
        assert_eq!(at, strong.map(CastTarget::Unit), "behind four of the plain ones, one each");
    }

    /// A stun that has to be cast from beside its target is worth a walk to a unit with
    /// nothing to hit where it stands, and not with the army falling back. On its way it
    /// looks again: a target that's been stunned by another isn't worth it any more.
    #[test]
    fn a_caster_walks_up_to_its_target_and_thinks_again_on_the_way() {
        let mut f = Field::new(&[stun(1.5)]);
        let caster = f.put(1, "caster", 1, (10, 12))[0];
        f.put(1, "plain", 3, (9, 12));
        let strong = f.put(2, "strong", 2, (16, 12));
        let first = f.casts(caster).expect("on its way").1;
        assert!(matches!(f.g.fighter(caster).unwrap().order, Order::Cast { .. }));
        assert_eq!(f.casts(caster).unwrap().1, first, "it doesn't change its mind for nothing");
        let CastTarget::Unit(id) = first else { panic!("{first:?}") };
        f.g.fighters.get_mut(&id).unwrap().locked = 100;
        let other = strong.into_iter().find(|&s| s != id).unwrap();
        assert_eq!(f.casts(caster).unwrap().1, CastTarget::Unit(other));
    }

    /// What the player whose units these are has told one to cast is theirs to say, even
    /// where it wouldn't be worth it.
    #[test]
    fn a_caster_the_player_sent_is_left_to_it() {
        let mut f = Field::new(&[stun(1.5)]);
        let caster = f.put(1, "caster", 1, (10, 12))[0];
        f.put(1, "plain", 3, (9, 12));
        let plain = f.put(2, "plain", 1, (15, 9))[0];
        f.put(2, "strong", 2, (16, 12));
        f.g.cast(caster, "Stun", CastTarget::Unit(plain)).unwrap();
        for _ in 0..3 {
            assert_eq!(f.casts(caster), Some((0, CastTarget::Unit(plain))));
        }
    }

    #[test]
    fn a_cloud_goes_on_a_group() {
        let mut f = Field::new(&[cloud()]);
        let caster = f.put(1, "caster", 1, (10, 12))[0];
        f.put(1, "plain", 4, (9, 12));
        f.put(2, "plain", 1, (13, 9));
        let group = f.put(2, "plain", 5, (14, 14));
        let Some((_, CastTarget::Unit(id))) = f.casts(caster) else { panic!("no cloud") };
        assert!(group.contains(&id), "not on the nearer one by itself");
    }

    #[test]
    fn nothing_is_cast_at_a_lone_worker() {
        for spell in [bolt(), cloud(), stun(5.0)] {
            for (kind, cast) in [("worker", false), ("strong", true)] {
                let mut f = Field::new(std::slice::from_ref(&spell));
                let caster = f.put(1, "caster", 1, (10, 12))[0];
                f.put(1, "plain", 2, (9, 12));
                f.put(2, kind, if cast { 3 } else { 1 }, (14, 12));
                assert_eq!(f.casts(caster).is_some(), cast, "{} at {kind}", spell.name());
            }
        }
    }

    /// Of enemies worth the same and as far off, each side's caster picks the twin of the
    /// one the other's does (design/even-sides.md).
    #[test]
    fn both_sides_casters_pick_each_others_twins() {
        for spell in [bolt(), stun(5.0), cloud()] {
            let team = ("cast".to_string(), 0, Some(Field::units(std::slice::from_ref(&spell)).factions[0].to_toml()));
            for map in ["two-fronts", "causeways"] {
                let (mut g, mut bots, twin_of) = begun(map, Some(&team));
                let home = g.building_center(g.buildings.iter().find(|b| b.owner == 1).unwrap());
                let at = Pos::new(home.x + 37, home.y + 9 * TILE + 11);
                let round = [(0, 0), (3, 0), (-3, 0), (0, 3), (0, -3)].map(|(x, y)| Pos::new(at.x + x * TILE, at.y + y * TILE));
                let mut picks = Vec::new();
                let ids = [0u8, 1].map(|i| {
                    round.map(|p| {
                        let (owner, kind) = if p == at { (1 + i, "caster") } else { (2 - i, "strong") };
                        let kind = g.unit_kind_index(g.player(owner).faction, kind).unwrap();
                        let p = if i == 0 { p } else { twin_of(p) };
                        let id = g.spawn_unit(owner, kind, p);
                        assert_eq!(g.world.unit(id).unwrap().pos, p, "{map}: open ground");
                        id
                    })
                });
                g.see_now();
                for (bot, ids) in bots.iter_mut().zip(&ids) {
                    let t = bot.tactics.as_mut().unwrap();
                    t.set_level(5);
                    t.skirmish_phase = Some(0);
                    g.fighters.get_mut(&ids[0]).unwrap().mana = 100_000;
                    t.skirmish(&mut g, &mut bot.intel, home);
                    let Some(CastTarget::Unit(id)) = g.fighter(ids[0]).unwrap().casting.as_ref().map(|c| c.target) else { panic!("{map}: nothing cast") };
                    picks.push(ids.iter().position(|i| *i == id));
                }
                assert_eq!(picks[0], picks[1], "{map}, {}", spell.name());
            }
        }
    }

    #[test]
    fn the_better_spell_has_the_mana() {
        // Five together: the cloud, though the bolt's first on the card, and with no mana
        // for the cloud yet the bolt doesn't take what there is.
        for (mana, which) in [(100, Some(1)), (60, None)] {
            let mut f = Field::new(&[bolt(), cloud()]);
            let caster = f.put(1, "caster", 1, (10, 12))[0];
            f.put(1, "plain", 2, (9, 12));
            f.put(2, "strong", 5, (14, 12));
            f.g.fighters.get_mut(&caster).unwrap().mana = mana * 1000;
            assert_eq!(f.casts(caster).map(|c| c.0), which, "with {mana} mana");
        }
    }

    /// The same bolt and cloud, with the cloud still to be researched: the bolt has the
    /// mana, with nothing to wait for.
    #[test]
    fn nothing_waits_for_a_spell_still_to_be_researched() {
        let mut later = cloud();
        if let Ability::PoisonCloud { research, .. } = &mut later {
            *research = Some("clouds".into());
        }
        let mut f = Field::new(&[bolt(), later]);
        let caster = f.put(1, "caster", 1, (10, 12))[0];
        f.put(1, "plain", 2, (9, 12));
        f.put(2, "strong", 5, (14, 12));
        f.g.fighters.get_mut(&caster).unwrap().mana = 60_000;
        assert_eq!(f.casts(caster).map(|c| c.0), Some(0));
    }
}
