//! A situation set up to be tried: the two decks' game, with something in the chooser's deck
//! made too strong if that's what's asked, and the fights in it.

use std::collections::BTreeSet;

use autorts_bot::intel::Intel;
use autorts_bot::matches::Setup;
use autorts_bot::planner::{made_from, worth};
use autorts_bot::tactics::Tactics;
use autorts_sim::data::{Ability, AttackType, BuffOn, Cost, Faction, LockdownCondition, Mana, Raises, Unit};
use autorts_sim::fights::FieldLike;
use autorts_sim::game::Game;
use autorts_sim::rng::Rng;
use autorts_sim::terrain::{Pos, SUB, TILE};
use autorts_sim::world::TICKS_PER_SECOND;

use super::Situation;
use crate::drafts::{Strong, pair, setup_of};

/// Unit kinds and their shares of an army's worth.
pub type Mix = Vec<(usize, f64)>;
/// Unit kinds and how many of each.
pub type Army = Vec<(usize, u32)>;

/// What can be made far too strong in the chooser's deck, one at a time (`--blind`). Each goes to
/// one of its units that fight, in turn over the situations; what a unit is given it has besides
/// what it had, unless it says otherwise.
pub const BOOSTS: [(&str, &str); 18] = [
    ("none", "the same units as they are"),
    ("damage", "three times the damage"),
    ("health", "three times the health"),
    ("cost", "a third of the price"),
    ("heal", "mends others 40 health a second, 10 for each mana"),
    ("aura", "everybody near does twice the damage"),
    ("guard", "everybody near takes 40 points less of each kind of damage"),
    ("buff", "one friend at a time strikes three times as fast, for 15 s and 25 mana"),
    ("shield", "a shield of 400 on a friend, for 25 mana"),
    ("stun", "holds an enemy still for 12 s, for 25 mana"),
    ("cloud", "a poison cloud of 250 damage, for 25 mana"),
    ("slow", "a cloud that slows walking and striking by 80%, for 25 mana"),
    ("healer", "the heal, on a unit that can't attack"),
    ("caster", "the poison cloud, on a unit that can't attack"),
    ("bearer", "the aura of twice the damage, on a unit that can't attack"),
    ("duo", "the aura on a weak body (half the health, a quarter of the damage), and another unit that's a glass cannon (twice the damage, a third of the health)"),
    ("duo_heal", "the heal on a weak body (the same), and another unit that's a wall (three times the health, a third of the damage)"),
    ("spell", "what its own ability does, five times over"),
];

