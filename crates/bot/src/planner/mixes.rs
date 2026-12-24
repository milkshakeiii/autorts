//! Choosing an army by trying mixes of its units, all through a match (from bot v5, 2026-12-23).
//!
//! About once a second a practice fight is tried on a helper thread: some mix of this side's
//! units against the enemy's army as it's known, for the same money. Every unit's in it the same
//! way, those that can't attack too, so what only helps others, and what's only strong with
//! something else, is found by what it does. What a fight says of one mix goes for others as
//! well, by how much alike they are, and for the enemy's later armies, by how much alike those
//! are (`Guess`). So nothing's thrown away when the enemy's army moves on, and nothing's believed
//! for longer than it holds.
//!
//! - **The best there is** is the mix that was tried and that all the trials together say the
//!   most for, less half of what that may be off. Another takes its place only for a clear gain.
//! - **The next trial** is a step from the best one (some of it moved to another unit, or a unit
//!   dropped, halved or doubled) one time in four, and otherwise anything at all, those not much
//!   is known of first: any unit alone, any two together, or anything that did well before.
//! - **When the best one wins clearly** the enemy gets half as much again, and again, and what's
//!   found is put on one scale (`STEP`). At the same money there's a most a mix can do, and
//!   something absurdly strong would look like something good.
//! - **What it takes** counts as so much less army: buildings that aren't up, more places to make
//!   it in than there are, and supply where that's what's short. There are two choices: the best
//!   there is, which says what's put up, and the best to make next with what's up, which has to
//!   make do with the places there are.
//!
//! What it's worth, in practice fights at equal cost (share killed less share lost; `tools
//! armylab` on 80 situations nothing was tuned on, armies of 1,200 to 4,800): +0.45 after 40
//! trials, where the best there is is +0.52, the best single unit +0.31, and choosing by how one
//! unit at a time does, as bot v4 does, +0.18. A match has had 40 trials after half a minute. In
//! matches on the cards it won 59.8 +-2.5% of 224 against bot v5 with bot v4's way of choosing,
//! and with the old teams 59% of 114.
//! With one unit, healer or pair made far too strong it finds it (`tools armylab blind`), and
//! makes two to four times as much of it, but no more of those matches were won for that.
//! Less of it reaches the field than is chosen: a side's plan was worth +0.15 to +0.2 against the
//! army the enemy had by then, and its army little more than nothing (`tools armylab follow`),
//! since the enemy's army moves on, and the places and the money for the plan aren't there.
//!
//! **Tried and left out:**
//!
//! - Trying what to add to the army there is, and not an army from nothing. It's the question
//!   that's really asked, but the answers were worse even for that: with what was older than two
//!   minutes, armies were worth +0.29 that way and +0.35 this way (48 sides). An army is made anew
//!   every two minutes, and the old one's part in every trial hid what the new one did.
//! - Judging what to make next as it would come out of the places that are up (what they couldn't
//!   make of one unit, made of the rest). It kept to its plan better and won 46.9 +-1.6% of 224.

use autorts_sim::game::Game;
use autorts_sim::rng::Rng;
use autorts_sim::terrain::{Pos, SUB, TILE};

use super::worth;
use crate::fight::{Answer, Prediction, Side, SimUnit, Trial, ask};

#[cfg(test)]
mod tests;

/// Unit kinds and their shares of an army's worth.
pub type Mix = Vec<(usize, f64)>;

/// The most units a side of a practice fight has: beyond that both sides are made smaller. (With
/// 64, and armies of nothing but the cheapest units, a trial took 108 ms on average and 205 at
/// the most, and one side's thinking an eighth of a core.)
const MOST_UNITS: u32 = 40;
/// How long one may last, in seconds.
const LONGEST: u32 = 35;

/// A mix with each kind once, in the order `by` gives them, and shares that come to 1. (An army
/// is drawn up in its order, so that has to be the same for both sides of a match: a kind's own
/// number isn't, where one side's are all below the other's.)
pub fn whole_by<K: Ord>(mix: &[(usize, f64)], by: impl Fn(usize) -> K) -> Mix {
    let mut out: Mix = Vec::new();
    for &(k, w) in mix.iter().filter(|m| m.1 > 0.0) {
        match out.iter_mut().find(|o| o.0 == k) {
            Some(o) => o.1 += w,
            None => out.push((k, w)),
        }
    }
    let sum: f64 = out.iter().map(|o| o.1).sum();
    out.iter_mut().for_each(|o| o.1 /= sum);
    out.sort_by_key(|o| by(o.0));
    out
}

