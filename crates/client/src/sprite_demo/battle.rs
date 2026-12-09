//! The battle (`--sprites`): the sprite test's units on two sides, so that every animation
//! shows where it would in play. Henry, 2026-12-06: "we should set the demo up to make every
//! animation show up in a realistic way (attack something, mine something, etc)".
//!
//! Asked how, Henry picked a red side that fights back ("Red team that fights back"), a
//! crystal outcrop to mine, drawn with nb-pixel, one tile like the sim's matter patches ("32x32,
//! one square, like in the simulation"), and the scout's spear thrust and the Dinosaur's attack
//! "In as they are". So the blue Megabeast digs at a patch while blue scouts gather at the
//! others; red scouts come off the plateau and red Dinosaurs from the west, jumping its
//! cliffs. The Megabeast flares its crest when it sees them, lobs crystals at them, gores
//! those that reach it, and they wear it down until it dies. A round ends when either side
//! is gone; then everyone comes back and it starts again.
//!
//! The fighting is the demo's own, like its jumps: the sim moves the units and the demo
//! decides who attacks whom. The numbers are Claude's, set so a round shows everything.
//!
//! The blue side's hero is the Megabeast or the 2x2 beetle: Tab swaps one for the other
//! (Henry: "make it easy for me to switch between the megabeast and the beetle in the demo"),
//! and `autorts --sprites --beetle` starts with the beetle. It mines the Megabeast's patch,
//! raking at it with its front legs (Henry: "do the jump and the work"). At the first sight of
//! the red side its horn glows (its special), then it takes off and fights from the air, firing
//! its horn and jabbing. Every other round, once
//! it's lost half its health, it comes down and fights on the ground, and dies there; in the
//! rounds between, it dies in the air. So two rounds show all it does.
//!
//! The 1x1 beetle (`autorts --sprites --beetle1`) is a hero the same way. Henry: "Yes, export it".
//! It mines with its scoop, its antennae and stick glow at the first sight of the red side, and
//! it takes off and fights from the air with its slingshot and stick, coming down every other
//! round as the 2x2 does. Its stone flies straight, like the 2x2's horn.
//!
//! Tab's last battle, the pair (`autorts --sprites --pair`), has the Megabeast and the beetle
//! side by side, guarding, while frogs (the red scouts) come at them in three waves: off the
//! plateau, then round it from the west. Henry: "can you get me a gif of a megabeast and a
//! beetle fighting frogs side my side, and the beetles takes off a flies back a bit after ~10s
//! and then lands after ~10 more seconds?" So here the beetle keeps to the ground until
//! `PAIR_TAKES_OFF`, takes off, flies back a little way from the fight and fights from the
//! air, and comes down where it is at `PAIR_LANDS`.

use super::*;

/// The sides: the player's, and the one it fights, drawn with its team band in red.
pub(super) const BLUE: u8 = 1;
pub(super) const RED: u8 = 2;

/// The sprite demo's map with a line of matter patches (`M`) on the east side, where the
/// blue side mines. As in the sim, each patch is a tile nothing walks on.
const BATTLE_MAP: &str = "\
....................................
....................................
....................................
....................................
............##########...........M..
............#''''''''#..............
............#''''''''#...........M..
............#''''''''#..............
............#'''///''#...........M..
............#'''///''#..............
............####///###..........M...
................///.................
.............................~~~~...
.............................~~~~...
";

/// What a unit does when it has nothing to fight, or instead of fighting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Job {
    /// Stands, and fights what comes in sight.
    Guard,
    /// Mines a patch (an index into the patches): walks to its spot beside it and works.
    /// A worker (a scout) keeps working whatever comes; the Megabeast leaves off to fight.
    Mine(usize),
    /// Goes for the enemy, wherever it is: the red side.
    Hunt,
    /// The player's move: walks there, ignoring enemies, then guards.
    Move,
    /// The player's order to attack one enemy.
    Attack(u32),
}

/// Who starts where: sprite, side, tile, and job. The first is the blue side's hero, the
/// Megabeast or the beetle, which mine the same patch.
const ROSTER: [(&str, u8, i32, i32, Job); 10] = [
    ("megabeast", BLUE, 27, 8, Job::Mine(3)),
    ("scout", BLUE, 30, 3, Job::Mine(0)),
    ("scout", BLUE, 30, 5, Job::Mine(1)),
    ("scout", BLUE, 30, 7, Job::Mine(2)),
    ("scout", RED, 15, 5, Job::Hunt),
    ("scout", RED, 17, 5, Job::Hunt),
    ("scout", RED, 15, 7, Job::Hunt),
    ("scout", RED, 19, 6, Job::Hunt),
    ("dinosaur", RED, 14, 6, Job::Hunt),
    ("dinosaur", RED, 14, 8, Job::Hunt),
];

/// Where the 1x1 beetle starts as the hero, in place of the Megabeast's tile: two tiles from its
/// patch. It walks at its stride, a little under a tile a second, so from the Megabeast's tile it
/// was still on its way when the red side came into sight, and never worked (Claude's choice).
const BEETLE1_START: (i32, i32) = (30, 10);

/// The battles Tab goes through: with the Megabeast for the blue side's hero, with the 2x2
/// beetle, with the 1x1 beetle, and the pair (`PAIR`).
pub(super) const HEROES: [&str; 4] = ["megabeast", "beetle2", "beetle1", "pair"];

