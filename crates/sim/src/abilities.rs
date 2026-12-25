//! Using abilities: invisibility, boosts (Stim), spells aimed at a unit or a point,
//! and turning into another form.
//!
//! Each is cast (2026-12-20): the unit stands still and plays an animation of its
//! sprite's, and the ability takes effect at its strike or launch frame, or halfway
//! through a special (`combat::cast_anim`, `combat::Casting`). Its mana and cooldown are
//! spent then, and a cast that can't be paid for or has lost its target by then does
//! nothing. One cast at a hit's reach misses if its target has stepped away, as a
//! melee hit does; the rest go off wherever the target is, as a shot leaves.

use crate::combat::{AbilityRules, CastTarget, Casting, MILLI, Order, Target, UNTIL_ATTACK};
use crate::data::{AttackType, BuffOn, LockdownCondition, Targets};
use crate::game::{Game, Refusal};
use crate::combat_events::CombatEvent;
use crate::map::Tile;
use crate::terrain::{Pos, SUB};

/// How often a unit walking into range of a spell re-aims at a moving target, in ticks.
const CHASE_EVERY: u64 = 12;

impl Game {
    fn ability_index(&self, unit: u32, name: &str) -> Result<usize, Refusal> {
        let u = self.world.unit(unit).ok_or(Refusal::NotYours)?;
        self.combat_kinds[u.kind].abilities.iter().position(|a| a.name == name).ok_or(Refusal::NoSuchAbility)
    }

    /// Whether a unit can use one of its abilities now, apart from its target.
    pub fn check_ability(&self, unit: u32, ai: usize) -> Result<(), Refusal> {
        let u = self.world.unit(unit).ok_or(Refusal::NotYours)?;
        let f = self.fighters.get(&unit).ok_or(Refusal::NotYours)?;
        let a = &self.combat_kinds[u.kind].abilities[ai];
        if f.locked > 0 || f.morph.is_some() || u.hidden || f.casting.is_some() || u.jump.is_some() {
            return Err(Refusal::Busy);
        }
        if let Some(r) = &a.research
            && self.player(u.owner).research.get(r).copied().unwrap_or(0) == 0
        {
            return Err(Refusal::NeedsResearch(r.clone()));
        }
        // Turning invisibility off is free and always allowed.
        let turning_off = matches!(a.rules, AbilityRules::Invisibility { .. }) && f.invisible.is_some();
        // So is switching an attack that costs something on or off.
        if turning_off || a.rules.switches() {
            return Ok(());
        }
        if f.ability_cooldowns[ai] > 0 {
            return Err(Refusal::CoolingDown);
        }
        if f.mana < a.rules.mana() {
            return Err(Refusal::NotEnoughMana);
        }
        Ok(())
    }

    /// Whether a unit could use its ability number `ai` now, apart from its target.
    pub fn can_use(&self, unit: u32, ai: usize) -> bool {
        self.check_ability(unit, ai).is_ok()
    }

    /// Whether a spell can be aimed at this.
    fn valid_cast_target(&self, caster: u32, rules: &AbilityRules, target: CastTarget) -> bool {
        let Some(u) = self.world.unit(caster) else { return false };
        let owner = u.owner;
        let enemy_unit = |id: u32| self.world.unit(id).is_some_and(|t| t.owner != owner) && self.can_see(owner, Target::Unit(id));
        match (rules, target) {
            (AbilityRules::Lockdown { condition, .. }, CastTarget::Unit(id)) => enemy_unit(id) && self.lockdown_fits(id, *condition),
            (AbilityRules::Matrix { .. }, CastTarget::Unit(id)) => self.world.unit(id).is_some_and(|t| t.owner == owner && !t.hidden),
            (AbilityRules::Emp { .. } | AbilityRules::PoisonCloud { .. } | AbilityRules::SlowCloud { .. }, CastTarget::Point(_)) => true,
            (AbilityRules::Emp { .. } | AbilityRules::PoisonCloud { .. } | AbilityRules::SlowCloud { .. }, CastTarget::Unit(id)) => enemy_unit(id),
            (AbilityRules::SpellAttack { .. }, CastTarget::Unit(id)) => enemy_unit(id),
            // One with mana to burn.
            (AbilityRules::ManaBurn { .. }, CastTarget::Unit(id)) => enemy_unit(id) && self.fighters.get(&id).is_some_and(|f| f.mana > 0),
            (AbilityRules::Blink { range, .. }, CastTarget::Point(p)) => self.world.landing(caster, p, *range).is_some(),
            (AbilityRules::Buff { .. }, CastTarget::Myself) => rules.on_its_caster(),
            (AbilityRules::Buff { on: BuffOn::Ally | BuffOn::Area, .. }, CastTarget::Unit(id)) => self.world.unit(id).is_some_and(|t| t.owner == owner && !t.hidden),
            (AbilityRules::Buff { on: BuffOn::Area, .. }, CastTarget::Point(_)) => true,
            (AbilityRules::SpellAttack { .. }, CastTarget::Building(id)) => {
                self.building(id).is_some_and(|b| b.owner != owner) && self.can_see(owner, Target::Building(id))
            }
            (AbilityRules::Deathtouch { targets, .. }, CastTarget::Unit(id)) => {
                enemy_unit(id) && {
                    let flies = self.world.kinds[self.world.unit(id).unwrap().kind].flies();
                    match targets {
                        Targets::Ground => !flies,
                        Targets::Air => flies,
                        Targets::Both => true,
                    }
                }
            }
            _ => false,
        }
    }