/// So many of each kind as make up a mix (whose shares come to 1) for this much money: whole
/// units of each, and then whichever is furthest short of its share while there's money for it.
pub fn counts(g: &Game, mix: &[(usize, f64)], money: f64) -> Vec<(usize, u32)> {
    let price = |k: usize| worth(g, k).max(1) as f64;
    let want: Vec<(usize, f64)> = mix.iter().map(|&(k, w)| (k, w * money)).collect();
    let mut out: Vec<(usize, u32)> = want.iter().map(|&(k, w)| (k, (w / price(k)) as u32)).collect();
    let mut left = money - out.iter().map(|&(k, n)| n as f64 * price(k)).sum::<f64>();
    loop {
        // (Of two as far short, the dearer; and then the one that comes first in its faction.)
        let short = |i: usize| want[i].1 - out[i].1 as f64 * price(want[i].0);
        let next = (0..out.len()).filter(|&i| price(out[i].0) <= left).max_by(|&a, &b| short(a).total_cmp(&short(b)).then(price(want[a].0).total_cmp(&price(want[b].0))).then(b.cmp(&a)));
        let Some(i) = next else { break };
        out[i].1 += 1;
        left -= price(out[i].0);
        if out.iter().map(|o| o.1).sum::<u32>() > 2 * MOST_UNITS {
            break;
        }
    }
    out.retain(|o| o.1 > 0);
    if out.is_empty()
        && let Some(w) = want.iter().min_by(|a, b| price(a.0).total_cmp(&price(b.0)))
    {
        out.push((w.0, 1));
    }
    out
}

fn units(army: &[(usize, u32)]) -> u32 {
    army.iter().map(|a| a.1).sum()
}

/// An army drawn up in columns, its front at nought and the rest behind it (to the west): those
/// with the shorter reach in front, what can't attack at the back.
fn drawn_up(g: &Game, army: &[(usize, u32)], rng: &mut Rng) -> Vec<(usize, Pos)> {
    let reach = |k: usize| g.combat_kinds[k].attacks.iter().map(|a| a.range).max().unwrap_or(99 * TILE as i64) / (2 * TILE as i64);
    let mut order: Vec<(i64, u64, usize, u32)> = army.iter().map(|&(k, n)| (reach(k), rng.below(1 << 20), k, n)).collect();
    order.sort();
    let mut out = Vec::new();
    let mut back = 0;
    for (_, _, k, n) in order {
        let step = 2 * g.world.kinds[k].radius + 2 * SUB;
        let rows = (14 * TILE / step).clamp(1, n as i32);
        let columns = (n as i32 + rows - 1) / rows;
        for i in 0..n as i32 {
            let (c, r) = (i / rows, i % rows);
            let in_column = if c == columns - 1 { n as i32 - c * rows } else { rows };
            let mut aside = || rng.below(6 * SUB as u64) as i32 - 3 * SUB;
            out.push((k, Pos::new(back - c * step - step / 2 + aside(), (2 * r - in_column + 1) * step / 2 + aside())));
        }
        back -= columns * step + 2 * SUB;
    }
    out
}

/// A practice fight between two mixes, `mine` for the first of these sums of money and `theirs`
/// for the second. `look` says how the two are drawn up and how far apart: another look at the
/// same two mixes is another fight. A side whose whole units come to more than its money has
/// their health cut down to make up for it (by the square of what they're over: a tenth more
/// units is a fifth more strength).
pub fn meeting(g: &Game, me: u8, mine: &[(usize, f64)], theirs: &[(usize, f64)], money: [f64; 2], look: u64) -> Option<Trial> {
    let mut money = money;
    let armies = |money: [f64; 2]| [counts(g, mine, money[0]), counts(g, theirs, money[1])];
    let mut both = armies(money);
    let most = units(&both[0]).max(units(&both[1]));
    if most > MOST_UNITS {
        money = money.map(|m| m * MOST_UNITS as f64 / most as f64);
        both = armies(money);
    }
    if both.iter().any(|a| a.is_empty()) {
        return None;
    }
    let mut rng = Rng::new(look * 7919 + 13);
    let came = [0, 1].map(|i| both[i].iter().map(|&(k, n)| (n * worth(g, k)) as f64).sum::<f64>() / money[i].max(1.0));
    let least = came[0].min(came[1]);
    let front = (7 + rng.below(3) as i32) * TILE;
    let middle = Pos::new(36 * TILE, 24 * TILE);
    let sides = [0, 1].map(|i| {
        let cut = (least / came[i]).powi(2).max(0.4);
        let turn = if i == 0 { 1 } else { -1 };
        let at = |p: Pos| Pos::new(middle.x + turn * (p.x - front), middle.y + turn * p.y);
        Side { units: drawn_up(g, &both[i], &mut rng).into_iter().map(|(kind, p)| SimUnit { kind, pos: at(p), hp: (g.max_hp(kind) as f64 * cut) as i64 }).collect(), buildings: Vec::new() }
    });
    Trial::new(g, me, &sides[0], &sides[1], LONGEST, true, false)
}

/// What a fight says: the share of the enemy's army killed less the share of this side's lost.
pub fn value(p: Prediction) -> f64 {
    p.theirs_lost as f64 / p.theirs.max(1) as f64 - p.mine_lost as f64 / p.mine.max(1) as f64
}

// ---- What the trials say of mixes that haven't been tried ----