/// The pair: the Megabeast and the beetle side by side, guarding, four tiles apart, and
/// waves of frogs, with the ticks each waits before it sets off. Four wait on the plateau's
/// east side and reach the pair first; five start in the north-west and south-west corners;
/// and two waves of five start at the west edge, out of the GIF's view, the second a few
/// seconds after the first, so they come round the plateau as the beetle lands. *Claude's
/// numbers*, set so the frogs keep coming for half a minute and the pair outlasts them.
const PAIR: [(&str, u8, i32, i32, Job, u32); 21] = [
    ("megabeast", BLUE, 25, 5, Job::Guard, 0),
    ("beetle2", BLUE, 25, 9, Job::Guard, 0),
    ("scout", RED, 19, 5, Job::Hunt, TICKS_PER_SECOND),
    ("scout", RED, 20, 6, Job::Hunt, TICKS_PER_SECOND),
    ("scout", RED, 19, 7, Job::Hunt, TICKS_PER_SECOND),
    ("scout", RED, 20, 8, Job::Hunt, TICKS_PER_SECOND),
    ("scout", RED, 9, 1, Job::Hunt, TICKS_PER_SECOND),
    ("scout", RED, 10, 2, Job::Hunt, TICKS_PER_SECOND),
    ("scout", RED, 9, 12, Job::Hunt, TICKS_PER_SECOND),
    ("scout", RED, 10, 13, Job::Hunt, TICKS_PER_SECOND),
    ("scout", RED, 11, 12, Job::Hunt, TICKS_PER_SECOND),
    ("scout", RED, 1, 5, Job::Hunt, TICKS_PER_SECOND),
    ("scout", RED, 2, 7, Job::Hunt, TICKS_PER_SECOND),
    ("scout", RED, 1, 9, Job::Hunt, TICKS_PER_SECOND),
    ("scout", RED, 3, 11, Job::Hunt, TICKS_PER_SECOND),
    ("scout", RED, 2, 3, Job::Hunt, TICKS_PER_SECOND),
    ("scout", RED, 0, 4, Job::Hunt, 7 * TICKS_PER_SECOND),
    ("scout", RED, 0, 6, Job::Hunt, 7 * TICKS_PER_SECOND),
    ("scout", RED, 0, 8, Job::Hunt, 7 * TICKS_PER_SECOND),
    ("scout", RED, 0, 10, Job::Hunt, 7 * TICKS_PER_SECOND),
    ("scout", RED, 1, 12, Job::Hunt, 7 * TICKS_PER_SECOND),
];

/// In the pair: ticks into the round when the beetle takes off, when it lands, and how far
/// back (east, away from the frogs) it flies once it's up.
const PAIR_TAKES_OFF: u32 = 10 * TICKS_PER_SECOND;
const PAIR_LANDS: u32 = 20 * TICKS_PER_SECOND;
const PAIR_BACK: f32 = 3.0 * C;

/// Ticks before the red side sets off, so a round opens on the blue side mining.
const RED_WAITS: u32 = 3 * TICKS_PER_SECOND;
/// Ticks a decided round goes on before everyone comes back, so the last death plays out.
const ROUND_ENDS: u32 = 4 * TICKS_PER_SECOND;
/// Ticks a body lies before it's gone.
pub(super) const BODY_LIES: u32 = 3 * TICKS_PER_SECOND;
/// Ticks between sending a unit after a moving target.
const RESEND: u32 = 12;
/// No strike frame: the attack lands with its projectile instead.
const ON_LANDING: usize = usize::MAX;

/// An attack: the act that makes it, how far it reaches between the two units' edges, what
/// it takes off, how long until the next, and the frame where it lands.
#[derive(Clone, Copy, Debug)]
struct Weapon {
    act: Act,
    reach: f32,
    damage: i32,
    cooldown: u32,
    strike: usize,
}

/// A kind of unit in a fight.
struct Stats {
    hp: i32,
    /// How far it sees enemies, between centres.
    sight: f32,
    /// Its attacks, the shortest first: it uses the first that reaches.
    weapons: &'static [Weapon],
    /// Whether it flares its special at the first enemy it sees: the Megabeast's crest, the
    /// 2x2 beetle's horn, the 1x1's antennae and stick.
    cries: bool,
    /// Whether it takes off after that, to fight from the air: the beetles.
    flies: bool,
}

fn stats(name: &str) -> Stats {
    match name {
        // Its gore, then its crystal shot, which lands with the crystal (`Shot`).
        "megabeast" => Stats {
            hp: 370,
            sight: 240.0,
            weapons: &[
                Weapon { act: Act::Melee, reach: 8.0, damage: 60, cooldown: 30, strike: 4 },
                Weapon { act: Act::Ranged, reach: 190.0, damage: SHOT_DAMAGE, cooldown: 50, strike: ON_LANDING },
            ],
            cries: true,
            flies: false,
        },
        // Its horn jab, then its horn shot, which lands with the horn; the same in the air.
        "beetle2" => Stats {
            hp: 300,
            sight: 240.0,
            weapons: &[
                Weapon { act: Act::Melee, reach: 8.0, damage: 40, cooldown: 26, strike: 4 },
                Weapon { act: Act::Ranged, reach: 170.0, damage: SHOT_DAMAGE, cooldown: 40, strike: ON_LANDING },
            ],
            cries: true,
            flies: true,
        },
        // Its stick hit, which lands as the stick comes down (frame 4, Claude's read of its
        // frames), then its slingshot, which lands with the stone; the same in the air. A
        // little weaker than the 2x2 (Claude's numbers).
        "beetle1" => Stats {
            hp: 260,
            sight: 230.0,
            weapons: &[
                Weapon { act: Act::Melee, reach: 6.0, damage: 30, cooldown: 24, strike: 4 },
                Weapon { act: Act::Ranged, reach: 160.0, damage: SHOT_DAMAGE, cooldown: 36, strike: ON_LANDING },
            ],
            cries: true,
            flies: true,
        },
        // Its bolt, drawn into its attack: it lands as the bolt would.
        "dinosaur" => Stats {
            hp: 160,
            sight: 220.0,
            weapons: &[Weapon { act: Act::Ranged, reach: 140.0, damage: 16, cooldown: 40, strike: 5 }],
            cries: false,
            flies: false,
        },
        // Its spear thrust.
        _ => Stats {
            hp: 50,
            sight: 180.0,
            weapons: &[Weapon { act: Act::Melee, reach: 6.0, damage: 6, cooldown: 20, strike: 4 }],
            cries: false,
            flies: false,
        },
    }
}

