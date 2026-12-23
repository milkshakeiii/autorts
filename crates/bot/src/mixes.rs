//! Which mix of its units does best against the enemy's army: a table of what goes with what,
//! filled in from practice fights, and then arithmetic (bot v5, for the bot's own choice of army
//! and for AUTOMATE's: `planner::Composer` keeps one).
//!
//! One kind of unit at a time says nothing about a healer, an aura, or two kinds that are only
//! strong together. Trying every mix is far too many fights. So:
//!
//! - **A fight tried says how strong a mix is**: how big an army of the enemy's, beside its own
//!   cost, it's a match for (`strength`). 1 is even; 2 beats the same money's worth for next to
//!   nothing. A mix that's expected to win like that is tried against more than its money, so
//!   there's no top to it: something absurdly strong is told from something good.
//! - **The table** (`Table`) is what each kind is worth by itself and what each two kinds add to
//!   (or take from) each other, so a mix is worth the sum of its kinds' own, each by its share,
//!   and of every two kinds' together, by both shares. That holds: over 310 mixes in each of 32
//!   situations out of matches between drafted decks, tried once each, what the table leaves unexplained is
//!   about 7% of a mix's strength, and one fight's own chance is as much (2026-12-22).
//!   It's fitted to every fight tried so far, whatever was in it (`Fit`): a fight of five kinds
//!   corrects all of theirs, and what hasn't been tried is taken to be as things usually are.
//! - **Arithmetic finds the best mix** (`best_mix`): no fights, some thousandth of a second.
//! - **What to try next** is whatever could most likely turn out better than that: how good the
//!   table takes it to be, and some more for how unsure it is of it. So the best mixes are
//!   themselves tried and put right, and what can't come to anything isn't tried.
//! - **Every two kinds are tried together all the same**, one fight in three, those that look
//!   best first, and any that can't fight with a kind that can. Two that are far too strong
//!   together may each be nothing much, and then nothing the table knows hints at it. When every
//!   two have been tried and nothing's left that could be clearly better, it rests.
//! - **The enemy's army changes**: a fight against an army like the one it has now counts nearly
//!   in full and one against a different army for less, by how much was measured. So the table's
//!   never thrown away, and only what matters is tried again.
//!
//! Nothing here goes by what a unit is or can do: a healer, a caster or an aura's bearer that
//! can't attack is one of the kinds like any other, worth nothing by itself, and whether it
//! belongs in the army is for the fights to say.

use autorts_sim::game::Game;
use autorts_sim::rng::Rng;
use autorts_sim::terrain::{Pos, SUB, TILE};

use crate::fight::{Prediction, Side, SimUnit, Trial};
use crate::planner::worth;

/// Unit kinds and their shares of an army's worth.
pub type Mix = Vec<(usize, f64)>;

// ---- The fights ----

/// So many of each kind as make up a mix for this much money, and no more than it: what's left
/// over goes on whichever is furthest short of its share.
fn counts(g: &Game, mix: &Mix, budget: f64) -> Vec<(usize, u32)> {
    let sum: f64 = mix.iter().map(|m| m.1).sum::<f64>().max(1e-9);
    let price = |k: usize| worth(g, k).max(1) as f64;
    let mut out: Vec<(usize, u32, f64)> = mix.iter().filter(|m| m.1 > 0.0).map(|&(k, w)| (k, (budget * w / sum / price(k)) as u32, budget * w / sum)).collect();
    loop {
        let left = budget - out.iter().map(|o| o.1 as f64 * price(o.0)).sum::<f64>();
        let short = |o: &(usize, u32, f64)| o.2 - o.1 as f64 * price(o.0);
        let next = (0..out.len()).filter(|&i| price(out[i].0) <= left).max_by(|&a, &b| short(&out[a]).total_cmp(&short(&out[b])).then(b.cmp(&a)));
        let Some(i) = next else { break };
        out[i].1 += 1;
        if out.iter().map(|o| o.1).sum::<u32>() >= 150 {
            break;
        }
    }
    if out.iter().all(|o| o.1 == 0)
        && let Some(o) = out.iter_mut().max_by(|a, b| a.2.total_cmp(&b.2).then(b.0.cmp(&a.0)))
    {
        o.1 = 1;
    }
    out.into_iter().filter(|o| o.1 > 0).map(|o| (o.0, o.1)).collect()
}

/// An army drawn up in columns facing one way (1 for east, -1 for west), its front at `x`: those
/// with the least reach in front, and those that can't attack at the back.
fn drawn_up(g: &Game, army: &[(usize, u32)], x: i32, way: i32, health: f64, rng: &mut Rng) -> Side {
    let reach = |k: usize| g.combat_kinds[k].attacks.iter().map(|a| a.range).max().unwrap_or(99 * TILE as i64);
    // (Of two that reach as far, the cheaper, and then the one that comes first in the mix. Not
    // by the kinds' numbers: those of player 1's come before player 2's.)
    let mut order: Vec<(i64, u32, usize, u32)> = army.iter().map(|&(k, n)| (reach(k), worth(g, k), k, n)).collect();
    order.sort_by_key(|o| (o.0, o.1));
    let mut side = Side::default();
    let mut back = 0;
    for (_, _, k, n) in order {
        let step = 2 * g.world.kinds[k].radius + 2 * SUB;
        let rows = ((12 * TILE) / step).clamp(1, n as i32);
        let columns = (n as i32 + rows - 1) / rows;
        let max = g.max_hp(k);
        let hp = ((max as f64 * health) as i64).clamp(1, max);
        for i in 0..n as i32 {
            let (c, r) = (i / rows, i % rows);
            let in_column = if c == columns - 1 { n as i32 - c * rows } else { rows };
            let mut aside = || rng.below(6 * SUB as u64) as i32 - 3 * SUB;
            side.units.push(SimUnit { kind: k, pos: Pos::new(x * TILE - way * (back + c * step + step / 2) + aside(), 24 * TILE + (2 * r - in_column + 1) * step / 2 + aside()), hp });
        }
        back += columns * step;
    }
    side
}