/// Makes something too strong (nothing, for ""), and says which units it's about: `n` picks them.
pub(crate) fn boost(f: &mut Faction, what: &str, n: usize) -> Vec<String> {
    if what.is_empty() {
        return Vec::new();
    }
    // (Units that fight and that something trains: the forms others turn into are left out.)
    let trained: BTreeSet<&String> = f.buildings.iter().flat_map(|b| &b.trains).collect();
    let can: Vec<usize> = (0..f.units.len())
        .filter(|&i| {
            let u = &f.units[i];
            !u.attacks.is_empty() && trained.contains(&u.id) && !u.abilities.iter().any(|a| matches!(a, Ability::Gather { .. }))
        })
        .filter(|&i| what != "spell" || f.units[i].abilities.iter().any(|a| Strong::stronger(a, 2.0).is_some()))
        .collect();
    if can.is_empty() {
        return Vec::new();
    }
    let i = can[n % can.len()];
    let give = |u: &mut Unit, a: Ability| {
        u.mana.get_or_insert(Mana { start: 50.0, max: 100.0, regen: 1.0 });
        u.abilities.push(a);
    };
    let name = String::from("Too strong");
    let heal = Ability::Heal { name: name.clone(), health_per_mana: 10.0, amount: 20.0, cooldown: 0.5, range: 3.0, research: None };
    let raise = |on, raises, mana_cost, radius, duration| Ability::Buff { name: name.clone(), on, raises, mana_cost, range: if radius > 0.0 { 0.0 } else { 6.0 }, radius, duration, cooldown: if radius > 0.0 { 0.0 } else { 1.0 }, research: None };
    let twice = raise(BuffOn::Aura, Raises { damage_percent: 100.0, ..Raises::default() }, 0.0, 5.0, 0.0);
    let guard = raise(BuffOn::Aura, Raises { melee_defense: 40.0, ranged_defense: 40.0, special_defense: 40.0, ..Raises::default() }, 0.0, 5.0, 0.0);
    let quick = raise(BuffOn::Ally, Raises { attack_speed_percent: 200.0, ..Raises::default() }, 25.0, 0.0, 15.0);
    let cloud = Ability::PoisonCloud { name: name.clone(), mana_cost: 25.0, range: 6.0, radius: 2.0, damage: 250.0, duration: 4.0, can_kill: true, cooldown: 3.0, research: None };
    let mut who = vec![i];
    let u = &mut f.units[i];
    match what {
        "damage" => u.attacks.iter_mut().for_each(|a| a.damage *= 3.0),
        "health" => u.health *= 3.0,
        "cost" => u.cost = Cost { matter: (u.cost.matter / 3).max(1), energy: u.cost.energy / 3 },
        "heal" => give(u, heal),
        "aura" => give(u, twice),
        "guard" => give(u, guard),
        "buff" => give(u, quick),
        "shield" => give(u, Ability::DefensiveMatrix { name, mana_cost: 25.0, range: 6.0, absorbs: 400.0, duration: 15.0, cooldown: 1.0, research: None }),
        "stun" => give(u, Ability::Lockdown { name, mana_cost: 25.0, range: 7.0, duration: 12.0, condition: LockdownCondition::Ground, cooldown: 1.0, research: None }),
        "cloud" => give(u, cloud),
        "slow" => give(u, Ability::SlowCloud { name, mana_cost: 25.0, range: 6.0, radius: 3.0, move_percent: 80.0, attack_percent: 80.0, duration: 8.0, cooldown: 3.0, research: None }),
        "healer" | "caster" | "bearer" => {
            u.attacks.clear();
            u.abilities.retain(|a| matches!(a, Ability::Transform { .. }));
            give(u, if what == "healer" { heal } else if what == "caster" { cloud } else { twice });
        }
        "duo" | "duo_heal" => {
            u.health *= 0.5;
            u.attacks.iter_mut().for_each(|a| a.damage *= 0.25);
            give(u, if what == "duo" { twice } else { heal });
            // (The other of the two shoots, if anything else in the deck does, for the first
            // pair, and fights up close for the second.)
            let near = what == "duo_heal";
            let fits = |k: &usize| f.units[*k].attacks.iter().any(|a| (a.kind == AttackType::Melee) == near);
            let rest: Vec<usize> = can.iter().copied().filter(|&k| k != i).collect();
            let of: Vec<usize> = rest.iter().copied().filter(fits).collect();
            let of = if of.is_empty() { rest } else { of };
            if of.is_empty() {
                return Vec::new();
            }
            let other = of[n / can.len() % of.len()];
            let (health, damage) = if near { (3.0, 1.0 / 3.0) } else { (1.0 / 3.0, 2.0) };
            f.units[other].health *= health;
            f.units[other].attacks.iter_mut().for_each(|a| a.damage *= damage);
            who.push(other);
        }
        "spell" => {
            for a in &mut u.abilities {
                if let Some(b) = Strong::stronger(a, 5.0) {
                    *a = b;
                }
            }
        }
        _ => {}
    }
    who.into_iter().map(|i| f.units[i].id.clone()).collect()
}

/// A situation's game, and the chooser's side of it.
pub struct Field {
    pub g: Game,
    pub me: u8,
    /// The chooser's units, workers apart: those that are trained, and those that others turn
    /// into.
    pub kinds: Vec<usize>,
    /// The ones made too strong.
    pub strong: Vec<usize>,
}