/// One unit's part in the fight.
#[derive(Clone, Debug)]
pub(super) struct Fighter {
    pub hp: i32,
    pub max: i32,
    /// Ticks until it can attack again.
    cooldown: u32,
    /// Ticks into the round before it sets off.
    from: u32,
    /// The enemy it's after.
    pub target: Option<u32>,
    pub job: Job,
    /// Where it was last sent after its target, and ticks until it may be sent again.
    sent: Option<(f32, f32)>,
    wait: u32,
    /// Whether it has flared its special at the enemies in sight.
    cried: bool,
    /// A flier's take-off and landing this round, once it has made them (or the player has
    /// told it to fly).
    pub flew: bool,
    pub landed: bool,
}

/// The round.
#[derive(Clone, Debug)]
pub(super) struct Battle {
    /// The matter patches, in tiles, in the map's order.
    pub patches: Vec<(i32, i32)>,
    /// Ticks into the round, and since it was decided, once it is.
    t: u32,
    over: Option<u32>,
    /// The blue side's hero, or "pair" (`HEROES`), and how many rounds have gone before this
    /// one.
    pub hero: &'static str,
    pub round: u32,
}

/// The facing that looks along `v`.
fn octant(v: (f32, f32)) -> usize {
    (v.0.atan2(v.1).to_degrees().rem_euclid(360.0) / 45.0).round() as usize % 8
}

impl SpriteDemo {
    /// The battle: the demo's units on two sides, mining and fighting, a round at a time, the
    /// Megabeast the blue side's hero.
    pub fn battle() -> SpriteDemo {
        SpriteDemo::battle_of(HEROES[0], 0)
    }

    /// The battle with a hero, or the pair (`HEROES`), after some rounds.
    pub fn battle_of(hero: &str, round: u32) -> SpriteDemo {
        let hero = HEROES.into_iter().find(|&h| h == hero).unwrap_or(HEROES[0]);
        let pair = hero == "pair";
        let roster: Vec<(&str, u8, i32, i32, Job, u32)> = if pair {
            PAIR.to_vec()
        } else {
            let from = |side| if side == RED { RED_WAITS } else { 0 };
            ROSTER
                .iter()
                .enumerate()
                .map(|(n, &(name, side, x, y, job))| match n {
                    0 if hero == "beetle1" => (hero, side, BEETLE1_START.0, BEETLE1_START.1, job, from(side)),
                    0 => (hero, side, x, y, job, from(side)),
                    _ => (name, side, x, y, job, from(side)),
                })
                .collect()
        };
        let mut d = SpriteDemo::new(false);
        let map = Map::parse(BATTLE_MAP).expect("the battle's map");
        let mut patches = Vec::new();
        for y in 0..map.height() {
            for x in 0..map.width() {
                if map.tile(x, y) == Tile::Matter {
                    patches.push((x as i32, y as i32));
                }
            }
        }
        let mut world = World::new(map, d.world.kinds.clone());
        let (mut looks, mut fighters) = (Vec::new(), Vec::new());
        for (name, side, tx, ty, job, from) in roster {
            let k = world.kind_index(name).expect("a test unit");
            let pos = Pos::tile_center(tx, ty);
            world.spawn(k, side, pos);
            // The blue side faces east, toward its patches; the red side west, as it waits.
            let f = if side == BLUE { 2 } else { 6 };
            looks.push(Look::new(f, PACE.strides(&d.sprites.units[k]), STAND_AFTER, px(pos)));
            let st = stats(name);
            fighters.push(Fighter { hp: st.hp, max: st.hp, cooldown: 0, from, target: None, job, sent: None, wait: 0, cried: false, flew: false, landed: false });
        }
        d.hops = world.layers.iter().map(|l| jumps::hops(&world.map, l)).collect();
        d.trips = vec![None; world.units.len()];
        d.circuits = vec![None; world.units.len()];
        (d.world, d.looks, d.fighters) = (world, looks, fighters);
        d.battle = Some(Battle { patches, t: 0, over: None, hero, round });
        d
    }

    /// The battle starts over with the next hero, or the pair (`Tab`).
    pub fn switch_hero(&mut self) {
        let Some(b) = &self.battle else { return };
        let next = HEROES[(HEROES.iter().position(|&h| h == b.hero).unwrap_or(0) + 1) % HEROES.len()];
        *self = SpriteDemo::battle_of(next, 0);
    }

    fn name_of(&self, i: usize) -> &str {
        &self.sprite(i).name
    }