/// As many units as there are in a fight, the two sides together: with more, both are for less
/// money. What a fight takes goes by its units more than their worth, and 2,400 of the cheapest
/// against as much come to 190. Over 11,000 fights on a quick core, with this, one took 25
/// thousandths of a second at 1,200 a side, 52 at 2,400 and 70 at 4,000, and the longest 153;
/// and what was chosen was as good as without it (2026-12-23).
const MOST_UNITS: u32 = 70;

/// A fight between two mixes, each for so much money. Whole units seldom come to that exactly:
/// the side that's over has its health cut down for it (by the square, as a tenth more units is a
/// fifth more strength and a tenth more health a tenth). `turn` says how far apart they start and
/// how they stand, so that a mix tried again isn't tried in the same way. How many units are in
/// it comes with it.
pub fn mix_fight(g: &Game, me: u8, mine: &Mix, theirs: &Mix, budgets: (f64, f64), turn: u32) -> Option<(Trial, usize)> {
    let mut budgets = budgets;
    let (mut a, mut b) = (counts(g, mine, budgets.0), counts(g, theirs, budgets.1));
    let units = a.iter().chain(&b).map(|x| x.1).sum::<u32>();
    if units > MOST_UNITS {
        let by = MOST_UNITS as f64 / units as f64;
        budgets = (budgets.0 * by, budgets.1 * by);
        (a, b) = (counts(g, mine, budgets.0), counts(g, theirs, budgets.1));
    }
    let cost = |army: &[(usize, u32)]| army.iter().map(|&(k, n)| (n * worth(g, k)) as f64).sum::<f64>();
    let (over_a, over_b) = (cost(&a) / budgets.0, cost(&b) / budgets.1);
    let health = |own: f64, other: f64| {
        let part = (other / own).min(1.0);
        (part * part).max(0.4)
    };
    let gap = [14, 12, 16, 13, 15][turn as usize % 5];
    let mut rng = Rng::new(turn as u64 * 7919 + 13);
    let (mine, theirs) = (drawn_up(g, &a, 28, 1, health(over_a, over_b), &mut rng), drawn_up(g, &b, 28 + gap, -1, health(over_b, over_a), &mut rng));
    Some((Trial::new(g, me, &mine, &theirs, 30, true, false)?, mine.units.len() + theirs.units.len()))
}

/// How strong an army was in a fight: how many times its own cost an army like the enemy's could
/// have cost for the fight to come out even. `give` is how many times its cost the enemy's did.
///
/// An army twice the size is more than twice as strong, and less than the four times that sums
/// of damage and health would have it: over 4,000 fights against 0.67 to 3 times an army's own
/// money, what's left of each side goes with the size to the power 1.75.
fn strength(p: &Prediction, give: f64) -> f64 {
    let part = |lost: u32, all: u32| (lost as f64 / all.max(1) as f64).clamp(0.03, 1.0);
    // (Roots alone, which come out the same on every machine: the power 1.75, and its inverse.)
    let law = |x: f64| x * x.sqrt() * x.sqrt().sqrt();
    let r = (1.0 - law(1.0 - part(p.theirs_lost, p.theirs))) / (1.0 - law(1.0 - part(p.mine_lost, p.mine)));
    // (What doesn't touch the enemy's army in half a minute isn't a match for any of it, however
    // little it loses itself. A flyer nothing can hit kills slowly and is.)
    let touched = (p.theirs_lost as f64 / p.theirs.max(1) as f64 / 0.02).min(1.0);
    r.sqrt() * r.sqrt().sqrt().sqrt().sqrt() * give * touched
}

/// How many times its money the enemy's army may cost in a fight: the most at which the mix is
/// still expected to win. (A fight that's won for nothing says only that it was.)
const GIVES: [f64; 6] = [1.0, 1.5, 2.0, 3.0, 4.5, 6.5];
const STILL_WINS: f64 = 1.1;

// ---- The table ----

/// A fight tried: the mix (its kinds' shares, in the order of the candidates), what it was
/// against, how big it was (in doublings of 1,200 a side), and how strong the mix was in it.
#[derive(Clone, Debug)]
pub struct Tried {
    pub mix: Vec<f64>,
    pub foe: Mix,
    pub size: f64,
    pub strength: f64,
}