    /// Whether a unit meets a Lockdown's condition. "Low mana" is under 50, and a
    /// unit with no mana has none.
    pub fn lockdown_fits(&self, id: u32, condition: LockdownCondition) -> bool {
        let Some(u) = self.world.unit(id) else { return false };
        let ck = &self.combat_kinds[u.kind];
        match condition {
            LockdownCondition::Ground => !ck.flies,
            LockdownCondition::Air => ck.flies,
            LockdownCondition::Water => {
                let (tx, ty) = u.pos.tile();
                !ck.flies && self.world.map.tile(tx as usize, ty as usize) == Tile::Water
            }
            LockdownCondition::LowMana => self.fighters.get(&id).is_some_and(|f| f.mana < 50 * MILLI),
            LockdownCondition::Big => self.world.kinds[u.kind].radius >= crate::art::BIG_RADIUS * SUB,
        }
    }

    /// Where a spell's target is, and how far it is from the caster's edge.
    fn cast_gap(&self, caster: u32, target: CastTarget) -> Option<(Pos, i64)> {
        let u = self.world.unit(caster)?;
        let r = self.world.kinds[u.kind].radius as i64;
        match target {
            CastTarget::Myself => Some((u.pos, 0)),
            CastTarget::Point(p) => Some((p, (u.pos.dist(p) - r).max(0))),
            CastTarget::Unit(id) => {
                let t = self.world.unit(id)?;
                Some((t.pos, (u.pos.dist(t.pos) - r - self.world.kinds[t.kind].radius as i64).max(0)))
            }
            CastTarget::Building(id) => {
                let b = self.building(id)?;
                let k = &self.building_kinds[b.kind];
                let rect = (b.x * crate::terrain::TILE, b.y * crate::terrain::TILE, k.w * crate::terrain::TILE, k.h * crate::terrain::TILE);
                Some((self.building_center(b), (crate::game::dist_to_rect(u.pos, rect) - r).max(0)))
            }
        }
    }