/// How much what one mix did says of another (worked out from 32,000 fights of mixes drawn by
/// chance, 144 situations at three sizes, 2026-12-22). What two mixes do goes together: by the
/// share of the same units in both; by the pairs of units in both, which is where two that are
/// only strong together show; and by how much alike they are as wholes.
const BY_UNIT: f64 = 0.11;
const BY_PAIR: f64 = 0.27;
const BY_WHOLE: f64 = 0.35;
const WHOLE_WITHIN: f64 = 4.4;
/// And by the units there are only a few of in both, for what a few do as well as many (one
/// aura's enough): most of it at a twentieth. For one that can't attack that's all there is to it,
/// so it's far more, and what as much of it does as there is counts besides. (Without these a
/// tenth of the army that made the rest twice as strong was taken for a lucky fight. With them,
/// and a tenth of such a unit among what's tried, an aura on a body that can't attack came to
/// 0.06 less than the best there is and not 0.19, a healer to 0.10 and not 0.15, two that are
/// only strong together to 0.16 and not 0.18, and what's as the cards have it to 0.066 and not
/// 0.078: 40 trials for each choice, 2026-12-23.)
const BY_FEW: f64 = 0.02;
const BY_HELP: f64 = 0.7;
const MOST_AT: f64 = 0.05;
/// How far one fight is off by chance, squared.
const CHANCE: f64 = 0.021;
/// What an enemy's army half as big again takes off what a mix is worth; and how much bigger it
/// is from one step to the next.
const STEP: f64 = 0.7;
/// How much less a trial says a step away from the size of the enemy's army it was made at.
const STEP_APART: f64 = 0.055;
const BIGGER: f64 = 1.5;
/// The steps there are: from this side's money to a dozen times as much. A mix that's stronger than
/// this wins clearly, and is tried against the next one up.
const STEPS: std::ops::RangeInclusive<i32> = 0..=6;
const CLEARLY_WON: f64 = 1.0;
/// How much a trial says of another army of the enemy's: this much of any at all, and the rest by
/// how much alike the two are. (Three minutes apart in a match they're two fifths other units,
/// and a trial against the one says four fifths as much of the other.)
const ANY_FOE: f64 = 0.29;
const FOE_WITHIN: f64 = 2.0;
/// And how much less of the same army at another size, a step away.
const SIZE_APART: f64 = 0.016;
/// The most trials that are gone by.
const MOST_TRIED: usize = 110;
/// How much what isn't known of a mix yet counts for it when the next one to try is picked: a step
/// from the best one, and anything else. (Tried from nought to four: with less than two for the
/// rest it settles on something good too soon.)
const HOPE_NEAR: f64 = 0.5;
const HOPE_ELSEWHERE: f64 = 3.0;
/// How much it counts against one when the best is picked; and how much stronger another has to
/// be to take its place.
const DOUBT: f64 = 0.5;
const CLEARER: f64 = 0.03;

/// One trial, and what came of it.
struct Tried {
    mix: Shares,
    /// Which of the enemy's armies it was against (`Search::foes`), at which size.
    foe: usize,
    size: usize,
    step: i32,
    /// What the mix is worth by it, on one scale for every size of the enemy's army.
    worth: f64,
    /// How far that may be off, squared.
    off: f64,
}

/// The share of each of the units to choose from, and what goes by those in how much alike two
/// mixes are: their roots, and how much there is of what a few of each do.
struct Shares {
    of: Vec<f64>,
    roots: Vec<f64>,
    few: Vec<f64>,
}

impl Shares {
    /// `fights` says which of the units can fight by themselves.
    fn new(of: &[f64], fights: &[bool]) -> Shares {
        // (Less of it again as there are fewer of the rest.)
        let few = |s: f64| s / (s + MOST_AT) * (1.0 - s);
        let mut by_few: Vec<f64> = of.iter().zip(fights).map(|(&s, &f)| if f { BY_FEW } else { BY_HELP }.sqrt() * few(s)).collect();
        by_few.extend(of.iter().zip(fights).filter(|f| !*f.1).map(|(&s, _)| BY_HELP.sqrt() * s * (1.0 - s)));
        Shares { of: of.to_vec(), roots: of.iter().map(|s| s.sqrt()).collect(), few: by_few }
    }
}

/// An army of the enemy's that mixes were tried against.
struct Foe {
    mix: Mix,
    roots: Vec<(usize, f64)>,
    /// How much a trial against it says of each of those before it.
    near: Vec<f64>,
}

/// What a fight says of how strong a mix is: evenly spaced, where the shares killed and lost
/// come to an end at all and nothing.
fn strength(v: f64) -> f64 {
    let v = v.clamp(-0.97, 0.97);
    v / (1.0 - v * v).sqrt()
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// How much two mixes go together.
fn alike(a: &Shares, b: &Shares) -> f64 {
    let same = dot(&a.of, &b.of);
    let apart = (2.0 - 2.0 * dot(&a.roots, &b.roots)).max(0.0);
    BY_UNIT * same + BY_PAIR * same * same + BY_WHOLE / (1.0 + apart / WHOLE_WITHIN) + dot(&a.few, &b.few)
}

/// What the trials so far say of any mix against the enemy's army as it's now known: the nearer
/// a trial was to it, in what was tried and against what, the more it counts.
struct Guess<'a> {
    fights: &'a [bool],
    rows: Vec<&'a Tried>,
    /// How much each says of the enemy's army now.
    now: Vec<f64>,
    /// The lower half of the root of how much they say of each other, row by row; and what each
    /// adds to a guess.
    root: Vec<f64>,
    adds: Vec<f64>,
}