/// How things usually are, before anything's tried, and how far from that they may be: what a
/// kind's worth by itself, what a kind adds to whatever it's with, both for as much of it as
/// there is and for a few of it as good as many (one aura's enough), and what one two add to
/// each other. And how far one fight is off, for each part of a mix's strength.
///
/// (Between what fitted 310 mixes in each of 32 situations out of matches, at 2,400 a side, and
/// what fitted five of those with each of seven things made far too strong: 2026-12-22. Those
/// for a kind that can't attack are guesses, as no card drafted today is one: with them, in the
/// army lab, an aura on such a body came to 0.04 less than the best there is, where it had been
/// 0.16 with the same numbers as for the rest.)
const USUAL_OWN: f64 = 0.85;
const USUAL_PAIR: f64 = 0.4;
/// The same for a kind with no attack in any form and one that has: enough that a few of it
/// among the rest are usually neither here nor there. (By itself it's worth nothing: that's
/// known without a fight.)
const USUAL_HELP: f64 = 1.0;
const OWN: f64 = 0.3;
const WITH_ANY: f64 = 0.3;
const A_FEW: f64 = 0.1;
const PAIR: f64 = 0.8;
/// The same two for a kind that can't attack: what it does for the rest is all there is to it.
const HELPS_ANY: f64 = 0.6;
const A_FEW_HELP: f64 = 0.6;
const OFF: f64 = 0.08;
const OFF_LEAST: f64 = 0.3;
/// How different two enemy armies are (by the root of the squares of what their shares differ by)
/// when a fight against the one says half as much of the other; and two sizes, in doublings.
/// (70 pairs of armies of the same enemy at 5, 8 and 12 minutes: 0.86 alike at 0.31, 0.6 at
/// 0.6, 0.35 at 0.9. And 0.92 between 1,200 and 2,400.)
const FOES_APART: f64 = 0.75;
const SIZES_APART: f64 = 3.4;

/// How much two mixes have to do with each other in the table. `fights` says which kinds have an
/// attack.
fn alike(x: &[f64], z: &[f64], fights: &[bool]) -> f64 {
    let (mut own, mut both, mut squares, mut with, mut few) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for ((&a, &b), &fights) in x.iter().zip(z).zip(fights) {
        if a > 0.0 && b > 0.0 {
            if fights {
                own += a * b;
            }
            both += a * b;
            squares += a * a * b * b;
            let (w, f) = if fights { (WITH_ANY, A_FEW) } else { (HELPS_ANY, A_FEW_HELP) };
            with += w * w * a * (1.0 - a) * b * (1.0 - b);
            few += f * f * a_few(a) * a_few(b);
        }
    }
    OWN * OWN * own + PAIR * PAIR * (both * both - squares) / 2.0 + with + few
}

/// How much there is of what a few of a kind do for the rest, for its share: most of it at a
/// tenth, and less again as there are fewer of the rest.
fn a_few(share: f64) -> f64 {
    share / (share + 0.05) * (1.0 - share)
}

/// What's usual between two kinds.
fn usual_pair(a: bool, b: bool) -> f64 {
    match (a, b) {
        (true, true) => USUAL_PAIR,
        (false, false) => 0.0,
        _ => USUAL_HELP,
    }
}

fn less_for(apart2: f64, half_at: f64) -> f64 {
    1.0 / (1.0 + apart2 / (half_at * half_at))
}

/// How far apart two enemy armies are, squared.
fn foes_apart2(a: &Mix, b: &Mix) -> f64 {
    let of = |m: &Mix, k: usize| m.iter().find(|x| x.0 == k).map_or(0.0, |x| x.1);
    a.iter().map(|&(k, w)| w - of(b, k)).chain(b.iter().filter(|x| !a.iter().any(|y| y.0 == x.0)).map(|x| x.1)).map(|d| d * d).sum()
}

fn conditions_alike(a: (&Mix, f64), b: (&Mix, f64)) -> f64 {
    less_for(foes_apart2(a.0, b.0), FOES_APART) * less_for((a.1 - b.1) * (a.1 - b.1), SIZES_APART)
}

/// What each kind's worth by itself, and what each two add to each other.
#[derive(Clone, Debug, Default)]
pub struct Table {
    own: Vec<f64>,
    /// By both kinds' numbers: `pair[i * n + j]`.
    pair: Vec<f64>,
    /// What a few of each do for the rest (`a_few`).
    few: Vec<f64>,
}

impl Table {
    /// How strong a mix is by the table.
    pub fn strength(&self, x: &[f64]) -> f64 {
        let n = self.own.len();
        let mut sum = 0.0;
        for i in 0..n {
            if x[i] <= 0.0 {
                continue;
            }
            let mut of = self.own[i];
            for j in i + 1..n {
                of += x[j] * self.pair[i * n + j];
            }
            sum += x[i] * of + self.few[i] * a_few(x[i]);
        }
        sum
    }
}

/// The table fitted to the fights tried, and what's needed to say how sure it is of a mix.
///
/// (It's the usual way of fitting many unknowns to few and rough answers: each answer pulls what
/// it's about away from what's usual, by how far off it may be itself.)
pub struct Fit<'a> {
    pub table: Table,
    tried: &'a [Tried],
    fights: &'a [bool],
    /// How much each of them has to do with the enemy's army now.
    now: Vec<f64>,
    /// The lower triangle, row by row, whose square is how much the fights have to do with each
    /// other.
    root: Vec<f64>,
}