impl Field {
    pub fn new(s: &Situation, what: &str, n: usize) -> Field {
        let (decks, map) = pair(s.pair, s.seed, None, None);
        let mut setup: Setup = setup_of(&decks, ["v5", "v5"], map, s.seed + s.pair as u64, 20);
        let mine = s.me as usize - 1;
        let mut f = Faction::parse(setup.custom[mine].as_ref().expect("a deck's faction")).expect("a deck's faction");
        let ids = boost(&mut f, what, n);
        setup.custom[mine] = Some(f.to_toml());
        let g = setup.game().expect("a deck's game");
        let faction = g.player(s.me).faction;
        let kinds = Field::armed(&g, faction);
        let strong = ids.iter().filter_map(|id| g.unit_kind_index(faction, id)).collect();
        Field { g, me: s.me, kinds, strong }
    }

    /// Everything of a faction's that can be got and isn't a worker.
    pub fn armed(g: &Game, faction: usize) -> Vec<usize> {
        let trained = |k: usize| (0..g.building_kinds.len()).any(|b| g.building_kinds[b].trains.contains(&k));
        (0..g.units.len()).filter(|&k| g.units[k].faction == faction && g.units[k].gather.is_empty() && (trained(k) || made_from(g, k).is_some())).collect()
    }

    /// An army by the names of its units, of either side's faction.
    pub fn named(&self, player: u8, names: &[(String, f64)]) -> Vec<(usize, f64)> {
        let faction = self.g.player(player).faction;
        names.iter().filter_map(|(id, n)| Some((self.g.unit_kind_index(faction, id)?, *n))).collect()
    }

    pub fn id(&self, kind: usize) -> &str {
        &self.g.world.kinds[kind].id
    }

    pub fn worth(&self, army: &Army) -> u32 {
        army.iter().map(|&(k, n)| n * worth(&self.g, k)).sum()
    }

    /// So many of each kind as make up a mix for this much money, and no more than it: what's
    /// left over once each kind has its share in whole units goes on whichever is furthest short
    /// of its share and can still be paid for.
    pub fn counts(&self, mix: &Mix, budget: u32) -> Army {
        let sum: f64 = mix.iter().map(|m| m.1).sum::<f64>().max(1e-9);
        let mut want: Vec<(usize, f64)> = mix.iter().filter(|m| m.1 > 0.0).map(|&(k, w)| (k, budget as f64 * w / sum)).collect();
        want.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let price = |k: usize| worth(&self.g, k).max(1);
        let mut out: Army = want.iter().map(|&(k, w)| (k, (w / price(k) as f64) as u32)).collect();
        loop {
            let left = budget.saturating_sub(self.worth(&out));
            let short = |i: usize| want[i].1 - (out[i].1 * price(out[i].0)) as f64;
            let Some(i) = (0..out.len()).filter(|&i| price(out[i].0) <= left).max_by(|&a, &b| short(a).total_cmp(&short(b)).then(b.cmp(&a))) else { break };
            out[i].1 += 1;
            if out.iter().map(|o| o.1).sum::<u32>() >= 150 {
                break;
            }
        }
        out.retain(|o| o.1 > 0);
        if out.is_empty() && let Some(w) = want.first() {
            out.push((w.0, 1));
        }
        out.sort();
        out
    }
}

/// How the armies meet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct How {
    /// The enemy comes this many times over, `rest` seconds between, each time with this share
    /// of the money the chooser's army cost.
    pub waves: u32,
    pub share: f64,
    pub rest: u32,
    /// Everybody's mana is full to begin with, not what a unit's made with.
    pub full_mana: bool,
}

pub const ONCE: How = How { waves: 1, share: 1.0, rest: 0, full_mana: false };

/// How a fight came out: the shares of the two armies' worth that were lost, and the seconds it
/// took, rests apart.
#[derive(Clone, Copy, Debug, Default)]
pub struct Came {
    pub killed: f64,
    pub lost: f64,
    pub seconds: f64,
}