impl<'a> Guess<'a> {
    fn new(tried: &'a [Tried], fights: &'a [bool], says: impl Fn(&Tried) -> f64, between: impl Fn(&Tried, &Tried) -> f64) -> Guess<'a> {
        let mut rows: Vec<(f64, usize)> = tried.iter().enumerate().map(|(i, t)| (says(t), i)).collect();
        // (The ones that say the most of the army now, the latest first.)
        rows.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
        rows.truncate(MOST_TRIED);
        let now = rows.iter().map(|r| r.0).collect();
        let rows: Vec<&Tried> = rows.into_iter().map(|r| &tried[r.1]).collect();
        let n = rows.len();
        let at = |i: usize, j: usize| i * (i + 1) / 2 + j;
        let mut root = vec![0.0; n * (n + 1) / 2];
        for i in 0..n {
            for j in 0..=i {
                let (a, b) = (rows[i], rows[j]);
                let mut s = alike(&a.mix, &b.mix) * between(a, b);
                if i == j {
                    s += a.off;
                }
                let (ri, rj) = (at(i, 0), at(j, 0));
                s -= dot(&root[ri..ri + j], &root[rj..rj + j]);
                root[ri + j] = if i == j { s.max(1e-9).sqrt() } else { s / root[at(j, j)] };
            }
        }
        let mut adds: Vec<f64> = Vec::with_capacity(n);
        for i in 0..n {
            let s = rows[i].worth - dot(&root[at(i, 0)..at(i, i)], &adds);
            adds.push(s / root[at(i, i)]);
        }
        for i in (0..n).rev() {
            let mut s = adds[i];
            for j in i + 1..n {
                s -= root[at(j, i)] * adds[j];
            }
            adds[i] = s / root[at(i, i)];
        }
        Guess { fights, rows, now, root, adds }
    }

    /// What each trial says of a mix, by itself.
    fn says(&self, mix: &Shares) -> Vec<f64> {
        self.rows.iter().zip(&self.now).map(|(t, now)| now * alike(mix, &t.mix)).collect()
    }

    /// What a mix is worth.
    fn mean(&self, shares: &[f64]) -> f64 {
        dot(&self.says(&Shares::new(shares, self.fights)), &self.adds)
    }

    /// What a mix is worth and how far that may be off, if the one and `hope` times the other
    /// come to more than `least`. (Most don't, and that's seen long before it's worked out how
    /// far off they may be: with every trial it's gone through, that can only get less.)
    fn above(&self, shares: &[f64], hope: f64, least: Option<f64>) -> Option<(f64, f64)> {
        let mix = Shares::new(shares, self.fights);
        let says = self.says(&mix);
        let mean = dot(&says, &self.adds);
        let least = least.unwrap_or(f64::NEG_INFINITY);
        // (How far off it may be, squared, to be above it.)
        let needed = if hope > 0.0 && mean < least { ((least - mean) / hope).powi(2) } else { 0.0 };
        if hope <= 0.0 && mean <= least {
            return None;
        }
        let mut off = alike(&mix, &mix);
        let mut part: Vec<f64> = Vec::with_capacity(says.len());
        let mut start = 0;
        for (i, s) in says.iter().enumerate() {
            if off <= needed {
                return None;
            }
            let v = (s - dot(&self.root[start..start + i], &part)) / self.root[start + i];
            off -= v * v;
            part.push(v);
            start += i + 1;
        }
        let off = off.max(0.0).sqrt();
        (mean + hope * off > least).then_some((mean, off))
    }
}

// ---- The search ----

/// What's asked of the search on a round, by the units it chooses from (`Search::kinds`).
pub struct Wanted {
    /// The enemy's army, by worth, as far as it's known or reckoned; and what it's worth in all.
    pub enemy: Mix,
    pub size: f64,
    /// Which units may be chosen at all, and which can be made as things stand.
    pub can: Vec<bool>,
    /// What's made of others besides, whatever's chosen, as a mix: a person's own.
    pub others: Option<Vec<f64>>,
    pub ready: Vec<bool>,
    /// And which could with what's on its way.
    pub coming: Vec<bool>,
    /// What's still to be built for each, and what every kind of building costs.
    pub missing: Vec<Vec<usize>>,
    pub prices: Vec<f64>,
    /// What there'll be to spend on the army and on what it needs, for as long as a building
    /// ought to have paid for itself in.
    pub to_spend: f64,
    /// Where each is made (which kind of building), and how much of it by worth one place there
    /// turns out a tick; how many places a building of each kind has, and how many there are of
    /// each kind, with those going up. (With none given, places don't matter.)
    pub made_at: Vec<(usize, f64)>,
    pub slots: Vec<f64>,
    pub places: Vec<f64>,
    /// How many of them are up; and what there'll be a tick to spend over the next while, with
    /// what's in the bank.
    pub up: Vec<f64>,
    pub soon: f64,
    /// What there'll be a tick to spend on the army.
    pub a_tick: f64,
    /// How far it's supply that's short and not money, from 0 to 1; and the supply of the
    /// enemy's army for its worth.
    pub by_supply: f64,
    pub their_supply: f64,
}