impl<'a> Fit<'a> {
    /// `fights` says which of the kinds have an attack, in some form.
    pub fn new(fights: &'a [bool], tried: &'a [Tried], foe: &Mix, size: f64) -> Fit<'a> {
        let (m, n) = (tried.len(), fights.len());
        let now: Vec<f64> = tried.iter().map(|t| conditions_alike((&t.foe, t.size), (foe, size))).collect();
        let own_usual: Vec<f64> = fights.iter().map(|&f| if f { USUAL_OWN } else { 0.0 }).collect();
        let usual_table = Table { own: own_usual.clone(), pair: (0..n * n).map(|p| if p / n == p % n { 0.0 } else { usual_pair(fights[p / n], fights[p % n]) }).collect(), few: vec![0.0; n] };
        // The root of the matrix (Cholesky's).
        let mut root = vec![0.0; m * m];
        for a in 0..m {
            for b in 0..=a {
                let (s, t) = (&tried[a], &tried[b]);
                let mut v = alike(&s.mix, &t.mix, fights) * conditions_alike((&s.foe, s.size), (&t.foe, t.size));
                if a == b {
                    let off = OFF * s.strength.max(OFF_LEAST);
                    v += off * off;
                }
                for c in 0..b {
                    v -= root[a * m + c] * root[b * m + c];
                }
                root[a * m + b] = if a == b { v.max(1e-9).sqrt() } else { v / root[b * m + b] };
            }
        }
        // How hard each fight pulls.
        let mut pull: Vec<f64> = tried.iter().map(|t| t.strength - usual_table.strength(&t.mix)).collect();
        for a in 0..m {
            for b in 0..a {
                pull[a] -= root[a * m + b] * pull[b];
            }
            pull[a] /= root[a * m + a];
        }
        for a in (0..m).rev() {
            for b in a + 1..m {
                pull[a] -= root[b * m + a] * pull[b];
            }
            pull[a] /= root[a * m + a];
        }
        // And what that makes of the table.
        let (mut own, mut with, mut few, mut pair) = (own_usual, vec![0.0; n], vec![0.0; n], vec![0.0; n * n]);
        for ((t, &p), &c) in tried.iter().zip(&pull).zip(&now) {
            let p = p * c;
            for i in 0..n {
                let x = t.mix[i];
                if x <= 0.0 {
                    continue;
                }
                if fights[i] {
                    own[i] += OWN * OWN * p * x;
                }
                let (w, f) = if fights[i] { (WITH_ANY, A_FEW) } else { (HELPS_ANY, A_FEW_HELP) };
                with[i] += w * w * p * x * (1.0 - x);
                few[i] += f * f * p * a_few(x);
                for j in i + 1..n {
                    pair[i * n + j] += PAIR * PAIR * p * x * t.mix[j];
                }
            }
        }
        for i in 0..n {
            for j in i + 1..n {
                pair[i * n + j] += usual_table.pair[i * n + j] + with[i] + with[j];
                pair[j * n + i] = pair[i * n + j];
            }
        }
        Fit { table: Table { own, pair, few }, tried, fights, now, root }
    }

    /// How far off the table may be about a mix.
    pub fn unsure(&self, x: &[f64]) -> f64 {
        let m = self.tried.len();
        let mut told = Vec::with_capacity(m);
        let mut left = alike(x, x, self.fights);
        for a in 0..m {
            let mut v = alike(x, &self.tried[a].mix, self.fights) * self.now[a];
            for (b, t) in told.iter().enumerate() {
                v -= self.root[a * m + b] * t;
            }
            v /= self.root[a * m + a];
            left -= v * v;
            told.push(v);
        }
        left.max(0.0).sqrt()
    }
}

// ---- What a mix costs besides its units ----

/// What the army's to be made with, and what of its money a mix would lose to other things.
/// Everything by unit is in the order of the candidates.
#[derive(Clone, Debug, Default)]
pub struct Terms {
    /// The part of the army that's there already, and its shares.
    pub kept: f64,
    pub have: Vec<f64>,
    /// What the army will have cost, with what's to be made for it.
    pub money: f64,
    /// The buildings each unit still needs, and what every building costs.
    pub needs: Vec<Vec<usize>>,
    pub prices: Vec<f64>,
    /// The building that makes each unit; how many of each building there are; and how much of a
    /// unit (by worth) one place makes in the time there is.
    pub makers: Vec<usize>,
    pub places: Vec<f64>,
    pub makes: Vec<f64>,
    /// What each unit's worth for its supply, the same for the enemy's army, and how far it's
    /// supply that's short, not money: from 0 to 1.
    pub dear: Vec<f64>,
    pub foe_dear: f64,
    pub short: f64,
    /// The units there are to choose among, and those that can be made already.
    pub open: Vec<bool>,
    pub ready: Vec<bool>,
    /// Those with an attack, in some form.
    pub fights: Vec<bool>,
}

/// A kind with less of an army than this isn't in it.
const LEAST_SHARE: f64 = 0.04;

impl Terms {
    /// The army there'll be, with this added to what's there.
    fn with_added(&self, added: &[f64]) -> Vec<f64> {
        if self.kept <= 0.0 {
            return added.to_vec();
        }
        added.iter().zip(&self.have).map(|(a, h)| a * (1.0 - self.kept) + h * self.kept).collect()
    }