    fn alive(&self, i: usize) -> bool {
        self.looks[i].dead.is_none()
    }

    fn index_of(&self, id: u32) -> Option<usize> {
        self.world.units.iter().position(|u| u.id == id)
    }

    fn radius(&self, i: usize) -> f32 {
        (self.world.kinds[self.world.units[i].kind].radius / SUB) as f32
    }

    /// The gap between two units' edges.
    fn gap(&self, i: usize, j: usize) -> f32 {
        dist(px(self.world.units[i].pos), px(self.world.units[j].pos)) - self.radius(i) - self.radius(j)
    }

    /// Whether a unit is in the air, or on its way to a jump, where the demo moves it.
    fn jumping(&self, i: usize) -> bool {
        self.trips[i].as_ref().is_some_and(|t| !matches!(t.phase, Phase::Walk))
    }

    /// Where a patch's worker stands: beside it on its west side, facing it. A wide unit (the
    /// Megabeast) can't stand on a tile beside a blocked one, as the sim has it, so it stands
    /// as near as it can, at the east edge of the tile beyond.
    fn patch_spot(&self, i: usize, p: usize) -> (f32, f32) {
        let (tx, ty) = self.battle.as_ref().expect("a battle").patches[p];
        let c = (tx as f32 * C + C / 2.0, ty as f32 * C + C / 2.0);
        if self.world.kinds[self.world.units[i].kind].wide() {
            ((tx - 1) as f32 * C - 1.5, c.1)
        } else {
            (c.0 - C / 2.0 - self.radius(i) - 2.0, c.1)
        }
    }

    /// Takes `damage` off a unit; at none left, it dies where it stands.
    pub(super) fn hurt(&mut self, i: usize, damage: i32) {
        if !self.alive(i) || self.fighters.is_empty() {
            return;
        }
        self.fighters[i].hp -= damage;
        if self.fighters[i].hp <= 0 {
            let id = self.world.units[i].id;
            self.world.order_stop(&[id]);
            self.world.units[i].hidden = true;
            self.trips[i] = None;
            let l = &mut self.looks[i];
            (l.dead, l.act, l.work, l.air) = (Some(0), None, None, None);
            self.selected.retain(|&s| s != id);
        }
    }

    /// The units on the other side from `i` that are alive.
    fn enemies(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let side = self.world.units[i].owner;
        (0..self.world.units.len()).filter(move |&j| self.world.units[j].owner != side && self.alive(j))
    }

    /// Where to aim at a unit with something that takes `ticks` to get there: where it'll be.
    pub(super) fn lead(&self, j: usize, ticks: f32) -> (f32, f32) {
        let (p, v) = (px(self.world.units[j].pos), self.looks[j].vel);
        (p.0 + v.0 * ticks, p.1 + v.1 * ticks)
    }

    /// Where a unit's projectile would land: on its target, led by how long it flies, or none.
    pub(super) fn aim(&self, i: usize) -> Option<(f32, f32)> {
        let target = self.fighters.get(i)?.target?;
        let j = self.index_of(target).filter(|&j| self.alive(j))?;
        let d = dist(px(self.world.units[i].pos), px(self.world.units[j].pos));
        let ticks = match self.sprite(i).straight {
            Some((speed, _, _)) => d / speed,
            None => shot_flight(d).0 as f32,
        };
        Some(self.lead(j, ticks))
    }

    /// The round: who's after whom, who attacks, mines and walks; then whether it's over.
    pub(super) fn battle_step(&mut self) {
        let Some(b) = self.battle.as_mut() else { return };
        b.t += 1;
        let (t, over, pair) = (b.t, b.over, b.hero == "pair");
        if let Some(o) = over {
            if o >= ROUND_ENDS {
                // Everyone comes back. The units' ids come out the same, so the selection holds.
                let selected = std::mem::take(&mut self.selected);
                let b = self.battle.as_ref().unwrap();
                *self = SpriteDemo::battle_of(b.hero, b.round + 1);
                self.selected = selected;
                return;
            }
            self.battle.as_mut().unwrap().over = Some(o + 1);
        }
        if pair {
            self.pair_step(t);
        }
        for i in 0..self.world.units.len() {
            if self.alive(i) {
                self.fight(i, t);
            }
        }
        let side_left = |side: u8| (0..self.world.units.len()).any(|i| self.world.units[i].owner == side && self.alive(i) && !(side == BLUE && self.name_of(i) == "scout"));
        if over.is_none() && (!side_left(BLUE) || !side_left(RED)) {
            self.battle.as_mut().unwrap().over = Some(0);
        }
    }

    /// The pair's beetle: on the ground until `PAIR_TAKES_OFF`, then up, and back a little way
    /// from the fight before it fights from the air; down where it is at `PAIR_LANDS`. It
    /// finishes an attack first, and once the player has told it to fly or land (`T`), it's
    /// left to them.
    fn pair_step(&mut self, t: u32) {
        let Some(i) = (0..self.world.units.len()).find(|&i| self.world.units[i].owner == BLUE && self.sprite(i).flies()) else { return };
        if !self.alive(i) || self.looks[i].act.is_some() || self.jumping(i) {
            return;
        }
        let (f, wing) = (&self.fighters[i], self.looks[i].wing);
        if t >= PAIR_TAKES_OFF && !f.flew && wing == Wing::Ground {
            let p = px(self.world.units[i].pos);
            self.halt(i);
            self.take_off(i);
            if let Wing::Rising(_) = self.looks[i].wing {
                let back = ((p.0 + PAIR_BACK).min(self.world.map.width() as f32 * C - C), p.1);
                self.looks[i].then = Some(to_pos(back));
                let f = &mut self.fighters[i];
                (f.flew, f.job, f.target) = (true, Job::Move, None);
            }
        } else if t >= PAIR_LANDS && !f.landed && wing == Wing::Up {
            self.land(i);
            let f = &mut self.fighters[i];
            (f.landed, f.job) = (true, Job::Guard);
        }
    }