pub struct Search {
    research: std::collections::BTreeMap<String, u32>,
    pub said: std::cell::Cell<Option<String>>,
    me: u8,
    /// Every unit to choose from; what each is worth; whether it can fight by itself; and its
    /// supply for its worth.
    pub kinds: Vec<usize>,
    price: Vec<f64>,
    fights: Vec<bool>,
    supply: Vec<f64>,
    foes: Vec<Foe>,
    tried: Vec<Tried>,
    /// Trials on their way: what was tried, how big a step the enemy's army was, and the answer.
    asked: Vec<(Tried, Answer)>,
    /// How many have been asked for.
    pub looks: u64,
    /// The best mix there is, whatever it takes; and the best to make next with what's up.
    pub best: Option<Vec<f64>>,
    pub next: Option<Vec<f64>>,
    /// How strong the best that could be made with what's up or on its way is (if anything
    /// could), and the best of all.
    pub worths: (Option<f64>, f64),
    /// For how many rounds each has been in the best.
    stayed: Vec<u32>,
    /// What each of the units that fight is worth beside the army to make next, the best first:
    /// 1 if money spent on it does as much as on more of the same, and 0 if it does nothing.
    pub beside: Vec<(usize, f64)>,
}

/// For how many rounds a unit has to have been in the best army before what it needs is put up.
const STAYS: u32 = 8;

/// The three sizes trials are made at.
pub const SIZES: [f64; 3] = [1200.0, 2400.0, 4000.0];

pub fn size_of(worth: f64) -> usize {
    if worth >= 3200.0 { 2 } else if worth >= 1800.0 { 1 } else { 0 }
}

/// Part of one mix and the rest of another.
fn blend(a: &[f64], b: &[f64], of_b: f64) -> Vec<f64> {
    a.iter().zip(b).map(|(x, y)| x * (1.0 - of_b) + y * of_b).collect()
}

fn made_whole(mut a: Vec<f64>) -> Option<Vec<f64>> {
    let sum: f64 = a.iter().sum();
    if sum <= 1e-9 {
        return None;
    }
    a.iter_mut().for_each(|x| *x /= sum);
    Some(a)
}

impl Search {
    pub fn new(g: &Game, me: u8, kinds: Vec<usize>) -> Search {
        let price: Vec<f64> = kinds.iter().map(|&k| worth(g, k).max(1) as f64).collect();
        let supply = kinds.iter().zip(&price).map(|(&k, p)| g.units[k].supply2.max(1) as f64 / p).collect();
        let fights = kinds.iter().map(|&k| crate::intel::fights(g, k)).collect();
        Search { research: Default::default(), said: Default::default(), me, kinds, price, fights, supply, foes: Vec::new(), tried: Vec::new(), asked: Vec::new(), looks: 0, best: None, next: None, worths: (None, 0.0), stayed: Vec::new(), beside: Vec::new() }
    }

    /// The enemy before anything's been seen of it: an army of everything this side's own deck
    /// fights with, as much of each.
    pub fn stand_in(&self, lacks: &[u32]) -> Mix {
        let fights = || (0..self.kinds.len()).filter(|&i| self.fights[i]);
        let least = fights().map(|i| lacks[i]).min().unwrap_or(0);
        whole_by(&fights().filter(|&i| !crate::flag('n') || lacks[i] == least).map(|i| (self.kinds[i], 1.0)).collect::<Vec<_>>(), |k| k)
    }

    /// Whether a unit's been in the best army for long enough to put up what it needs.
    pub fn steady(&self, i: usize) -> bool {
        self.stayed.get(i).is_some_and(|&n| n >= STAYS)
    }

    /// How many times as good as an army of what could be made with what's up or on its way the
    /// best of all is: 2 for twice as much of the one as good as the other, and 1 for as good.
    /// Nothing, where there's nothing that could be made.
    pub fn times_better(&self) -> Option<f64> {
        self.worths.0.map(|w| 1.0 + (self.worths.1 - w) / times_as_much(2.0))
    }

    /// How many trials' answers are in.
    pub fn known(&self) -> usize {
        self.tried.len()
    }

    fn foe(&mut self, enemy: &Mix) -> usize {
        // (One that's as good as one there's been is that one.)
        let roots: Vec<(usize, f64)> = enemy.iter().map(|&(k, w)| (k, w.sqrt())).collect();
        let near = (0..self.foes.len()).rev().find(|&i| foes_apart(&self.foes[i].roots, &roots) < 0.005);
        near.unwrap_or_else(|| {
            let near = self.foes.iter().map(|f| ANY_FOE + (1.0 - ANY_FOE) / (1.0 + foes_apart(&f.roots, &roots) / FOE_WITHIN)).collect();
            self.foes.push(Foe { mix: enemy.clone(), roots, near });
            self.foes.len() - 1
        })
    }

    /// Takes the answers to what was asked for on the round before.
    fn take_answers(&mut self) {
        for (mut t, answer) in std::mem::take(&mut self.asked) {
            let v = value(answer.take());
            t.worth = strength(v) + STEP * t.step as f64;
            // (Won or lost outright, it may be better, or worse, by any amount.)
            let sure = 1.0 - (0.7 * v).powi(2);
            t.off = CHANCE / (sure * sure * sure);
            self.tried.push(t);
        }
    }