    /// With nothing to make that can fight (a person has handed over the healers' building and no
    /// other), not all the money's to go on it: only as long as what it adds to the army is more
    /// than half of what as much of the army's worth. Nothing at all with no army.
    fn held_back(&self, table: &Table) -> Option<Terms> {
        if self.kept <= 0.0 {
            return None;
        }
        let had = table.strength(&self.have);
        let mut best: Option<(f64, Terms)> = None;
        for spent in [0.0, 0.03, 0.06, 0.1, 0.15, 0.2, 0.3, 0.45, 0.7, 1.0] {
            let size = self.kept + spent * (1.0 - self.kept);
            let terms = Terms { kept: self.kept / size, money: self.money * size, ..self.clone() };
            let Some((strength, _)) = best_mix(table, &terms, &terms.open, None) else { continue };
            let gain = strength * size - had * (size - self.kept) / 2.0;
            if best.as_ref().is_none_or(|b| gain > b.0) {
                best = Some((gain, terms));
            }
        }
        best.map(|b| b.1)
    }

    /// How big an army it comes to, beside one with nothing else to pay for: less for the
    /// buildings it still needs and the places to make it that there aren't yet, as a part of
    /// all that's spent; and, as far as it's supply that's short, by what its units are worth
    /// for theirs beside the enemy's.
    fn size_of(&self, army: &[f64], added: &[f64]) -> f64 {
        let mut size = 1.0;
        if self.money > 0.0 {
            let mut called: Vec<usize> = Vec::new();
            let mut wanted: Vec<(usize, f64)> = Vec::new();
            for (i, &a) in added.iter().enumerate().filter(|a| *a.1 > 0.0) {
                for &b in &self.needs[i] {
                    if !called.contains(&b) {
                        called.push(b);
                    }
                }
                let places = a * (1.0 - self.kept) * self.money / self.makes[i].max(1.0);
                match wanted.iter_mut().find(|w| w.0 == self.makers[i]) {
                    Some(w) => w.1 += places,
                    None => wanted.push((self.makers[i], places)),
                }
            }
            let buildings: f64 = called.iter().map(|&b| self.prices[b]).sum();
            let more: f64 = wanted.iter().map(|&(b, n)| (n - self.places[b] - if called.contains(&b) { 1.0 } else { 0.0 }).max(0.0) * self.prices[b]).sum();
            size = (1.0 - (buildings + more) / self.money).max(0.05);
        }
        if self.short > 0.0 {
            let supply: f64 = army.iter().zip(&self.dear).map(|(a, d)| a / d.max(1e-9)).sum();
            size *= 1.0 - self.short + self.short / (supply * self.foe_dear).max(1e-9);
        }
        size
    }
}

/// A mix with a kind given more of it, or none of it.
fn more_of(x: &[f64], kind: usize, by: f64) -> Vec<f64> {
    let mut out: Vec<f64> = x.iter().map(|a| a * (1.0 - by)).collect();
    out[kind] += by;
    out
}

fn without(x: &[f64], kind: usize) -> Option<Vec<f64>> {
    let left = 1.0 - x[kind];
    (x[kind] > 0.0 && left > 1e-6).then(|| x.iter().enumerate().map(|(i, a)| if i == kind { 0.0 } else { a / left }).collect())
}

/// The addition that makes the best army by the table, and how good that is: from the best kind
/// alone, the best two together, and `also`, by moving shares about for as long as it helps.
fn best_mix(table: &Table, terms: &Terms, open: &[bool], also: Option<&[f64]>) -> Option<(f64, Vec<f64>)> {
    let n = open.len();
    let value = |added: &[f64]| {
        let army = terms.with_added(added);
        table.strength(&army) * terms.size_of(&army, added)
    };
    let kinds: Vec<usize> = (0..n).filter(|&k| open[k]).collect();
    let mut alone: Option<(f64, Vec<f64>)> = None;
    let mut two: Option<(f64, Vec<f64>)> = None;
    let better = |best: &mut Option<(f64, Vec<f64>)>, x: Vec<f64>| {
        let v = value(&x);
        if best.as_ref().is_none_or(|b| v > b.0) {
            *best = Some((v, x));
        }
    };
    for (i, &a) in kinds.iter().enumerate() {
        let mut x = vec![0.0; n];
        x[a] = 1.0;
        for &b in &kinds[i + 1..] {
            for by in [0.25, 0.5, 0.75] {
                better(&mut two, more_of(&x, b, by));
            }
        }
        better(&mut alone, x);
    }
    let also = also.filter(|x| (0..n).all(|k| x[k] <= 0.0 || open[k])).map(|x| (value(x), x.to_vec()));
    let mut best: Option<(f64, Vec<f64>)> = None;
    for from in [alone, two, also].into_iter().flatten() {
        let mut now = from;
        for step in [0.3, 0.15, 0.07] {
            for _ in 0..8 {
                let mut next: Option<(f64, Vec<f64>)> = None;
                for &k in &kinds {
                    better(&mut next, more_of(&now.1, k, step));
                    if let Some(x) = without(&now.1, k) {
                        better(&mut next, x);
                    }
                }
                match next {
                    Some(b) if b.0 > now.0 + 1e-4 => now = b,
                    _ => break,
                }
            }
        }
        // (What's hardly in it isn't worth a building, or an order.)
        for k in 0..n {
            if now.1[k] > 0.0
                && now.1[k] < LEAST_SHARE
                && let Some(x) = without(&now.1, k)
            {
                now = (value(&x), x);
            }
        }
        if best.as_ref().is_none_or(|b| now.0 > b.0) {
            best = Some(now);
        }
    }
    best
}