    /// One unit's tick of the fight.
    fn fight(&mut self, i: usize, t: u32) {
        let st = stats(self.name_of(i));
        let id = self.world.units[i].id;
        {
            let f = &mut self.fighters[i];
            f.cooldown = f.cooldown.saturating_sub(1);
            f.wait = f.wait.saturating_sub(1);
        }
        // An attack under way lands at its strike frame, if the target's still in reach.
        if let Some((a, at)) = self.looks[i].act {
            if let Some(w) = st.weapons.iter().find(|w| w.act == a)
                && w.strike != ON_LANDING
                && act_frame(at) == w.strike
                && (at == 0 || act_frame(at - 1) < w.strike)
                && let Some(j) = self.fighters[i].target.and_then(|t| self.index_of(t))
                && self.alive(j)
                && self.gap(i, j) <= w.reach + 8.0
            {
                self.hurt(j, w.damage);
            }
            return;
        }
        // Taking off or landing, or on its way down: it fights once it's up or down.
        if self.jumping(i) || matches!(self.looks[i].wing, Wing::Rising(_) | Wing::Falling(_) | Wing::Seeking) {
            return;
        }
        let me = px(self.world.units[i].pos);
        let job = self.fighters[i].job;
        let side = self.world.units[i].owner;
        if job == Job::Move {
            if !self.world.units[i].is_moving() && self.trips[i].is_none() && self.looks[i].still >= STAND_AFTER {
                self.fighters[i].job = Job::Guard;
            }
            return;
        }
        if t < self.fighters[i].from {
            return;
        }
        // Who it's after: the enemy it was told to attack; or the one it's after, while it's in
        // sight; or the nearest in sight. The red side hunts the Megabeast wherever it is, and
        // the rest of the blue side when it's gone. A worker mining doesn't look up.
        let worker = matches!(job, Job::Mine(_)) && st.weapons.iter().all(|w| w.act != Act::Ranged) && side == BLUE;
        let near = |d: &SpriteDemo, j: usize| dist(me, px(d.world.units[j].pos));
        let in_sight = |d: &SpriteDemo, j: usize| near(d, j) <= st.sight;
        let target = match job {
            Job::Attack(t) => self.index_of(t).filter(|&j| self.alive(j)),
            _ if worker => None,
            _ => {
                let kept = self.fighters[i].target.and_then(|t| self.index_of(t)).filter(|&j| self.alive(j) && near(self, j) <= 1.25 * st.sight);
                let seen = self.enemies(i).filter(|&j| in_sight(self, j)).min_by(|&a, &b| near(self, a).total_cmp(&near(self, b)));
                let hunted = (job == Job::Hunt)
                    .then(|| {
                        let fighters: Vec<usize> = self.enemies(i).filter(|&j| self.name_of(j) != "scout").collect();
                        let pool = if fighters.is_empty() { self.enemies(i).collect() } else { fighters };
                        pool.into_iter().min_by(|&a, &b| near(self, a).total_cmp(&near(self, b)))
                    })
                    .flatten();
                kept.or(if job == Job::Hunt { hunted.or(seen) } else { seen })
            }
        };
        if let Job::Attack(_) = job
            && target.is_none()
        {
            self.fighters[i].job = Job::Guard;
        }
        self.fighters[i].target = target.map(|j| self.world.units[j].id);
        let Some(j) = target else {
            self.fighters[i].cried = false;
            match job {
                Job::Mine(p) => self.mine(i, p),
                _ => {}
            }
            return;
        };
        let there = px(self.world.units[j].pos);
        self.looks[i].work = None;
        let want = octant((there.0 - me.0, there.1 - me.1));
        // The first sight of them: the Megabeast flares its crest.
        if st.cries && !self.fighters[i].cried && in_sight(self, j) {
            self.halt(i);
            self.looks[i].want = want;
            if self.looks[i].facing == want && self.looks[i].still >= STAND_AFTER {
                self.looks[i].act = Some((Act::Special, 0));
                self.fighters[i].cried = true;
            }
            return;
        }
        // Then a flier takes off and fights from the air; every other round it comes down, hurt,
        // and fights on. In the pair, it flies and lands when `pair_step` says.
        if st.flies && self.battle.as_ref().is_some_and(|b| b.hero != "pair") {
            let (f, wing) = (&self.fighters[i], self.looks[i].wing);
            let round = self.battle.as_ref().map_or(0, |b| b.round);
            if !f.flew && wing == Wing::Ground {
                self.take_off(i);
                self.fighters[i].flew = true;
                return;
            }
            if !f.landed && wing == Wing::Up && round % 2 == 1 && 2 * f.hp < f.max {
                self.land(i);
                self.fighters[i].landed = true;
                return;
            }
        }
        let gap = self.gap(i, j);
        if let Some(w) = st.weapons.iter().find(|w| gap <= w.reach).copied() {
            self.halt(i);
            self.looks[i].want = want;
            if self.looks[i].facing == want && self.looks[i].still >= STAND_AFTER && self.fighters[i].cooldown == 0 {
                self.looks[i].act = Some((w.act, 0));
                self.fighters[i].cooldown = w.cooldown;
            }
            return;
        }
        // Out of reach: after it. The Megabeast doesn't chase up or down the plateau: it waits
        // for them to come down.
        let level = |p: (f32, f32)| {
            let m = &self.world.map;
            let (tx, ty) = (((p.0 / C) as usize).min(m.width() - 1), ((p.1 / C) as usize).min(m.height() - 1));
            m.tile(tx, ty) == Tile::High
        };
        if job != Job::Hunt && !matches!(job, Job::Attack(_)) && self.looks[i].wing == Wing::Ground && level(me) != level(there) {
            self.halt(i);
            return;
        }
        let moved = self.fighters[i].sent.is_none_or(|s| dist(s, there) > 24.0);
        if self.fighters[i].wait == 0 && (moved || !self.world.units[i].is_moving()) && self.trips[i].is_none() {
            self.order(&[id], to_pos(there));
            self.fighters[i].sent = Some(there);
            self.fighters[i].wait = RESEND;
        }
    }