    /// One round: takes the answers to the last round's trials, makes up its mind, and asks for
    /// so many more.
    pub fn round(&mut self, g: &Game, w: &Wanted, trials: usize) {
        self.take_answers();
        let research = &g.player(self.me).research;
        if crate::flag('r') && self.research != *research {
            // (What the units were like without it says little of what they're like now.)
            self.research = research.clone();
            self.tried.clear();
        }
        let foe = self.foe(&w.enemy);
        let size = size_of(w.size);
        let near = |a: usize, b: usize| if a == b { 1.0 } else { self.foes[a.max(b)].near[a.min(b)] };
        let sized = |a: usize, b: usize| 1.0 / (1.0 + SIZE_APART * (a.abs_diff(b) as f64).powi(2));
        let stepped = |a: i32, b: i32| 1.0 / (1.0 + STEP_APART * ((a - b) as f64).powi(2));
        // (Against how much of an army of the enemy's the best one has to be tried by now.)
        let step_for = |mean: f64| STEPS.clone().find(|&s| mean - STEP * s as f64 <= CLEARLY_WON).unwrap_or(*STEPS.end());
        let here = step_for(self.worths.1);
        let guess = Guess::new(&self.tried, &self.fights, |t| near(t.foe, foe) * sized(t.size, size) * stepped(t.step, here), |a, b| near(a.foe, b.foe) * sized(a.size, b.size) * stepped(a.step, b.step));
        // Every mix that might be tried or chosen: those near the best there is, every pair, and
        // the likeliest of those that were.
        let all = &w.can;
        let ready: Vec<bool> = w.can.iter().zip(&w.ready).map(|(a, b)| *a && *b).collect();
        let mut best = self.settle(&guess, w, all, false, self.best.as_deref());
        let margin = if crate::flag('h') { 0.1 } else if crate::flag('H') { 0.2 } else { 0.0 };
        if margin > 0.0 {
            // (What needs something put up has to be clearly better than all that doesn't.)
            let coming: Vec<bool> = w.can.iter().zip(&w.coming).map(|(a, b)| *a && *b).collect();
            let worth = |x: &[f64]| guess.above(x, -DOUBT, None).map_or(-99.0, |(mean, off)| mean - DOUBT * off + self.counts_for(w, x, false));
            if coming.iter().any(|c| *c)
                && best.as_ref().is_some_and(|b| b.iter().zip(&coming).any(|(s, c)| *s > 0.0 && !*c))
                && let Some(soon) = self.settle(&guess, w, &coming, false, None)
                && best.as_ref().is_some_and(|b| worth(b) < worth(&soon) + margin)
            {
                best = Some(soon);
            }
        }
        let next = if ready.iter().any(|r| *r) { self.settle(&guess, w, &ready, true, self.next.as_deref()) } else { None };
        // What to try next.
        let mut wants: Vec<Vec<f64>> = Vec::new();
        for i in 0..trials {
            let turn = self.looks + i as u64;
            // (Half of them for what to make next, where that's another question.)
            let for_next = turn % 2 == 1 && next.is_some() && ready != *all;
            let elsewhere = turn / 2 % 8 >= 2;
            let hope = if elsewhere { HOPE_ELSEWHERE } else { HOPE_NEAR };
            let (from, of) = if for_next { (&next, &ready) } else { (&best, all) };
            let mut top: Option<(f64, Vec<f64>)> = None;
            for x in self.to_try(w, of, from.as_deref(), elsewhere) {
                let extra = self.counts_for(w, &x, for_next);
                let Some((mean, off)) = guess.above(&x, hope, top.as_ref().map(|b| b.0 - extra)) else { continue };
                if !wants.contains(&x) {
                    top = Some((mean + hope * off + extra, x));
                }
            }
            wants.extend(top.map(|t| t.1));
        }
        let coming: Vec<bool> = w.can.iter().zip(&w.coming).map(|(a, b)| *a && *b).collect();
        let soon = if coming.iter().any(|c| *c) { self.settle(&guess, w, &coming, false, None) } else { None };
        let worths = (soon.as_ref().map(|x| guess.mean(x)), best.as_ref().map_or(0.0, |x| guess.mean(x)));
        let mut beside: Vec<(usize, f64)> = Vec::new();
        if let Some(base) = next.as_ref().or(best.as_ref()) {
            // (Three tenths of it are that unit. An army of seven tenths as much without them
            // would be so much weaker.)
            let (without, all) = (times_as_much(1.0 / 0.7), guess.mean(base));
            for k in (0..self.kinds.len()).filter(|&k| w.can[k] && self.fights[k]) {
                let mut x: Vec<f64> = base.iter().map(|s| s * 0.7).collect();
                x[k] += 0.3;
                let for_its_supply = 1.0 - w.by_supply + w.by_supply * dot(base, &self.supply) / self.supply[k];
                beside.push((k, (1.0 + (guess.mean(&x) - all) / without).max(0.0) * for_its_supply));
            }
            beside.sort_by(|a, b| b.1.total_cmp(&a.1).then(self.price[b.0].total_cmp(&self.price[a.0])).then(a.0.cmp(&b.0)));
        }
        if std::env::var("PLAN5").is_ok() {
            let name = |x: &[f64]| x.iter().zip(&self.kinds).filter(|s| *s.0 > 0.005).map(|(s, &k)| format!("{}{:.0}", g.world.kinds[k].id, s * 100.0)).collect::<Vec<_>>().join("+");
            let of = |x: &[f64], next: bool| guess.above(x, 0.0, Some(-99.0)).map_or(String::new(), |(m, off)| format!("{} {m:.2}~{off:.2}{:+.2}", name(x), self.counts_for(w, x, next)));
            let n = self.kinds.len();
            let one = |i: usize| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect::<Vec<f64>>();
            let mut said = format!("best {} | next {} | size {:.0} step {here} foe {} | ", best.as_ref().map_or(String::new(), |b| of(b, false)), next.as_ref().map_or(String::new(), |b| of(b, true)), w.size, w.enemy.iter().map(|&(k, s)| format!("{}{:.0}", g.world.kinds[k].id, s * 100.0)).collect::<Vec<_>>().join("+"));
            for i in (0..n).filter(|&i| w.can[i]) {
                said += &format!("{}, ", of(&one(i), false));
            }
            if let Some(b) = &best {
                for i in (0..n).filter(|&i| b[i] > 0.0 && b[i] < 1.0) {
                    let without = made_whole(b.iter().enumerate().map(|(j, s)| if i == j { 0.0 } else { *s }).collect()).unwrap();
                    said += &format!("without {}: {}, ", g.world.kinds[self.kinds[i]].id, of(&without, false));
                }
            }
            self.said.set(Some(said));
        }
        drop(guess);
        (self.best, self.next, self.worths) = (best, next, worths);
        self.stayed.resize(self.kinds.len(), 0);
        for (i, n) in self.stayed.iter_mut().enumerate() {
            *n = if self.best.as_ref().is_some_and(|b| b[i] > 0.0) { *n + 1 } else { 0 };
        }
        self.beside = beside.into_iter().map(|(k, v)| (self.kinds[k], v)).collect();
        // (Half of what the enemy has more is taken off this side's, so that no fight's too big.)
        let half = (0..here).fold(1.0f64, |x, _| x * BIGGER).sqrt();
        for shares in wants {
            let mine: Mix = self.kinds.iter().zip(&shares).filter(|k| *k.1 > 0.0).map(|(&k, &s)| (k, s)).collect();
            let trial = meeting(g, self.me, &mine, &self.foes[foe].mix, [SIZES[size] / half, SIZES[size] * half], self.looks).map(|t| t.knowing(&self.research));
            self.looks += 1;
            self.asked.push((Tried { mix: Shares::new(&shares, &self.fights), foe, size, step: here, worth: 0.0, off: 0.0 }, ask("a mix", trial)));
        }
        // What's past saying anything goes.
        if self.tried.len() > 3 * MOST_TRIED {
            self.tried.drain(..MOST_TRIED);
            let first = self.tried.iter().chain(self.asked.iter().map(|a| &a.0)).map(|t| t.foe).min().unwrap_or(0);
            self.foes.drain(..first);
            self.foes.iter_mut().for_each(|f| drop(f.near.drain(..first.min(f.near.len()))));
            self.tried.iter_mut().chain(self.asked.iter_mut().map(|a| &mut a.0)).for_each(|t| t.foe -= first);
        }
    }