// ---- Choosing, and choosing what to try ----

/// What's worth trying counts for this much more for each unit of how far one fight could move
/// what's thought of it; and it's not worth trying unless that makes it this much better than
/// what's chosen. (In the army lab, a hundred situations at three sizes, what 40 fights chose
/// killed 0.44 more of the enemy's army than it lost of its own with 1, and 0.45 with 2, each
/// +-0.03; the best there is, 0.54; and choosing one unit at a time, 0.23. So it hardly matters:
/// 2026-12-22.)
const HOPE: f64 = 2.0;
const WORTH_TRYING: f64 = 0.03;
/// What's chosen is only changed for something this much better, as a part of it.
const CLEAR_GAIN: f64 = 0.03;
/// As many fights as are kept: past that, the one that says least about the enemy's army now
/// goes.
const MOST_KEPT: usize = 90;

/// What's to be fought next: the mix and how many times its money the enemy's army costs.
pub type Next = (Vec<f64>, f64);

/// What came of thinking it over.
#[derive(Clone, Debug, Default)]
pub struct Thought {
    /// What to add to the army, the army that makes, and how strong it is for its money.
    pub added: Vec<f64>,
    pub army: Vec<f64>,
    pub value: f64,
    /// How good the best is that can be made already, beside that.
    pub ready: f64,
    /// Every kind that's open, by how good the army would be with a good part of it more, beside
    /// the best: best first.
    pub beside: Vec<(usize, f64)>,
    /// What to try next. Nothing, if nothing's likely to be better.
    pub next: Vec<Next>,
}

/// Two kinds have been tried together once they were both this much of a mix, as the one share
/// times the other: a third each is.
const TOGETHER: f64 = 0.1;
/// How much of a kind that can't attack is tried with one that can.
const OF_HELP: f64 = 0.25;
/// One fight in so many goes to two that haven't been.
const PAIRS_TURN: usize = 3;