    /// Stops a unit where it is, unless it's on its way to a jump or in one.
    fn halt(&mut self, i: usize) {
        if self.jumping(i) {
            return;
        }
        if self.world.units[i].is_moving() || self.trips[i].is_some() {
            let id = self.world.units[i].id;
            self.world.order_stop(&[id]);
            self.trips[i] = None;
        }
        self.fighters[i].sent = None;
    }

    /// A unit mining a patch: to its spot, then facing the patch, working.
    fn mine(&mut self, i: usize, p: usize) {
        let spot = self.patch_spot(i, p);
        let me = px(self.world.units[i].pos);
        let moving = self.world.units[i].is_moving() || self.trips[i].is_some();
        if dist(me, spot) > 12.0 {
            if self.looks[i].work.is_some() || moving || self.fighters[i].wait > 0 {
                return;
            }
            if dist(me, spot) > 24.0 || self.fighters[i].sent.is_none() {
                let id = self.world.units[i].id;
                self.order(&[id], to_pos(spot));
                self.fighters[i].sent = Some(spot);
                self.fighters[i].wait = 2 * RESEND;
                return;
            }
        }
        if moving {
            return;
        }
        let (tx, ty) = self.battle.as_ref().expect("a battle").patches[p];
        let c = (tx as f32 * C + C / 2.0, ty as f32 * C + C / 2.0);
        let want = octant((c.0 - me.0, c.1 - me.1));
        let l = &mut self.looks[i];
        l.want = want;
        if l.work.is_none() && l.facing == want && l.still >= STAND_AFTER {
            l.work = Some(0);
        }
    }

    /// The selected blue units, told to attack an enemy, mine a patch or move.
    pub(super) fn battle_command(&mut self, wx: i32, wy: i32) {
        let ids: Vec<u32> = self.selected.iter().copied().filter(|&id| self.index_of(id).is_some_and(|i| self.world.units[i].owner == BLUE)).collect();
        if ids.is_empty() {
            return;
        }
        let enemy = self.unit_at(wx, wy).filter(|&j| self.world.units[j].owner == RED);
        let (tx, ty) = (wx.div_euclid(TILE_PX), wy.div_euclid(TILE_PX));
        let patch = self.battle.as_ref().and_then(|b| b.patches.iter().position(|&p| p == (tx, ty)));
        for &id in &ids {
            let Some(i) = self.index_of(id) else { continue };
            let f = &mut self.fighters[i];
            (f.target, f.sent, f.wait) = (None, None, 0);
            f.job = match (enemy, patch) {
                (Some(j), _) => Job::Attack(self.world.units[j].id),
                (None, Some(p)) => Job::Mine(p),
                _ => Job::Move,
            };
            self.looks[i].work = None;
        }
        if enemy.is_none() && patch.is_none() {
            self.order(&ids, Pos::new(wx * SUB + SUB / 2, wy * SUB + SUB / 2));
            self.flash = Some((wx, wy, TICKS_PER_SECOND / 2));
        }
    }
}