    /// Uses an ability by its name. Toggles and boosts are cast at once, and turning
    /// invisibility off happens at once. A spell whose target is out of range sends the
    /// unit into range first.
    pub fn cast(&mut self, unit: u32, ability: &str, target: CastTarget) -> Result<(), Refusal> {
        let ai = self.ability_index(unit, ability)?;
        self.check_ability(unit, ai)?;
        let u = self.world.unit(unit).unwrap();
        let (owner, kind) = (u.owner, u.kind);
        let rules = self.combat_kinds[kind].abilities[ai].rules.clone();
        match rules {
            AbilityRules::Invisibility { .. } => {
                // Using it again turns it off. Its cooldown starts when it ends.
                if self.fighters[&unit].invisible.is_some() {
                    self.end_invisibility(unit);
                } else {
                    self.begin_cast(unit, ai, CastTarget::Myself);
                }
                Ok(())
            }
            AbilityRules::Stim { health, .. } => {
                if self.fighters[&unit].hp <= health {
                    return Err(Refusal::NotEnoughHealth);
                }
                self.begin_cast(unit, ai, CastTarget::Myself);
                Ok(())
            }
            AbilityRules::Transform { into } => {
                let first = *into.first().ok_or(Refusal::NoSuchAbility)?;
                self.start_morph(unit, ai, first)?;
                let c = self.combat_kinds[kind].abilities[ai].cooldown;
                self.fighters.get_mut(&unit).unwrap().ability_cooldowns[ai] = c;
                Ok(())
            }
            AbilityRules::Detection | AbilityRules::Heal { .. } | AbilityRules::Worker => Err(Refusal::Passive),
            AbilityRules::Buff { on: BuffOn::Aura, .. } => Err(Refusal::Passive),
            AbilityRules::EnhancedAttack { .. } => {
                if !rules.switches() {
                    return Err(Refusal::Passive);
                }
                let on = self.fighters[&unit].switched_off & (1 << ai) != 0;
                self.switch(unit, ai, on);
                Ok(())
            }
            // On itself, or on everyone round it: no aim.
            AbilityRules::Buff { .. } if rules.on_its_caster() => {
                self.begin_cast(unit, ai, CastTarget::Myself);
                Ok(())
            }
            // As far as it goes toward where it's aimed, so never out of range.
            AbilityRules::Blink { range, .. } => {
                let CastTarget::Point(p) = target else { return Err(Refusal::BadTarget) };
                let spot = self.world.landing(unit, p, range).ok_or(Refusal::BadTarget)?;
                self.begin_cast(unit, ai, CastTarget::Point(spot));
                Ok(())
            }
            _ => {
                if !self.valid_cast_target(unit, &rules, target) {
                    return Err(Refusal::BadTarget);
                }
                let _ = owner;
                let (_, gap) = self.cast_gap(unit, target).ok_or(Refusal::BadTarget)?;
                if gap <= rules.range().unwrap_or(0) {
                    self.begin_cast(unit, ai, target);
                } else {
                    let f = self.fighters.get_mut(&unit).unwrap();
                    f.order = Order::Cast { ability: ai, target };
                    f.target = None;
                    f.chased_at = 0;
                }
                Ok(())
            }
        }
    }

    /// Switches an attack of a unit's that costs something on or off.
    pub fn switch(&mut self, unit: u32, ai: usize, on: bool) {
        if let Some(f) = self.fighters.get_mut(&unit) {
            f.switched_off = if on { f.switched_off & !(1 << ai) } else { f.switched_off | 1 << ai };
        }
    }

    /// Turns a unit into another of its forms, by the form's id: the form of
    /// that id among the unit's own. (Two players can each have a copy of the
    /// same team, and the id alone finds the first copy's form, which no unit of
    /// the second copy turns into. So when a team with such a unit met itself,
    /// player 2's never switched: of the siege team's matches against itself
    /// that had a winner, player 1 won 47 and player 2 six.)
    pub fn transform(&mut self, unit: u32, into: &str) -> Result<(), Refusal> {
        let u = self.world.unit(unit).ok_or(Refusal::NotYours)?;
        let (ai, into_kind) = self.combat_kinds[u.kind]
            .abilities
            .iter()
            .enumerate()
            .find_map(|(ai, a)| match &a.rules {
                AbilityRules::Transform { into: forms } => forms.iter().copied().find(|&k| self.world.kinds[k].id == into).map(|k| (ai, k)),
                _ => None,
            })
            .ok_or(Refusal::NoSuchAbility)?;
        self.check_ability(unit, ai)?;
        self.start_morph(unit, ai, into_kind)?;
        let c = self.combat_kinds[self.world.unit(unit).unwrap().kind].abilities[ai].cooldown;
        self.fighters.get_mut(&unit).unwrap().ability_cooldowns[ai] = c;
        Ok(())
    }

    /// Whether two forms switch back and forth (like a Siege Tank and its sieged
    /// form).
    fn two_way(&self, a: usize, b: usize) -> bool {
        let turns = |from: usize, to: usize| {
            self.combat_kinds[from].abilities.iter().any(|ab| matches!(&ab.rules, AbilityRules::Transform { into } if into.contains(&to)))
        };
        turns(a, b) && turns(b, a)
    }

    /// How many ticks turning one kind into another takes: between two forms that turn
    /// back and forth, the quicker form's build time; otherwise the new form's. (The
    /// client draws a transformation by how far through it a unit is.)
    pub fn morph_ticks(&self, kind: usize, into: usize) -> u32 {
        if self.two_way(kind, into) { self.units[into].build_ticks.min(self.units[kind].build_ticks) } else { self.units[into].build_ticks }
    }

    /// What a unit of a kind can turn into for a price (as a Hydralisk into a Lurker), not
    /// counting the forms it switches to and back from.
    pub fn paid_forms(&self, kind: usize) -> Vec<usize> {
        let forms = self.combat_kinds[kind].abilities.iter().flat_map(|a| if let AbilityRules::Transform { into } = &a.rules { into.clone() } else { Vec::new() });
        forms.filter(|&k| !self.two_way(kind, k)).collect()
    }