/// The best army by the fights tried so far, and which to try next (`many` of them). `had` is
/// what was chosen last; `first` the kinds in the order they're to be tried in, each by itself,
/// before anything else; `fought` how many fights there have been, forgotten ones too; and
/// `together` which kinds have been tried together (`TOGETHER`), by both their numbers.
pub fn think(tried: &[Tried], foe: &Mix, size: f64, terms: &Terms, had: Option<&[f64]>, first: &[usize], fought: usize, together: &[bool], many: usize) -> Thought {
    let n = terms.open.len();
    let one = |k: usize| {
        let mut x = vec![0.0; n];
        x[k] = 1.0;
        x
    };
    let give = |strength: f64| GIVES.iter().copied().filter(|g| strength >= g * STILL_WINS).fold(1.0, f64::max);
    let mut out = Thought::default();
    let fit = Fit::new(&terms.fights, tried, foe, size);
    let had_already = &terms.have;
    let held;
    let mut holds_back = false;
    let terms = if (0..n).any(|k| terms.open[k] && terms.fights[k]) {
        terms
    } else {
        let Some(less) = terms.held_back(&fit.table) else { return out };
        held = less;
        holds_back = true;
        &held
    };
    let value = |table: &Table, added: &[f64]| {
        let army = terms.with_added(added);
        table.strength(&army) * terms.size_of(&army, added)
    };
    let Some((best, added)) = best_mix(&fit.table, terms, &terms.open, had) else { return out };
    // (Only a clear gain is worth changing its mind for.)
    let kept = had.filter(|x| (0..n).all(|k| x[k] <= 0.0 || terms.open[k])).map(|x| (value(&fit.table, x), x)).filter(|k| best < k.0 * (1.0 + CLEAR_GAIN));
    (out.value, out.added) = kept.map_or((best, added.clone()), |(v, x)| (v, x.to_vec()));
    out.army = terms.with_added(&out.added);
    out.ready = if out.added.iter().enumerate().all(|(k, &a)| a <= 0.0 || terms.ready[k]) { 1.0 } else { best_mix(&fit.table, terms, &terms.ready, None).map_or(0.0, |b| b.0 / best.max(1e-9)).clamp(0.0, 1.0) };
    out.beside = (0..n).filter(|&k| terms.open[k]).map(|k| (k, value(&fit.table, &more_of(&out.added, k, 0.3)) / out.value.max(1e-9))).collect();
    out.beside.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));

    // What to try. Each kind by itself first.
    for &k in first.iter().filter(|&&k| terms.open[k] && terms.fights[k] && !together[k * n + k]).take(many) {
        out.next.push((one(k), 1.0));
    }
    let mut all: Vec<Tried> = Vec::new();
    // Then whatever has the most in it: any two kinds, or the best there is and what's near it.
    let kinds: Vec<usize> = (0..n).filter(|&k| terms.open[k]).collect();
    while out.next.len() < many {
        if all.is_empty() {
            all = tried.to_vec();
        }
        // (With more than one to be tried at once, the ones before are taken to come out as
        // they're expected to.)
        for (x, _) in out.next.iter().skip(all.len() - tried.len()) {
            all.push(Tried { mix: x.clone(), foe: foe.clone(), size, strength: fit.table.strength(x) });
        }
        let again;
        let fit = if all.len() == tried.len() {
            &fit
        } else {
            again = Fit::new(&terms.fights, &all, foe, size);
            &again
        };
        // One of the pairs nobody's tried, if it's their turn: of those with one that can't fight,
        // a quarter of that.
        let mut pair: Option<(f64, Vec<f64>, f64)> = None;
        for (i, &a) in kinds.iter().enumerate() {
            for &b in &kinds[i + 1..] {
                if together[a * n + b] || !(terms.fights[a] || terms.fights[b]) || out.next.iter().any(|x| x.0[a] * x.0[b] >= TOGETHER) {
                    continue;
                }
                let x = more_of(&one(a), b, if !terms.fights[b] { OF_HELP } else if !terms.fights[a] { 1.0 - OF_HELP } else { 0.5 });
                let army = terms.with_added(&x);
                let s = fit.table.strength(&army);
                let v = (s + HOPE * fit.unsure(&army)) * terms.size_of(&army, &x);
                if pair.as_ref().is_none_or(|p| v > p.0) {
                    pair = Some((v, x, fit.table.strength(&more_of(&one(a), b, 0.5))));
                }
            }
        }
        if (fought + out.next.len()) % PAIRS_TURN == PAIRS_TURN - 1
            && let Some((_, x, s)) = pair.take()
        {
            out.next.push((x, give(s)));
            continue;
        }
        let mut top: Option<(f64, Vec<f64>, f64)> = None;
        let mut look_at = |army: Vec<f64>, part: f64| {
            let s = fit.table.strength(&army);
            // (How unsure it is takes the most working out: not if it couldn't be enough.)
            let most = alike(&army, &army, &terms.fights).sqrt();
            if top.as_ref().is_some_and(|t| (s + HOPE * most) * part <= t.0) {
                return;
            }
            // (How far one fight could move what's thought of it.)
            let (sd, off) = (fit.unsure(&army), OFF * s.max(OFF_LEAST));
            let v = (s + HOPE * sd * sd / (sd * sd + off * off).sqrt()) * part;
            if top.as_ref().is_none_or(|t| v > t.0) {
                top = Some((v, army, s));
            }
        };
        // (Where money's held back, what the army is without any more of what it would go on, or
        // with less, is what says whether it should be.)
        if holds_back {
            for &k in &kinds {
                for by in [0.0, 0.15, 0.3] {
                    look_at(more_of(had_already, k, by), 1.0);
                }
            }
        }
        let mut look = |x: Vec<f64>| {
            let army = terms.with_added(&x);
            let part = terms.size_of(&army, &x);
            look_at(army, part);
        };
        for x in [&added, &out.added] {
            look(x.clone());
            for &k in &kinds {
                look(more_of(x, k, 0.3));
                look(more_of(x, k, 0.12));
                if let Some(x) = without(x, k) {
                    look(x);
                }
            }
        }
        for (i, &a) in kinds.iter().enumerate() {
            look(one(a));
            for &b in &kinds[i + 1..] {
                for by in [0.5, 0.2, 0.8] {
                    look(more_of(&one(a), b, by));
                }
            }
        }
        match top {
            Some((v, x, s)) if v > out.value * (1.0 + WORTH_TRYING) => out.next.push((x, give(s))),
            _ => match pair {
                Some((_, x, s)) => out.next.push((x, give(s))),
                None => break,
            },
        }
    }
    out
}

// ---- As the match goes ----

/// What there is to go by at the moment.
#[derive(Clone, Debug, Default)]
pub struct Now {
    /// The enemy's army as far as it can be told, its shares coming to 1, and what it's worth.
    pub foe: Mix,
    pub foe_worth: f64,
    pub terms: Terms,
    /// The kinds in the order to try them in, each by itself.
    pub first: Vec<usize>,
}

/// The fights tried so far and what's made of them, brought along twice a second. Everything
/// that takes long is done on a helper thread (`fight::ask_for`): the fights, and the arithmetic
/// after them. What came of it is taken at a tick that's fixed when it's asked for.
pub struct Mixes {
    me: u8,
    /// The candidates' kinds, in their order.
    pub kinds: Vec<usize>,
    tried: Vec<Tried>,
    pub thought: Thought,
    asked: Option<(u64, crate::fight::Answer<(Vec<Tried>, Thought)>)>,
    round: u64,
    /// How many fights have been tried.
    pub fought: usize,
    /// Which kinds have been tried together, by both their numbers.
    together: Vec<bool>,
    /// Whether the last thought had nothing left that's worth trying.
    through: bool,
}

/// A round's fights have this many rounds to be done in: a second. (Given half a second, on a
/// busy machine, a match between two sides of cheap units stood still for 16 s in all waiting
/// for them, half a second at a time: 2026-12-23.)
const ROUNDS: u64 = 2;
/// How many fights a round has at the most, if they're small enough (`MOST_UNITS`).
const AT_ONCE: usize = 2;