impl Came {
    /// The share killed less the share lost: 1 is all of theirs for nothing, 0 is even.
    pub fn value(&self) -> f64 {
        self.killed - self.lost
    }
}

/// An army drawn up in columns facing east, its middle at nought: shorter reach in front, what
/// can't attack at the back.
fn drawn_up(g: &Game, army: &Army, rng: &mut Rng) -> Vec<(usize, Pos)> {
    let reach = |k: usize| g.combat_kinds[k].attacks.iter().map(|a| a.range).max().unwrap_or(99 * TILE as i64);
    let mut order: Vec<(i64, u64, usize, u32)> = army.iter().map(|&(k, n)| (reach(k) / (2 * TILE as i64), rng.below(1 << 20), k, n)).collect();
    order.sort();
    let mut out = Vec::new();
    let mut back = 0;
    for (_, _, k, n) in order {
        let step = 2 * g.world.kinds[k].radius + 2 * SUB;
        let rows = ((14 * TILE) / step).clamp(1, n as i32);
        let columns = (n as i32 + rows - 1) / rows;
        for i in 0..n as i32 {
            let (c, r) = (i / rows, i % rows);
            let in_column = if c == columns - 1 { n as i32 - c * rows } else { rows };
            let mut aside = || rng.below(6 * SUB as u64) as i32 - 3 * SUB;
            out.push((k, Pos::new(back - c * step - step / 2 + aside(), (2 * r - in_column + 1) * step / 2 + aside())));
        }
        back -= columns * step + 2 * SUB;
    }
    for s in &mut out {
        s.1.x -= back / 2;
    }
    out
}

/// How long one meeting may last, in seconds: what's not settled by then counts as it stands. (Half
/// of them are over in 26, and what goes on past this is mostly one side chasing the other's last.)
const LONGEST: u32 = 45;