    /// Whether a unit could turn into another kind now, and if not, why.
    pub fn check_transform(&self, unit: u32, into: usize) -> Result<(), Refusal> {
        let kind = self.world.unit(unit).ok_or(Refusal::NotYours)?.kind;
        let turns = |a: &crate::combat::AbilityInfo| matches!(&a.rules, AbilityRules::Transform { into: forms } if forms.contains(&into));
        let ai = self.combat_kinds[kind].abilities.iter().position(turns).ok_or(Refusal::NoSuchAbility)?;
        self.check_ability(unit, ai)?;
        self.check_morph(unit, into).map(|_| ())
    }

    /// What a transformation costs and the supply it takes besides what the unit takes
    /// already, or why it can't be started.
    fn check_morph(&self, unit: u32, into: usize) -> Result<(crate::data::Cost, i64), Refusal> {
        let u = self.world.unit(unit).ok_or(Refusal::NotYours)?;
        let (owner, kind) = (u.owner, u.kind);
        let cost = if self.two_way(kind, into) {
            crate::data::Cost::default()
        } else {
            self.has_buildings(owner, &self.units[into].requires.clone())?;
            self.units[into].cost
        };
        if !self.can_spend(owner, cost) {
            return Err(Refusal::CantAfford);
        }
        let extra = self.units[into].supply2 as i64 - self.units[kind].supply2 as i64;
        let p = self.player(owner);
        if extra > 0 && p.supply_used2 as i64 + extra > p.supply_cap2 as i64 {
            return Err(Refusal::NoSupply);
        }
        Ok((cost, extra))
    }

    /// Starts a transformation. Switching between two forms that turn back and forth
    /// is free and takes the quicker form's time.
    /// Otherwise it costs the new form's cost, takes its build time, and needs its
    /// prerequisites and any extra supply. The unit keeps still meanwhile.
    fn start_morph(&mut self, unit: u32, _ai: usize, into: usize) -> Result<(), Refusal> {
        let u = self.world.unit(unit).unwrap();
        let (owner, kind) = (u.owner, u.kind);
        let ticks = self.morph_ticks(kind, into);
        let (cost, extra) = self.check_morph(unit, into)?;
        let p = self.player_mut(owner);
        p.matter_milli -= cost.matter as u64 * MILLI as u64;
        p.energy_milli -= cost.energy as u64 * MILLI as u64;
        p.supply_used2 = (p.supply_used2 as i64 + extra).max(0) as u32;
        let f = self.fighters.get_mut(&unit).unwrap();
        f.morph = Some((into, ticks));
        f.order = Order::Idle;
        f.target = None;
        self.world.order_stop(&[unit]);
        self.end_invisibility(unit);
        if self.tasks.contains_key(&unit) {
            self.leave_gathering(unit);
            self.tasks.remove(&unit);
        }
        Ok(())
    }

    /// Ends a transformation: the unit becomes the new kind, keeping its share of
    /// health.
    pub(crate) fn finish_morph(&mut self, unit: u32, into: usize) {
        let Some(u) = self.world.unit(unit) else { return };
        let (owner, old) = (u.owner, u.kind);
        let (old_max, new_max) = (self.combat_kinds[old].health, self.combat_kinds[into].health);
        let max_mana = self.max_mana(owner, into);
        let attacks = self.combat_kinds[into].attacks.len();
        // The new form's transformations start on their cooldowns, since it has just
        // transformed; its other abilities start ready.
        let ability_cooldowns: Vec<u32> = self.combat_kinds[into]
            .abilities
            .iter()
            .map(|a| if matches!(a.rules, AbilityRules::Transform { .. }) { a.cooldown } else { 0 })
            .collect();
        self.world.set_kind(unit, into);
        let f = self.fighters.get_mut(&unit).unwrap();
        f.hp = (f.hp * new_max / old_max.max(1)).max(1);
        f.mana = f.mana.min(max_mana);
        f.cooldowns = vec![0; attacks];
        f.ability_cooldowns = ability_cooldowns;
        f.switched_off = 0;
        f.morph = None;
        f.target = None;
        f.order = Order::Idle;
    }