    /// The best mix by what's known, and no other than `had` for less than it's worth changing.
    fn settle(&self, guess: &Guess, w: &Wanted, of: &[bool], next: bool, had: Option<&[f64]>) -> Option<Vec<f64>> {
        // (No more than `least`, and it isn't worked out how far it may be off.)
        let sure = |x: &[f64], least: Option<f64>| {
            let extra = self.counts_for(w, x, next);
            guess.above(x, -DOUBT, least.map(|l| l - extra)).map(|(mean, off)| mean - DOUBT * off + extra)
        };
        let mut top: Option<(f64, Vec<f64>)> = None;
        let had = had.filter(|h| self.allowed(w, of, h));
        let tried: Vec<Vec<f64>> = self.tried.iter().rev().take(2 * MOST_TRIED).map(|t| t.mix.of.clone()).filter(|x| self.allowed(w, of, x)).collect();
        for x in if tried.is_empty() { self.to_try(w, of, had, true) } else { tried } {
            if let Some(v) = sure(&x, top.as_ref().map(|b| b.0)) {
                top = Some((v, x));
            }
        }
        if let Some(had) = had
            && top.as_ref().is_none_or(|t| sure(had, Some(t.0 - CLEARER)).is_some())
        {
            return Some(had.to_vec());
        }
        top.map(|t| t.1)
    }