/// With nothing worth trying, it's thought over again every so many rounds.
const REST: u64 = 6;

/// The sizes armies are tried at, by what the enemy's army is worth.
fn size_for(foe_worth: f64) -> f64 {
    if foe_worth >= 3400.0 {
        2.0
    } else if foe_worth >= 1700.0 {
        1.0
    } else {
        0.0
    }
}

/// What a side's army is worth at each size. (The largest is less than two doublings, to keep a
/// fight within a few hundredths of a second.)
fn money_at(size: f64) -> f64 {
    if size < 0.5 {
        1200.0
    } else if size < 1.5 {
        2400.0
    } else {
        4000.0
    }
}

impl Mixes {
    pub fn new(me: u8, kinds: Vec<usize>) -> Mixes {
        let together = vec![false; kinds.len() * kinds.len()];
        Mixes { me, kinds, together, through: false, tried: Vec::new(), thought: Thought::default(), asked: None, round: 0, fought: 0 }
    }

    /// Whether every kind there is to choose among has been tried, and a few together; or
    /// there's nothing to try. (A person may have handed over a place that makes one kind.)
    pub fn knows_enough(&self) -> bool {
        !self.thought.army.is_empty() && (self.through || self.fought >= self.kinds.len() * 3 / 2)
    }

    /// Whether there's nothing left that's worth trying, as things stand.
    pub fn rests(&self) -> bool {
        self.asked.is_none() && self.through
    }

    /// One round: takes what's come of the last fights, if they're due, and asks for the next.
    pub fn go_on(&mut self, g: &Game, now: &Now) {
        self.round += 1;
        let size = size_for(now.foe_worth);
        if let Some((due, _)) = &self.asked {
            if *due > self.round {
                return;
            }
            let (_, answer) = self.asked.take().expect("just looked at");
            let (fights, thought) = answer.take();
            self.fought += fights.len();
            let n = self.kinds.len();
            for f in &fights {
                for a in 0..n {
                    for b in 0..n {
                        self.together[a * n + b] |= f.mix[a] * f.mix[b] >= TOGETHER;
                    }
                }
            }
            self.tried.extend(fights);
            while self.tried.len() > MOST_KEPT {
                let like = |t: &Tried| conditions_alike((&t.foe, t.size), (&now.foe, size));
                let least = (0..self.tried.len()).min_by(|&a, &b| like(&self.tried[a]).total_cmp(&like(&self.tried[b]))).expect("some");
                self.tried.remove(least);
            }
            self.through = thought.next.is_empty();
            self.thought = thought;
        }
        let fights: Vec<(Vec<f64>, f64)> = std::mem::take(&mut self.thought.next);
        if fights.is_empty() && self.through && !self.round.is_multiple_of(REST) {
            return;
        }
        let money = money_at(size);
        // (No more of them than come to one of the biggest there may be.)
        let mut units = 0;
        let set_up: Vec<(Vec<f64>, f64, Trial)> = fights
            .into_iter()
            .enumerate()
            .filter_map(|(i, (mix, give))| {
                let mine: Mix = self.kinds.iter().zip(&mix).filter(|m| *m.1 > 0.0).map(|(&k, &w)| (k, w)).collect();
                // (Between the two they come to the same money whatever the one gives the other.)
                let root = give.sqrt();
                let trial = mix_fight(g, self.me, &mine, &now.foe, (money / root, money * root), (self.fought + i) as u32);
                let (trial, n) = trial?;
                units += n;
                (i == 0 || units <= MOST_UNITS as usize).then_some((mix, give, trial))
            })
            .collect();
        let (mut tried, now, together, fought) = (self.tried.clone(), now.clone(), self.together.clone(), self.fought);
        let had = (!self.thought.added.is_empty()).then(|| self.thought.added.clone());
        let work = move || {
            let new: Vec<Tried> = set_up.into_iter().map(|(mix, give, trial)| Tried { mix, foe: now.foe.clone(), size, strength: strength(&trial.run(), give) }).collect();
            tried.extend(new.iter().cloned());
            let thought = think(&tried, &now.foe, size, &now.terms, had.as_deref(), &now.first, fought + new.len(), &together, AT_ONCE);
            (new, thought)
        };
        self.asked = Some((self.round + ROUNDS, crate::fight::ask_for(work)));
    }

    /// The fights kept, best first, for logs and tests: the mix by its kinds' names and how
    /// strong it was.
    pub fn says(&self, g: &Game) -> String {
        let mut all: Vec<&Tried> = self.tried.iter().collect();
        all.sort_by(|a, b| b.strength.total_cmp(&a.strength));
        let of = |x: &[f64]| self.kinds.iter().zip(x).filter(|m| *m.1 > 0.0).map(|(&k, &w)| format!("{} {:.0}", g.world.kinds[k].id, 100.0 * w)).collect::<Vec<_>>().join(", ");
        format!("{} fights, {:.2} by {}; {}", self.fought, self.thought.value, of(&self.thought.army), all.iter().map(|t| format!("{} = {:.2}", of(&t.mix), t.strength)).collect::<Vec<_>>().join("; "))
    }
}

#[cfg(test)]
mod tests;