/// How long a crystal shot flies over a distance, and how high it rises above the straight
/// line: as the preview Henry picked from, over `SHOT_RANGE`, and a little quicker and lower
/// over less.
pub(super) fn shot_flight(d: f32) -> (u32, f32) {
    let k = (d / SHOT_RANGE).clamp(0.2, 1.5).sqrt();
    ((SHOT_TICKS as f32 * k).round() as u32, SHOT_APEX * k)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// What each unit is showing: its sprite, its side and the animation.
    fn showing(d: &SpriteDemo, i: usize) -> (String, u8, &'static str) {
        let l = &d.looks[i];
        let up = l.wing.up();
        let anim = if l.dead.is_some() {
            if l.wing.off() { "air death" } else { "death" }
        } else if l.air.is_some() {
            "jump"
        } else if let Wing::Rising(_) = l.wing {
            "take-off"
        } else if let Wing::Falling(_) = l.wing {
            "landing"
        } else if let Some((a, _)) = l.act {
            match (a, up) {
                (Act::Ranged, false) => "ranged",
                (Act::Melee, false) => "melee",
                (Act::Special, _) => "special",
                (Act::Ranged, true) => "air ranged",
                (Act::Melee, true) => "air melee",
            }
        } else if up {
            "fly"
        } else if l.work.is_some() {
            "work"
        } else if l.still >= STAND_AFTER {
            "stand"
        } else {
            "walk"
        };
        (d.name_of(i).to_string(), d.world.units[i].owner, anim)
    }

    /// Runs a round to its end, noting every animation shown and every shot that landed.
    fn round() -> (BTreeSet<(String, u8, &'static str)>, u32, usize, SpriteDemo) {
        round_of(SpriteDemo::battle())
    }

    fn round_of(mut d: SpriteDemo) -> (BTreeSet<(String, u8, &'static str)>, u32, usize, SpriteDemo) {
        let mut seen = BTreeSet::new();
        let mut landed = 0;
        for t in 0..90 * TICKS_PER_SECOND {
            d.step();
            if d.battle.as_ref().unwrap().t == 1 && t > 0 {
                return (seen, t, landed, d);
            }
            landed += d.hits.iter().filter(|h| h.t == 0).count();
            for i in 0..d.world.units.len() {
                seen.insert(showing(&d, i));
            }
        }
        panic!("the round never ended");
    }

    #[test]
    fn a_round_shows_every_animation_then_starts_over() {
        let (seen, ticks, landed, d) = round();
        let blue_mega = |a| ("megabeast".to_string(), BLUE, a);
        for a in ["walk", "stand", "work", "special", "ranged", "melee", "death"] {
            assert!(seen.contains(&blue_mega(a)), "the Megabeast never showed its {a}: {seen:?}");
        }
        for a in ["walk", "work"] {
            assert!(seen.contains(&("scout".to_string(), BLUE, a)), "a blue scout never showed its {a}");
        }
        for (name, anims) in [("scout", ["walk", "jump", "melee", "death"]), ("dinosaur", ["walk", "jump", "ranged", "death"])] {
            for a in anims {
                assert!(seen.contains(&(name.to_string(), RED, a)), "a red {name} never showed its {a}: {seen:?}");
            }
        }
        assert!(landed > 0, "no crystal landed");
        // A round is short enough to watch, and it starts over just as it began.
        assert!(ticks < 40 * TICKS_PER_SECOND, "a round took {} s", ticks / TICKS_PER_SECOND);
        let mut fresh = SpriteDemo::battle();
        fresh.step();
        let at = |d: &SpriteDemo| d.world.units.iter().map(|u| (u.id, u.pos)).collect::<Vec<_>>();
        assert_eq!(at(&d), at(&fresh));
        assert_eq!(d.battle.as_ref().map(|b| (b.hero, b.round)), Some(("megabeast", 1)));
    }

    /// With the beetle for the hero, two rounds show everything it does: its horn glows, it
    /// takes off, flies and fights from the air, and dies there in the first; in the second
    /// it comes down, hurt, fights on the ground and dies there. Tab brings the Megabeast back.
    #[test]
    fn two_beetle_rounds_show_it_on_the_ground_and_in_the_air() {
        let (first, ticks, landed, d) = round_of(SpriteDemo::battle_of("beetle2", 0));
        assert!(ticks < 40 * TICKS_PER_SECOND, "a round took {} s", ticks / TICKS_PER_SECOND);
        assert!(landed > 0, "no horn landed");
        let (second, ticks2, _, mut d) = round_of(d);
        assert!(ticks2 < 40 * TICKS_PER_SECOND, "the second round took {} s", ticks2 / TICKS_PER_SECOND);
        let beetle = |a| ("beetle2".to_string(), BLUE, a);
        for a in ["work", "special", "take-off", "fly", "air ranged", "air death"] {
            assert!(first.contains(&beetle(a)), "in the first round the beetle never showed its {a}: {first:?}");
        }
        for a in ["special", "take-off", "fly", "air ranged", "landing", "ranged", "death"] {
            assert!(second.contains(&beetle(a)), "in the second round the beetle never showed its {a}: {second:?}");
        }
        assert!(!first.contains(&beetle("death")) && !second.contains(&beetle("air death")));
        for a in ["melee", "air melee", "walk"] {
            assert!(first.contains(&beetle(a)) || second.contains(&beetle(a)), "the beetle never showed its {a}");
        }
        assert!(!first.iter().chain(&second).any(|(n, _, _)| n == "megabeast"));
        // Tab: the 1x1 beetle, the pair, then the Megabeast again.
        d.switch_hero();
        let b = d.battle.as_ref().unwrap();
        assert_eq!((b.hero, b.round), ("beetle1", 0));
        assert_eq!(d.name_of(0), "beetle1");
        d.switch_hero();
        let b = d.battle.as_ref().unwrap();
        assert_eq!((b.hero, b.round), ("pair", 0));
        assert_eq!((d.name_of(0), d.name_of(1)), ("megabeast", "beetle2"));
        d.switch_hero();
        let b = d.battle.as_ref().unwrap();
        assert_eq!((b.hero, b.round), ("megabeast", 0));
        assert_eq!(d.name_of(0), "megabeast");
    }

    /// The same for the 1x1 beetle: its antennae and stick glow, it takes off, fights from the
    /// air with its slingshot and stick and dies there in the first round; in the second it
    /// comes down, hurt, and fights and dies on the ground.
    #[test]
    fn two_rounds_show_the_1x1_beetle_on_the_ground_and_in_the_air() {
        let (first, ticks, landed, d) = round_of(SpriteDemo::battle_of("beetle1", 0));
        assert!(ticks < 40 * TICKS_PER_SECOND, "a round took {} s", ticks / TICKS_PER_SECOND);
        assert!(landed > 0, "no stone landed");
        let (second, ticks2, _, _) = round_of(d);
        assert!(ticks2 < 40 * TICKS_PER_SECOND, "the second round took {} s", ticks2 / TICKS_PER_SECOND);
        let beetle = |a| ("beetle1".to_string(), BLUE, a);
        for a in ["work", "special", "take-off", "fly", "air ranged", "air death"] {
            assert!(first.contains(&beetle(a)), "in the first round the 1x1 never showed its {a}: {first:?}");
        }
        for a in ["special", "take-off", "fly", "air ranged", "landing", "ranged", "death"] {
            assert!(second.contains(&beetle(a)), "in the second round the 1x1 never showed its {a}: {second:?}");
        }
        assert!(!first.contains(&beetle("death")) && !second.contains(&beetle("air death")));
        for a in ["melee", "air melee", "walk"] {
            assert!(first.contains(&beetle(a)) || second.contains(&beetle(a)), "the 1x1 never showed its {a}");
        }
        assert!(!first.iter().chain(&second).any(|(n, _, _)| n == "megabeast" || n == "beetle2"));
    }

    /// The pair: the Megabeast and the beetle side by side. The beetle fights on the ground,
    /// takes off about 10 seconds in, flies back east and fights from the air, then lands about
    /// 20 seconds in and fights on the ground again; the frogs keep coming after it lands, and
    /// the pair outlasts them.
    #[test]
    fn in_the_pair_the_beetle_flies_back_at_10_seconds_and_lands_at_20() {
        let mut d = SpriteDemo::battle_of("pair", 0);
        assert_eq!((d.name_of(0), d.name_of(1)), ("megabeast", "beetle2"));
        assert!((2..d.world.units.len()).all(|j| d.name_of(j) == "scout" && d.world.units[j].owner == RED));
        let (mut rose, mut fell) = (None, None);
        let (mut before, mut between, mut after) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        let (mut both_alive, mut frogs_late, mut ended) = (false, false, false);
        for t in 0..60 * TICKS_PER_SECOND {
            d.step();
            if d.battle.as_ref().unwrap().t == 1 && t > 0 {
                ended = true;
                break;
            }
            // Ticks into the round, as `pair_step` counts them.
            let t = d.battle.as_ref().unwrap().t;
            let (l, p) = (&d.looks[1], px(d.world.units[1].pos));
            if rose.is_none() && matches!(l.wing, Wing::Rising(_)) {
                rose = Some((t, p));
            }
            if fell.is_none() && matches!(l.wing, Wing::Falling(_)) {
                fell = Some((t, p));
            }
            let a = showing(&d, 1).2;
            match (rose, fell) {
                (None, _) => before.insert(a),
                (Some(_), None) => between.insert(a),
                _ => after.insert(a),
            };
            both_alive = d.alive(0) && d.alive(1);
            frogs_late |= t >= PAIR_LANDS + 5 * TICKS_PER_SECOND && (2..d.world.units.len()).any(|j| d.alive(j));
        }
        let ((up, from), (down, to)) = (rose.expect("the beetle never took off"), fell.expect("the beetle never landed"));
        assert!((PAIR_TAKES_OFF..PAIR_TAKES_OFF + 2 * TICKS_PER_SECOND).contains(&up), "it took off at {up}");
        assert!((PAIR_LANDS..PAIR_LANDS + 2 * TICKS_PER_SECOND).contains(&down), "it landed at {down}");
        assert!(to.0 - from.0 >= 2.0 * C, "it flew from {from:?} to {to:?}");
        for (anims, when) in [(&before, "before taking off"), (&after, "after landing")] {
            assert!(anims.contains("ranged") || anims.contains("melee"), "it didn't fight {when}: {anims:?}");
        }
        assert!(between.contains("air ranged") || between.contains("air melee"), "it didn't fight from the air: {between:?}");
        assert!(frogs_late, "the frogs were gone before the beetle had fought on the ground");
        assert!(ended && both_alive, "the round didn't end with the pair standing");
    }

    #[test]
    #[ignore]
    fn timeline() {
        let hero = std::env::var("HERO").unwrap_or("megabeast".into());
        let mut d = SpriteDemo::battle_of(&hero, 0);
        for t in 0..60 * TICKS_PER_SECOND {
            d.step();
            if t % 12 == 0 {
                let mut line = format!("{:5.1}s", t as f32 / 24.0);
                for i in 0..d.world.units.len() {
                    let (n, side, a) = showing(&d, i);
                    let p = px(d.world.units[i].pos);
                    line += &format!(" | {}{} {} ({:.0},{:.0}) hp{} {:?}", if side == BLUE { "b" } else { "r" }, &n[..2], a, p.0 / C, p.1 / C, d.fighters[i].hp, d.fighters[i].job);
                }
                println!("{line}");
            }
            if d.battle.as_ref().unwrap().t == 1 && t > 0 {
                break;
            }
        }
    }

    #[test]
    fn workers_mine_their_patches() {
        // By the time the red side sets off, and a little more to get there.
        let mut d = SpriteDemo::battle();
        for _ in 0..RED_WAITS + TICKS_PER_SECOND {
            d.step();
        }
        for i in 0..d.world.units.len() {
            if let Job::Mine(p) = d.fighters[i].job {
                assert!(d.looks[i].work.is_some(), "{} isn't mining patch {p}", d.name_of(i));
                // Where the sim let it stop, near its spot.
                assert!(dist(px(d.world.units[i].pos), d.patch_spot(i, p)) <= 24.0);
            }
        }
    }
}