    /// What a mix gets for what it takes, beside what its fights say: more of it for the same
    /// supply where that's short, and less of it where there are buildings to be paid for first,
    /// or more places to make it in than there are. `next` is for what's to be made with what's up.
    fn counts_for(&self, w: &Wanted, x: &[f64], next: bool) -> f64 {
        let mut much = 1.0 - w.by_supply + w.by_supply * w.their_supply / dot(x, &self.supply).max(1e-9);
        let mut needs: Vec<usize> = Vec::new();
        for (m, _) in w.missing.iter().zip(x).filter(|m| *m.1 > 0.02) {
            for &b in m {
                if !needs.contains(&b) {
                    needs.push(b);
                }
            }
        }
        // (How many places of each kind it takes to spend all there is a tick on it.)
        let mut takes: Vec<(usize, f64)> = Vec::new();
        if !w.places.is_empty() {
            for (&(b, turns_out), s) in w.made_at.iter().zip(x).filter(|a| *a.1 > 0.0) {
                match takes.iter_mut().find(|t| t.0 == b) {
                    Some(t) => t.1 += s / turns_out,
                    None => takes.push((b, s / turns_out)),
                }
            }
        }
        let more = |b: usize| takes.iter().find(|t| t.0 == b).map_or(0.0, |t| (t.1 * w.a_tick - w.places[b]).max(0.0) / w.slots[b].max(1.0));
        let cost: f64 = needs.iter().map(|&b| w.prices[b] * more(b).max(1.0)).sum::<f64>() + takes.iter().filter(|t| !needs.contains(&t.0)).map(|t| w.prices[t.0] * more(t.0)).sum::<f64>();
        much *= (1.0 - cost / w.to_spend.max(1.0)).max(0.2);
        // (What's to be made next is made in the places that are up. What they can't spend on it
        // goes on something else, and that's taken to do half as much. Without this two fifths
        // of what was made was other than the plan's, and with it a third.)
        if next && !w.places.is_empty() {
            let can = takes.iter().map(|&(b, t)| w.up[b].max(0.5) / (t * w.soon)).fold(1.0, f64::min);
            much *= (1.0 + can) / 2.0;
        }
        times_as_much(much)
    }

    /// Whether a mix is all of these units (and what others make besides), and not only of what
    /// can't fight by itself.
    fn allowed(&self, w: &Wanted, of: &[bool], x: &[f64]) -> bool {
        x.iter().enumerate().all(|(i, s)| *s == 0.0 || of[i] || w.others.as_ref().is_some_and(|o| o[i] > 0.0)) && x.iter().zip(&self.fights).any(|(s, f)| *f && *s > 0.0)
    }

    /// Mixes to choose from or to try, of these units (and what others make besides).
    fn to_try(&self, w: &Wanted, of: &[bool], from: Option<&[f64]>, elsewhere: bool) -> Vec<Vec<f64>> {
        let n = self.kinds.len();
        let mut can: Vec<Vec<f64>> = (0..n).filter(|&i| of[i]).map(|i| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect()).collect();
        can.extend(w.others.iter().cloned());
        let from = from.filter(|f| self.allowed(w, of, f));
        // (Of one that can't attack a tenth is tried too. Of the rest it was no better for it.)
        let helps = |x: &[f64]| !x.iter().zip(&self.fights).any(|(s, f)| *f && *s > 0.0);
        let mut out: Vec<Vec<f64>> = Vec::new();
        if let Some(from) = from {
            out.push(from.to_vec());
            for one in &can {
                for share in [0.2, 0.4] {
                    out.push(blend(from, one, share));
                }
                if helps(one) {
                    out.push(blend(from, one, 0.1));
                }
                if one.iter().zip(from).any(|(o, f)| *o > 0.0 && *f > 0.0) {
                    // (Without it, with half of it, and with twice as much.)
                    for times in [0.0, 0.5, 2.0] {
                        out.extend(made_whole(one.iter().zip(from).map(|(o, f)| if *o > 0.0 { f * times } else { *f }).collect()));
                    }
                }
            }
        }
        if from.is_none() || elsewhere {
            out.extend(can.iter().cloned());
            for (i, a) in can.iter().enumerate() {
                for b in &can[i + 1..] {
                    for share in [0.5, 0.25, 0.75] {
                        out.push(blend(a, b, share));
                    }
                    if helps(a) || helps(b) {
                        out.push(blend(a, b, if helps(a) { 0.9 } else { 0.1 }));
                    }
                }
            }
            // (The mixes that were tried, of more than two.)
            for t in self.tried.iter().rev().take(MOST_TRIED) {
                if t.mix.of.iter().filter(|s| **s > 0.0).count() > 2 && !out.contains(&t.mix.of) {
                    out.push(t.mix.of.clone());
                }
            }
        }
        out.retain(|x| self.allowed(w, of, x));
        out
    }
}

/// How different two armies are: from 0 to 2.
fn foes_apart(a: &[(usize, f64)], b: &[(usize, f64)]) -> f64 {
    let same: f64 = a.iter().map(|&(k, x)| b.iter().find(|o| o.0 == k).map_or(0.0, |o| x * o.1)).sum();
    (2.0 - 2.0 * same).max(0.0)
}

/// What having so many times as much of an army adds to what it's worth: `STEP` for half as much
/// again. (Its logarithm, worked out so that every machine gets the same.)
fn times_as_much(times: f64) -> f64 {
    let z = (times - 1.0) / (times + 1.0);
    let z2 = z * z;
    STEP / 0.405_465 * 2.0 * z * (1.0 + z2 * (1.0 / 3.0 + z2 * (0.2 + z2 / 7.0)))
}