    /// A unit walking into range of its spell's target.
    pub(crate) fn step_cast(&mut self, unit: u32, ai: usize, target: CastTarget) {
        let Some(u) = self.world.unit(unit) else { return };
        let kind = u.kind;
        let rules = self.combat_kinds[kind].abilities[ai].rules.clone();
        let give_up = self.check_ability(unit, ai).is_err() || !self.valid_cast_target(unit, &rules, target);
        let Some((pos, gap)) = self.cast_gap(unit, target).filter(|_| !give_up) else {
            self.fighters.get_mut(&unit).unwrap().order = Order::Idle;
            return;
        };
        if gap <= rules.range().unwrap_or(0) {
            self.world.order_stop(&[unit]);
            self.fighters.get_mut(&unit).unwrap().order = Order::Idle;
            self.begin_cast(unit, ai, target);
            return;
        }
        let moving = self.world.unit(unit).unwrap().is_moving();
        let f = self.fighters.get_mut(&unit).unwrap();
        if !moving || self.world.tick >= f.chased_at + CHASE_EVERY {
            f.chased_at = self.world.tick;
            self.world.order_chase(unit, pos);
        }
    }

    /// Starts casting: its animation starts once any attack under way has struck, and the
    /// ability takes effect at its frame. Without an animation it takes effect at once.
    fn begin_cast(&mut self, unit: u32, ai: usize, target: CastTarget) {
        let Some(u) = self.world.unit(unit) else { return };
        let now = self.world.tick;
        let (anim, windup) = match &self.combat_kinds[u.kind].abilities[ai].cast {
            Some((anim, sw)) => (*anim, sw.ticks_to(0) as u64),
            None => (AttackType::Special, 0),
        };
        let f = &self.fighters[&unit];
        let started = f.swings.iter().map(|s| s.at).max().unwrap_or(now).max(now);
        if started + windup <= now {
            self.release_cast(unit, ai, target, anim);
            return;
        }
        self.fighters.get_mut(&unit).unwrap().casting = Some(Casting { ability: ai, target, anim, started, at: started + windup });
    }

    /// Casts that reach the frame they take effect at.
    pub(crate) fn step_casts(&mut self) {
        let now = self.world.tick;
        let due: Vec<u32> = self.fighters.iter().filter(|(_, f)| f.casting.as_ref().is_some_and(|c| c.at <= now)).map(|(id, _)| *id).collect();
        for id in due {
            let c = self.fighters.get_mut(&id).unwrap().casting.take().unwrap();
            let alive = self.fighters[&id].hp > 0 && self.world.unit(id).is_some();
            if alive && self.check_ability(id, c.ability).is_ok() {
                self.release_cast(id, c.ability, c.target, c.anim);
            }
        }
    }

    /// A cast taking effect, paid for now.
    fn release_cast(&mut self, unit: u32, ai: usize, target: CastTarget, anim: AttackType) {
        let kind = self.world.unit(unit).unwrap().kind;
        match self.combat_kinds[kind].abilities[ai].rules.clone() {
            AbilityRules::Invisibility { mana, ticks } => {
                let at = self.world.unit(unit).unwrap().pos;
                let f = self.fighters.get_mut(&unit).unwrap();
                if f.invisible.is_none() {
                    f.mana -= mana;
                    f.invisible = Some(ticks.unwrap_or(UNTIL_ATTACK));
                    self.combat_events.push(self.world.tick, CombatEvent::Cast { caster: unit, kind, ability: ai, target: CastTarget::Myself, at });
                }
            }
            AbilityRules::Stim { health, mana, attack_percent, move_percent, ticks } => {
                let at = self.world.unit(unit).unwrap().pos;
                let f = self.fighters.get_mut(&unit).unwrap();
                if f.hp > health {
                    f.hp -= health;
                    f.mana -= mana;
                    // Its cooldown starts when it wears off.
                    f.stim = Some((attack_percent, move_percent, ticks));
                    self.combat_events.push(self.world.tick, CombatEvent::Cast { caster: unit, kind, ability: ai, target: CastTarget::Myself, at });
                }
            }
            rules => {
                if !self.valid_cast_target(unit, &rules, target) {
                    return;
                }
                let Some((_, gap)) = self.cast_gap(unit, target) else { return };
                if anim == AttackType::Melee && gap > rules.range().unwrap_or(0) + crate::terrain::TILE as i64 / 2 {
                    return;
                }
                self.cast_now(unit, ai, target);
            }
        }
    }

    /// Enemy units (not inside buildings) whose edge is within a radius of a point.
    fn enemies_near(&self, owner: u8, p: Pos, radius: i64) -> Vec<u32> {
        self.world
            .units
            .iter()
            .filter(|u| u.owner != owner && !u.hidden && p.dist(u.pos) - self.world.kinds[u.kind].radius as i64 <= radius)
            .map(|u| u.id)
            .collect()
    }