impl Field {
    /// The two armies meet on an open field, bot v5's small decisions on both sides. `layout`
    /// says who's to the west, who's made first, how far apart they start and how each is drawn
    /// up; `theirs` is one coming's army. The two are held to the same money: the side whose
    /// whole units came to a little more has its health cut down to make up for it, by the square
    /// of what it's over (a tenth more units is a fifth more strength, and a tenth more health a
    /// tenth).
    pub fn fight(&self, mine: &Army, theirs: &Army, layout: u64, how: &How) -> Came {
        let mut rng = Rng::new(layout * 7919 + 13);
        let mut g = FieldLike::of(&self.g).make(72, 48);
        let middle = Pos::new(36 * TILE, 24 * TILE);
        let apart = (15 + rng.below(5) as i32) * TILE;
        let west = layout.is_multiple_of(2);
        let first = (layout / 2).is_multiple_of(2);
        // (Side 0 is the chooser's.)
        let at = |side: usize, p: Pos| {
            let s = if (side == 0) == west { 1 } else { -1 };
            Pos::new((middle.x - s * apart / 2 + s * p.x).clamp(2 * TILE, 70 * TILE), (middle.y + s * p.y).clamp(2 * TILE, 46 * TILE))
        };
        let owners = [self.me, 3 - self.me];
        let (a, b) = (self.worth(mine) as f64, self.worth(theirs) as f64 / how.share);
        let hp = [(b / a).min(1.0).powi(2).max(0.4), (a / b).min(1.0).powi(2).max(0.4)];
        let left = |g: &Game, side: usize| -> f64 {
            let own = g.world.units.iter().filter(|u| u.owner == owners[side]);
            own.map(|u| worth(g, u.kind) as f64 * g.fighter(u.id).map_or(0, |f| f.hp.max(0)) as f64 / g.max_hp(u.kind).max(1) as f64).sum()
        };
        let mut put = |g: &mut Game, sides: &[usize]| {
            let drawn: Vec<(usize, Vec<(usize, Pos)>)> = sides.iter().map(|&s| (s, drawn_up(g, if s == 0 { mine } else { theirs }, &mut rng))).collect();
            let mut ids = [Vec::new(), Vec::new()];
            for n in 0..drawn.iter().map(|d| d.1.len()).max().unwrap_or(0) {
                for (side, units) in &drawn {
                    let Some(&(kind, p)) = units.get(n) else { continue };
                    let id = g.spawn_unit(owners[*side], kind, at(*side, p));
                    let (max, mana) = (g.max_hp(kind), g.max_mana(owners[*side], kind));
                    if let Some(f) = g.fighters.get_mut(&id) {
                        f.hp = ((max as f64 * hp[*side]) as i64).clamp(1, max);
                        if how.full_mana {
                            f.mana = mana;
                        }
                    }
                    ids[*side].push(id);
                }
            }
            ids
        };
        let goals = [at(1, Pos::new(0, 0)), at(0, Pos::new(0, 0))];
        let ids = put(&mut g, if first { &[0, 1] } else { &[1, 0] });
        let brought = [left(&g, 0), left(&g, 1)];
        g.see_now();
        let mut minds: Vec<(Intel, Tactics)> = [0, 1]
            .into_iter()
            .map(|side| {
                g.order_attack_move(&ids[side], goals[side]);
                let mut intel = Intel::new(&g, owners[side]);
                intel.alike = true;
                let mut t = Tactics::new(&g, &intel, layout);
                t.set_level(5);
                t.sim = false;
                t.skirmish_phase = Some(0);
                (intel, t)
            })
            .collect();
        let alive = |g: &Game, side: usize| g.world.units.iter().any(|u| u.owner == owners[side]);
        let mut killed = 0.0;
        let mut ticks = 0u32;
        for wave in 0..how.waves {
            if wave > 0 {
                // Back to where it stood, to mend for as long as it's left alone.
                let own: Vec<u32> = g.world.units.iter().filter(|u| u.owner == owners[0]).map(|u| u.id).collect();
                g.order_attack_move(&own, goals[1]);
                for _ in 0..how.rest * TICKS_PER_SECOND {
                    let (intel, tactics) = &mut minds[0];
                    tactics.skirmish(&mut g, intel, goals[1]);
                    g.step();
                }
                let ids = put(&mut g, &[1]);
                g.order_attack_move(&ids[1], goals[1]);
                let own: Vec<u32> = g.world.units.iter().filter(|u| u.owner == owners[0]).map(|u| u.id).collect();
                g.order_attack_move(&own, goals[0]);
            }
            let (mut quiet, mut before) = (0, (left(&g, 0), left(&g, 1)));
            for t in 0..LONGEST * TICKS_PER_SECOND {
                for n in 0..2 {
                    // (The two take turns at deciding first.)
                    let side = if (t / 6).is_multiple_of(2) == first { n } else { 1 - n };
                    let (intel, tactics) = &mut minds[side];
                    tactics.skirmish(&mut g, intel, goals[side]);
                }
                g.step();
                ticks += 1;
                if !alive(&g, 0) || !alive(&g, 1) {
                    break;
                }
                // (Nobody's been hurt for six seconds: they can't reach each other, or one of
                // them's only casters without mana.)
                if t.is_multiple_of(TICKS_PER_SECOND) {
                    let now = (left(&g, 0), left(&g, 1));
                    quiet = if now == before { quiet + 1 } else { 0 };
                    before = now;
                    if quiet >= 6 && t > 8 * TICKS_PER_SECOND {
                        break;
                    }
                }
            }
            killed += (1.0 - left(&g, 1) / brought[1]).max(0.0);
            // (What of a wave is still about when it's over goes, and isn't counted as killed.)
            if !alive(&g, 0) || wave + 1 == how.waves {
                break;
            }
            let rest: Vec<u32> = g.world.units.iter().filter(|u| u.owner == owners[1]).map(|u| u.id).collect();
            for id in rest {
                g.take_unit(id);
            }
        }
        Came { killed: killed / how.waves as f64, lost: (1.0 - left(&g, 0) / brought[0]).max(0.0), seconds: ticks as f64 / TICKS_PER_SECOND as f64 }
    }
}