    /// Casts a spell that's in range.
    fn cast_now(&mut self, unit: u32, ai: usize, target: CastTarget) {
        let u = self.world.unit(unit).unwrap();
        let (owner, kind) = (u.owner, u.kind);
        let rules = self.combat_kinds[kind].abilities[ai].rules.clone();
        let Some((mut at, _)) = self.cast_gap(unit, target) else { return };
        let mut target = target;
        if let AbilityRules::Blink { range, .. } = rules {
            // From where it stands, to where it lands from there now.
            at = u.pos;
            let CastTarget::Point(p) = target else { return };
            let Some(spot) = self.world.landing(unit, p, range) else { return };
            target = CastTarget::Point(spot);
        }
        let cooldown = self.combat_kinds[kind].abilities[ai].cooldown;
        let f = self.fighters.get_mut(&unit).unwrap();
        f.mana -= rules.mana();
        f.ability_cooldowns[ai] = cooldown;
        self.combat_events.push(self.world.tick, CombatEvent::Cast { caster: unit, kind, ability: ai, target, at });
        match rules {
            AbilityRules::Lockdown { ticks, .. } => {
                if let CastTarget::Unit(id) = target {
                    self.fighters.get_mut(&id).unwrap().locked = ticks;
                    self.world.order_stop(&[id]);
                }
            }
            AbilityRules::Matrix { absorbs, ticks, .. } => {
                if let CastTarget::Unit(id) = target {
                    self.fighters.get_mut(&id).unwrap().matrix = Some((absorbs, ticks));
                }
            }
            AbilityRules::Emp { radius, .. } => {
                for id in self.enemies_near(owner, at, radius) {
                    self.fighters.get_mut(&id).unwrap().mana = 0;
                }
            }
            AbilityRules::PoisonCloud { radius, per_tick, ticks, can_kill, .. } => {
                for id in self.enemies_near(owner, at, radius) {
                    self.fighters.get_mut(&id).unwrap().poisons.push((per_tick, ticks, can_kill));
                }
            }
            AbilityRules::SlowCloud { radius, move_percent, attack_percent, ticks, .. } => {
                for id in self.enemies_near(owner, at, radius) {
                    let f = self.fighters.get_mut(&id).unwrap();
                    let s = f.slow.get_or_insert((move_percent, attack_percent, ticks));
                    *s = (s.0.max(move_percent), s.1.max(attack_percent), s.2.max(ticks));
                }
            }
            AbilityRules::SpellAttack { damage, kind: attack, .. } => {
                let t = match target {
                    CastTarget::Unit(id) => Target::Unit(id),
                    CastTarget::Building(id) => Target::Building(id),
                    _ => return,
                };
                self.deal(Some(Target::Unit(unit)), t, attack, damage, &[]);
            }
            AbilityRules::ManaBurn { amount, per_mana, .. } => {
                if let CastTarget::Unit(id) = target {
                    let f = self.fighters.get_mut(&id).unwrap();
                    let burnt = amount.min(f.mana);
                    f.mana -= burnt;
                    let now = f.mana;
                    self.combat_events.push(self.world.tick, CombatEvent::Drained { unit: id, was: now + burnt, now });
                    self.deal(Some(Target::Unit(unit)), Target::Unit(id), AttackType::Special, burnt * per_mana / MILLI, &[]);
                }
            }
            AbilityRules::Blink { .. } => {
                if let CastTarget::Point(p) = target {
                    self.world.place(unit, p);
                }
            }
            AbilityRules::Buff { on, radius, ticks, .. } => {
                let who = match (on, target) {
                    (BuffOn::Area, _) => self.friends_near(owner, at, radius),
                    (_, CastTarget::Unit(id)) => vec![id],
                    _ => vec![unit],
                };
                for id in who {
                    self.give_buff(id, kind, ai, ticks);
                }
            }
            AbilityRules::Deathtouch { permille, summons, .. } => {
                if let CastTarget::Unit(id) = target {
                    let max = self.combat_kinds[self.world.unit(id).unwrap().kind].health;
                    self.deal(Some(Target::Unit(unit)), Target::Unit(id), crate::data::AttackType::Special, max * permille / 1000, &[]);
                    if let Some((k, n)) = summons {
                        for _ in 0..n {
                            self.spawn_unit(owner, k, at);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}
