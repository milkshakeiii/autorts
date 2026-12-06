//! Playing a match (stage 5): the player places buildings, queues units and
//! research, and chooses what workers gather; the bot's tactical layer runs the
//! units. The other side is bot v0.
//!
//! Everything here works in logical pixels (the 960×540 framebuffer), so a test
//! can play by "clicking" just as a person does. Every action is a button, and every
//! button has a key.
//!
//! - Left-click a building or unit to select it, or drag a box round workers.
//! - With nothing or workers selected, the right of the panel shows what can be
//!   built: pick one, then click the map to place it. Right-click or Esc cancels.
//! - With a building selected, it shows what the building trains and researches.
//!   A worker that can gather both resources has two buttons, one for each.
//! - With workers selected, the first two buttons switch what they gather.
//! - The bar along the top pauses, slows and speeds up the game.
//! - Every kind of enemy unit the player's side has seen is written up, with its
//!   numbers, in a list that the Enemy Units button (or Tab) opens over the map.

use autorts_sim::combat::Target;
use autorts_sim::data::{Cost, Resource};
use autorts_sim::game::{Game, Job, Refusal, Task};
use autorts_sim::terrain::SUB;

use crate::font::{ADVANCE, text, text_width};
use crate::palette::{self, Index};
use crate::present::Framebuffer;
use crate::view::{Camera, MINIMAP_X, MINIMAP_Y, PANEL_H, VIEW_H, VIEW_W, draw_frame_fogged, draw_panel, minimap_size};

/// Game speeds, as percentages of normal.
pub const SPEEDS: [u32; 5] = [50, 100, 150, 200, 400];
const NORMAL_SPEED: usize = 1;

/// The command card: a grid of buttons at the right of the panel.
const CARD_COLS: i32 = 6;
const CARD_ROWS: i32 = 3;
const BUTTON_W: i32 = 64;
const BUTTON_H: i32 = 32;
const CARD_X: i32 = VIEW_W - 6 - CARD_COLS * BUTTON_W - (CARD_COLS - 1) * 4;
const CARD_Y: i32 = VIEW_H + 8;
/// The top bar, over the map.
const BAR_H: i32 = 12;
/// Where the selection's details go, between the minimap and the card.
const INFO_X: i32 = MINIMAP_X + 96 + 12;

/// What the player has selected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Selection {
    None,
    Building(u32),
    Units(Vec<u32>),
}

/// What a button does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Start placing a building of this kind.
    Place(usize),
    /// Queue a unit at the selected building, gathering this resource if it gathers both.
    Train(usize, Option<Resource>),
    /// Queue a research at the selected building.
    Research(String),
    /// Switch the selected workers to gathering this.
    Job(Resource),
    /// Turn the selected units into scouts: they go and look at the enemy's base.
    Scout,
    /// Stop placing a building.
    Cancel,
    Pause,
    Slower,
    Faster,
    /// Show or hide the list of enemy units seen so far.
    EnemyUnits,
}

/// A button on the command card.
#[derive(Clone, Debug)]
pub struct Button {
    pub label: String,
    pub key: char,
    pub action: Action,
    /// Why it can't be used now, if it can't.
    pub blocked: Option<String>,
    /// The line shown when the pointer is over it.
    pub tip: String,
}

/// A key the player pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Letter(char),
    Pause,
    Slower,
    Faster,
    /// Esc: cancel placing, or clear the selection.
    Cancel,
    /// Tab: show or hide the list of enemy units seen.
    EnemyUnits,
}

pub struct Play {
    pub game: Game,
    /// The bots: the tactical layer for the player's units, and bot v0 for the
    /// other side.
    bots: Vec<autorts_bot::Bot>,
    pub me: u8,
    pub selection: Selection,
    /// The building being placed.
    pub placing: Option<usize>,
    pub paused: bool,
    pub speed: usize,
    /// Progress toward the next game tick, in percent.
    acc: u32,
    /// The pointer, in logical pixels.
    pointer: Option<(i32, i32)>,
    /// Where a left-button drag on the map started, in world pixels.
    drag: Option<(i32, i32)>,
    /// A message for the player, and the window ticks left to show it.
    message: Option<(String, u32)>,
    /// Whether the list of enemy units seen is showing.
    pub enemy_open: bool,
    /// How many entries of that list the player has had on screen.
    enemy_read: usize,
}

fn refusal_text(r: &Refusal) -> String {
    match r {
        Refusal::Missing(b) => format!("NEEDS {}", b.to_uppercase()),
        Refusal::CantAfford => "NOT ENOUGH RESOURCES".into(),
        Refusal::QueueFull => "QUEUE FULL".into(),
        Refusal::Researched => "DONE".into(),
        Refusal::NotBuiltYet => "NOT FINISHED".into(),
        Refusal::NoBuilder => "NO WORKER CAN BUILD IT".into(),
        Refusal::BadSpot => "CAN'T BUILD THERE".into(),
        other => format!("{other:?}").to_uppercase(),
    }
}

fn cost_text(c: Cost) -> String {
    if c.energy > 0 { format!("{}/{}", c.matter, c.energy) } else { format!("{}", c.matter) }
}

/// A short label for a button: up to two lines of 10 letters.
fn label(name: &str) -> String {
    let up = name.to_uppercase();
    let mut words = up.split(' ');
    let first: String = words.next().unwrap_or("").chars().take(10).collect();
    let rest: String = words.collect::<Vec<_>>().join(" ").chars().take(10).collect();
    if rest.is_empty() { first } else { format!("{first}\n{rest}") }
}

/// Gives each button a key: the first letter of its label that's free.
fn assign_keys(buttons: &mut [Button]) {
    let mut used: Vec<char> = Vec::new();
    for b in buttons.iter_mut() {
        let key = b.label.chars().filter(|c| c.is_ascii_alphabetic()).find(|c| !used.contains(c)).or_else(|| ('A'..='Z').find(|c| !used.contains(c)));
        if let Some(k) = key {
            b.key = k;
            used.push(k);
        }
    }
}

/// A button's rectangle on the card.
pub fn button_rect(i: usize) -> (i32, i32, i32, i32) {
    let (col, row) = (i as i32 % CARD_COLS, i as i32 / CARD_COLS);
    (CARD_X + col * (BUTTON_W + 4), CARD_Y + row * (BUTTON_H + 3), BUTTON_W, BUTTON_H)
}

/// The top bar's buttons: pause, slower, faster.
pub fn bar_buttons() -> [(Action, (i32, i32, i32, i32)); 4] {
    let x = VIEW_W - 4 - 3 * 40;
    [(Action::Pause, (x, 0, 38, BAR_H)), (Action::Slower, (x + 40, 0, 38, BAR_H)), (Action::Faster, (x + 80, 0, 38, BAR_H)), (Action::EnemyUnits, (x - 190, 0, 104, BAR_H))]
}

/// The enemy list: its width, and where it starts.
const SHEET_W: i32 = 322;
const SHEET_Y: i32 = BAR_H + 4;

fn num(x: f64) -> String {
    // (A hair over, so that 0.625 is written 0.63 as the data files have it.)
    let s = format!("{:.2}", x + 1e-9);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn attack_line(a: &autorts_sim::combat::AttackRules) -> String {
    use autorts_sim::combat::EffectRules;
    use autorts_sim::data::{AreaShape, AttackType, Targets};
    let tiles = |v: i64| num(v as f64 / (32 * SUB) as f64);
    let mut s = format!(
        "{} {} EVERY {}S, RANGE {}, HITS {}",
        match a.kind {
            AttackType::Melee => "MELEE",
            AttackType::Ranged => "RANGED",
            AttackType::Special => "SPECIAL",
        },
        num(a.damage as f64 / 1000.0),
        num(a.cooldown as f64 / 24.0),
        tiles(a.range),
        match a.targets {
            Targets::Ground => "GROUND",
            Targets::Air => "AIR",
            Targets::Both => "BOTH",
        }
    );
    if let Some((shape, radius, _)) = a.area {
        s += &format!(
            ", {} {}",
            match shape {
                AreaShape::Splash => "SPLASH",
                AreaShape::Line => "LINE",
                AreaShape::Cone => "CONE",
                AreaShape::Bounce => "BOUNCE",
            },
            tiles(radius)
        );
    }
    for e in &a.effects {
        s += match e {
            EffectRules::Poison { .. } => ", POISONS",
            EffectRules::Slow { .. } => ", SLOWS",
            EffectRules::Weaken { .. } => ", WEAKENS",
        };
    }
    s
}

/// A unit kind written up for the player: its name and cost, then its numbers,
/// its attacks, and what else it can do. These are the kind's own numbers, before
/// any research.
pub fn unit_sheet(g: &Game, kind: usize) -> Vec<String> {
    use autorts_sim::combat::AbilityRules;
    let (u, ck) = (&g.units[kind], &g.combat_kinds[kind]);
    let half = |h: u32| num(h as f64 / 2.0);
    let mut head = g.world.kinds[kind].name.to_uppercase();
    if u.cost.matter + u.cost.energy > 0 {
        head += &format!(": {} MATTER", u.cost.matter);
        if u.cost.energy > 0 {
            head += &format!(", {} ENERGY", u.cost.energy);
        }
        head += &format!(", {} SUPPLY", half(u.supply2));
    }
    let mut body = format!("HEALTH {}, DEFENSE {}/{}/{}%, SPEED {}", ck.health / 1000, ck.defenses[0] / 10, ck.defenses[1] / 10, ck.defenses[2] / 10, num(ck.speed));
    if ck.flies {
        body += ", FLIES";
    }
    if let Some((_, max, _)) = ck.mana {
        body += &format!(", MANA {}", max / 1000);
    }
    let mut out = vec![head, body];
    out.extend(ck.attacks.iter().map(attack_line));
    if ck.attacks.is_empty() {
        out.push("NO ATTACK".into());
    }
    let can: Vec<String> = ck.abilities.iter().filter(|a| !matches!(a.rules, AbilityRules::Worker)).map(|a| a.name.to_uppercase()).collect();
    if !can.is_empty() {
        out.push(format!("CAN: {}", can.join(", ")));
    }
    out
}

/// The same for a building kind.
pub fn building_sheet(g: &Game, kind: usize) -> Vec<String> {
    let (k, bc) = (&g.building_kinds[kind], &g.building_combat[kind]);
    let mut out = vec![format!("{} (BUILDING)", k.name.to_uppercase()), format!("HEALTH {}", k.hp / 1000)];
    out.extend(bc.attacks.iter().map(attack_line));
    if bc.detects {
        out.push("DETECTS INVISIBLE UNITS".into());
    }
    out
}

fn inside((x, y, w, h): (i32, i32, i32, i32), (px, py): (i32, i32)) -> bool {
    px >= x && py >= y && px < x + w && py < y + h
}

impl Play {
    /// A match on the demo map: the player is player 1 with `faction` (0 Terran,
    /// 1 Zerg), against the other faction's scripted opening.
    pub fn new(faction: usize) -> Play {
        let other = 1 - faction;
        let game = Game::on_demo_map(&[faction, other]);
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        let bots = Play::bots(&game, seed);
        Play {
            game,
            bots,
            me: 1,
            selection: Selection::None,
            placing: None,
            paused: false,
            speed: NORMAL_SPEED,
            acc: 0,
            pointer: None,
            drag: None,
            message: None,
            enemy_open: false,
            enemy_read: 0,
        }
    }

    fn bots(game: &Game, seed: u64) -> Vec<autorts_bot::Bot> {
        ["tactics", "v0"].iter().enumerate().map(|(i, name)| autorts_bot::Bot::new(name, game, i as u8 + 1, seed).expect("the bots exist")).collect()
    }

    /// The same match with a fixed seed, so tests repeat exactly.
    pub fn with_seed(faction: usize, seed: u64) -> Play {
        let mut p = Play::new(faction);
        p.bots = Play::bots(&p.game, seed);
        p
    }

    pub fn start_camera(&self) -> Camera {
        Camera::at_start(&self.game.world.map, self.me)
    }

    fn say(&mut self, msg: impl Into<String>) {
        self.message = Some((msg.into(), 3 * 24));
    }

    /// One window tick: the game advances at its speed, unless paused.
    pub fn step(&mut self) {
        if let Some((_, t)) = self.message.as_mut() {
            *t = t.saturating_sub(1);
            if *t == 0 {
                self.message = None;
            }
        }
        if self.paused {
            return;
        }
        self.acc += SPEEDS[self.speed];
        while self.acc >= 100 {
            self.acc -= 100;
            autorts_bot::matches::step(&mut self.game, &mut self.bots);
        }
        // A kind of enemy unit seen for the first time is announced; its numbers
        // are in the list from then on.
        let known = self.enemy_sheets().len();
        if self.enemy_open {
            self.enemy_read = known;
        } else if known > self.enemy_read && self.message.is_none() {
            let newest = self.enemy_sheets().first().map(|s| s[0].split(':').next().unwrap_or("").to_string()).unwrap_or_default();
            self.say(format!("NEW ENEMY: {newest}. TAB SHOWS ITS NUMBERS."));
            self.enemy_read = known;
        }
        // Forget what's gone.
        match &mut self.selection {
            Selection::Building(b) if self.game.building(*b).is_none() => self.selection = Selection::None,
            Selection::Units(ids) => {
                ids.retain(|&id| self.game.world.unit(id).is_some());
                if ids.is_empty() {
                    self.selection = Selection::None;
                }
            }
            _ => {}
        }
        if let Some(w) = self.game.winner()
            && !self.paused
        {
            self.paused = true;
            self.say(if w == self.me { "YOU WIN" } else { "YOU LOSE" });
        }
    }

    /// What the player's side has learned of the enemy's units: a write-up of each
    /// kind it has seen, newest first, then of each kind of building that fights.
    pub fn enemy_sheets(&self) -> Vec<Vec<String>> {
        let Some(bot) = self.bots.get(self.me as usize - 1) else { return Vec::new() };
        let g = &self.game;
        let mut out: Vec<Vec<String>> = bot.intel.kinds_seen.iter().rev().map(|&k| unit_sheet(g, k)).collect();
        out.extend(bot.intel.buildings_seen.iter().rev().filter(|&&k| !g.building_combat[k].attacks.is_empty() || g.building_combat[k].detects).map(|&k| building_sheet(g, k)));
        out
    }

    /// Where the list of enemy units is drawn: each write-up's top-left corner.
    /// It fills columns from the right edge of the map leftwards.
    fn enemy_layout(&self) -> Vec<(i32, i32)> {
        let (mut x, mut y) = (VIEW_W - 4 - SHEET_W, SHEET_Y + 14);
        let mut out = Vec::new();
        for sheet in self.enemy_sheets() {
            let h = sheet.len() as i32 * 10 + 5;
            if y + h > VIEW_H - 4 {
                x -= SHEET_W + 4;
                y = SHEET_Y + 14;
            }
            out.push((x, y));
            y += h;
        }
        out
    }

    /// The part of the screen the list covers, when it's showing.
    fn enemy_rect(&self) -> (i32, i32, i32, i32) {
        let layout = self.enemy_layout();
        let left = layout.iter().map(|p| p.0).min().unwrap_or(VIEW_W - 4 - SHEET_W);
        let bottom = if left < VIEW_W - 4 - SHEET_W {
            VIEW_H - 4
        } else {
            self.enemy_sheets().iter().zip(&layout).map(|(s, p)| p.1 + s.len() as i32 * 10 + 5).max().unwrap_or(SHEET_Y + 28)
        };
        (left - 4, SHEET_Y, VIEW_W - 4 - (left - 4), bottom - SHEET_Y)
    }

    // ---- What the buttons are ----

    fn workers_selected(&self) -> Vec<u32> {
        match &self.selection {
            Selection::Units(ids) => ids
                .iter()
                .copied()
                .filter(|&id| self.game.world.unit(id).is_some_and(|u| u.owner == self.me && !self.game.units[u.kind].gather.is_empty()))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The player's own units in the selection.
    fn own_selected(&self) -> Vec<u32> {
        match &self.selection {
            Selection::Units(ids) => ids.iter().copied().filter(|&id| self.game.world.unit(id).is_some_and(|u| u.owner == self.me)).collect(),
            _ => Vec::new(),
        }
    }

    /// The tactical layer that runs the player's units.
    fn tactics(&self) -> Option<&autorts_bot::tactics::Tactics> {
        self.bots.get(self.me as usize - 1).and_then(|b| b.tactics.as_ref())
    }

    /// Whether a unit of the player's is out scouting.
    pub fn is_scout(&self, id: u32) -> bool {
        self.tactics().is_some_and(|t| t.is_scout(id))
    }

    /// The buttons for building: every building of the player's faction.
    fn build_buttons(&self) -> Vec<Button> {
        let fi = self.game.player(self.me).faction;
        let promised = self.game.promised(self.me);
        (0..self.game.building_kinds.len())
            .filter(|&k| self.game.building_kinds[k].faction == fi)
            .map(|k| {
                let bk = &self.game.building_kinds[k];
                let check = self.game.check_build(self.me, k);
                let blocked = check.err().map(|r| refusal_text(&r));
                let tip = format!(
                    "{}: {}{}",
                    bk.name.to_uppercase(),
                    cost_text(bk.cost),
                    if promised.matter + promised.energy > 0 { format!(" ({} PROMISED)", cost_text(promised)) } else { String::new() }
                );
                Button { label: label(&bk.name), key: ' ', action: Action::Place(k), blocked, tip }
            })
            .collect()
    }

    /// The buttons on the card for the current selection.
    pub fn card(&self) -> Vec<Button> {
        let g = &self.game;
        let mut out = Vec::new();
        match &self.selection {
            Selection::Building(b) => {
                let Some(bd) = g.building(*b) else { return out };
                if bd.owner != self.me {
                    return out;
                }
                let k = &g.building_kinds[bd.kind];
                for &uk in &k.trains {
                    let name = g.world.kinds[uk].name.clone();
                    let jobs: Vec<Option<Resource>> =
                        if g.units[uk].gather.len() > 1 { vec![Some(Resource::Matter), Some(Resource::Energy)] } else { vec![None] };
                    for job in jobs {
                        let check = g.check_train(*b, uk);
                        let lab = match job {
                            Some(Resource::Matter) => format!("{}\nMATTER", name.to_uppercase().chars().take(10).collect::<String>()),
                            Some(Resource::Energy) => format!("{}\nENERGY", name.to_uppercase().chars().take(10).collect::<String>()),
                            None => label(&name),
                        };
                        let supply = g.units[uk].supply2;
                        let tip = format!(
                            "{}: {}{}",
                            name.to_uppercase(),
                            cost_text(g.units[uk].cost),
                            if supply > 0 { format!(", {} SUPPLY", if supply.is_multiple_of(2) { format!("{}", supply / 2) } else { format!("{}.5", supply / 2) }) } else { String::new() }
                        );
                        out.push(Button { label: lab, key: ' ', action: Action::Train(uk, job), blocked: check.err().map(|r| refusal_text(&r)), tip });
                    }
                }
                for r in &k.research {
                    let check = g.check_research(*b, &r.id);
                    let tip = match &check {
                        Ok((_, level, cost)) => format!("{}{}: {}", r.name.to_uppercase(), if r.levels > 1 { format!(" {level}") } else { String::new() }, cost_text(*cost)),
                        Err(_) => r.name.to_uppercase(),
                    };
                    out.push(Button { label: label(&r.name), key: ' ', action: Action::Research(r.id.clone()), blocked: check.err().map(|e| refusal_text(&e)), tip });
                }
            }
            Selection::Units(_) => {
                let workers = self.workers_selected();
                if !workers.is_empty() {
                    let both = workers.iter().any(|&w| g.units[g.world.unit(w).unwrap().kind].gather.len() > 1);
                    if both {
                        for (r, name) in [(Resource::Matter, "MATTER"), (Resource::Energy, "ENERGY")] {
                            let on = workers.iter().all(|w| g.jobs.get(w) == Some(&r));
                            out.push(Button {
                                label: format!("GATHER\n{name}"),
                                key: ' ',
                                action: Action::Job(r),
                                blocked: on.then(|| "ALREADY".to_string()),
                                tip: format!("GATHER {name}"),
                            });
                        }
                    }
                    out.extend(self.build_buttons());
                }
                // Any unit of the player's can be sent to scout. The button says why
                // not only if none of the selected ones can go.
                let own = self.own_selected();
                if let (false, Some(t)) = (own.is_empty(), self.tactics()) {
                    let checks: Vec<Result<(), &str>> = own.iter().map(|&id| t.can_scout(g, id)).collect();
                    let blocked = if checks.iter().any(|c| c.is_ok()) { None } else { checks[0].err().map(str::to_string) };
                    // It keeps its place on a full card.
                    out.truncate((CARD_COLS * CARD_ROWS) as usize - 1 - self.placing.is_some() as usize);
                    out.push(Button { label: "SCOUT".into(), key: ' ', action: Action::Scout, blocked, tip: "SCOUT: GO AND LOOK AT THE ENEMY'S BASE".into() });
                }
            }
            Selection::None => out.extend(self.build_buttons()),
        }
        if self.placing.is_some() {
            out.insert(0, Button { label: "CANCEL\nESC".into(), key: ' ', action: Action::Cancel, blocked: None, tip: "STOP PLACING (ESC OR RIGHT-CLICK)".into() });
        }
        out.truncate((CARD_COLS * CARD_ROWS) as usize);
        assign_keys(&mut out);
        out
    }

    /// Whether a box is being dragged on the map.
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    // ---- Doing things ----

    /// Does a button's action.
    pub fn act(&mut self, action: &Action) {
        match action {
            Action::Pause => self.paused = !self.paused,
            Action::Cancel => self.placing = None,
            Action::Slower => self.speed = self.speed.saturating_sub(1),
            Action::Faster => self.speed = (self.speed + 1).min(SPEEDS.len() - 1),
            Action::Place(k) => match self.game.check_build(self.me, *k) {
                Ok(_) => self.placing = Some(*k),
                Err(r) => self.say(refusal_text(&r)),
            },
            Action::Train(uk, job) => {
                if let Selection::Building(b) = self.selection
                    && let Err(r) = self.game.queue_train(b, *uk, *job)
                {
                    self.say(refusal_text(&r));
                }
            }
            Action::Research(id) => {
                if let Selection::Building(b) = self.selection
                    && let Err(r) = self.game.queue_research(b, id)
                {
                    self.say(refusal_text(&r));
                }
            }
            Action::EnemyUnits => self.enemy_open = !self.enemy_open,
            Action::Scout => {
                let ids = self.own_selected();
                let i = self.me as usize - 1;
                let mut refused = None;
                let mut sent = 0;
                if let Some(bot) = self.bots.get_mut(i)
                    && let Some(t) = bot.tactics.as_mut()
                {
                    for id in ids {
                        match t.make_scout(&mut self.game, &bot.intel, id) {
                            Ok(()) => sent += 1,
                            Err(why) => refused = Some(why),
                        }
                    }
                }
                if let (0, Some(why)) = (sent, refused) {
                    self.say(why);
                }
            }
            Action::Job(r) => {
                for w in self.workers_selected() {
                    self.game.set_job(w, *r);
                    // A worker taken off work by an order goes back to it.
                    self.game.tasks.entry(w).or_insert(Task::Idle);
                }
            }
        }
    }

    /// Where a building would go with the pointer over a world pixel: centred on
    /// it, or on the resource node under it for buildings that stand on nodes.
    pub fn placement_at(&self, kind: usize, wx: i32, wy: i32) -> (i32, i32) {
        let k = &self.game.building_kinds[kind];
        let (tx, ty) = (wx.div_euclid(32), wy.div_euclid(32));
        if let Some(r) = k.on_node {
            let near = self
                .game
                .nodes
                .iter()
                .filter(|n| n.resource == r)
                .min_by_key(|n| {
                    let (x, y, w, h) = n.rect;
                    let (cx, cy) = (x * 64 + w * 32, y * 64 + h * 32);
                    (cx - tx * 64 - 32).pow(2) + (cy - ty * 64 - 32).pow(2)
                });
            if let Some(n) = near {
                let (x, y, w, h) = n.rect;
                if (tx - x).abs() <= w + 1 && (ty - y).abs() <= h + 1 {
                    return (x, y);
                }
            }
        }
        (tx - (k.w - 1) / 2, ty - (k.h - 1) / 2)
    }

    /// Places the building being placed, at the pointer.
    fn place(&mut self, wx: i32, wy: i32) {
        let Some(k) = self.placing else { return };
        if let Err(r) = self.game.check_build(self.me, k) {
            self.say(refusal_text(&r));
            self.placing = None;
            return;
        }
        let (x, y) = self.placement_at(k, wx, wy);
        match self.game.order_build(self.me, k, x, y) {
            Ok(_) => self.placing = None,
            Err(r) => self.say(refusal_text(&r)),
        }
    }

    /// What's under a world pixel: one of the player's buildings, or a unit.
    fn pick(&self, wx: i32, wy: i32) -> Selection {
        let (px, py) = (wx * SUB, wy * SUB);
        for b in &self.game.buildings {
            let k = &self.game.building_kinds[b.kind];
            let (x0, y0) = (b.x * 32 * SUB, b.y * 32 * SUB);
            if px >= x0 && py >= y0 && px < x0 + k.w * 32 * SUB && py < y0 + k.h * 32 * SUB && (b.owner == self.me || self.game.can_see(self.me, Target::Building(b.id))) {
                return Selection::Building(b.id);
            }
        }
        let best = self
            .game
            .world
            .units
            .iter()
            .filter(|u| !u.hidden && (u.owner == self.me || self.game.can_see(self.me, Target::Unit(u.id))))
            .map(|u| (u.pos.dist(autorts_sim::terrain::Pos::new(px, py)) - self.game.world.kinds[u.kind].radius as i64, u.id))
            .filter(|(d, _)| *d <= 4 * SUB as i64)
            .min();
        match best {
            Some((_, id)) => Selection::Units(vec![id]),
            None => Selection::None,
        }
    }

    /// The player's units in a box (world pixels); workers only, if there are any.
    fn pick_box(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> Selection {
        let (l, r, t, b) = (x0.min(x1) * SUB, x0.max(x1) * SUB, y0.min(y1) * SUB, y0.max(y1) * SUB);
        let mine: Vec<u32> = self
            .game
            .world
            .units
            .iter()
            .filter(|u| u.owner == self.me && !u.hidden && u.pos.x >= l && u.pos.x <= r && u.pos.y >= t && u.pos.y <= b)
            .map(|u| u.id)
            .collect();
        let workers: Vec<u32> = mine.iter().copied().filter(|&id| !self.game.units[self.game.world.unit(id).unwrap().kind].gather.is_empty()).collect();
        let pick = if workers.is_empty() { mine } else { workers };
        if pick.is_empty() { Selection::None } else { Selection::Units(pick) }
    }

    // ---- Input, in logical pixels ----

    pub fn hover(&mut self, pointer: Option<(i32, i32)>) {
        self.pointer = pointer;
    }

    /// The left button pressed. Returns whether it was used (so the window doesn't
    /// also treat it as a minimap click).
    pub fn left_down(&mut self, (lx, ly): (i32, i32), cam: Camera) -> bool {
        self.pointer = Some((lx, ly));
        for (a, r) in bar_buttons() {
            if inside(r, (lx, ly)) {
                self.act(&a);
                return true;
            }
        }
        if ly >= VIEW_H {
            let card = self.card();
            for (i, b) in card.iter().enumerate() {
                if inside(button_rect(i), (lx, ly)) {
                    match &b.blocked {
                        Some(why) => self.say(why.clone()),
                        None => self.act(&b.action.clone()),
                    }
                    return true;
                }
            }
            return false;
        }
        // The list of enemy units, when it's showing, isn't clicked through.
        if self.enemy_open && inside(self.enemy_rect(), (lx, ly)) {
            return true;
        }
        let (wx, wy) = (lx + cam.x, ly + cam.y);
        if self.placing.is_some() {
            self.place(wx, wy);
        } else {
            self.drag = Some((wx, wy));
        }
        true
    }

    /// The left button released.
    pub fn left_up(&mut self, (lx, ly): (i32, i32), cam: Camera) {
        self.pointer = Some((lx, ly));
        let Some((x0, y0)) = self.drag.take() else { return };
        let (x1, y1) = (lx.clamp(0, VIEW_W - 1) + cam.x, ly.clamp(0, VIEW_H - 1) + cam.y);
        self.selection = if (x1 - x0).abs() < 4 && (y1 - y0).abs() < 4 { self.pick(x0, y0) } else { self.pick_box(x0, y0, x1, y1) };
    }

    /// The right button: cancels placing, or clears the selection.
    pub fn right_down(&mut self) {
        if self.placing.take().is_none() {
            self.selection = Selection::None;
        }
    }

    /// A key. Returns whether it was used.
    pub fn key(&mut self, key: Key) -> bool {
        match key {
            Key::Pause => self.act(&Action::Pause),
            Key::Slower => self.act(&Action::Slower),
            Key::Faster => self.act(&Action::Faster),
            Key::EnemyUnits => self.act(&Action::EnemyUnits),
            Key::Cancel => {
                if self.placing.take().is_none() {
                    if self.selection == Selection::None {
                        return false;
                    }
                    self.selection = Selection::None;
                }
            }
            Key::Letter(c) => {
                let c = c.to_ascii_uppercase();
                let card = self.card();
                let Some(b) = card.iter().find(|b| b.key == c) else { return false };
                match &b.blocked {
                    Some(why) => self.say(why.clone()),
                    None => self.act(&b.action.clone()),
                }
            }
        }
        true
    }

    // ---- Drawing ----

    pub fn draw(&self, fb: &mut Framebuffer, cam: Camera) {
        let g = &self.game;
        draw_frame_fogged(fb, g, cam, self.me);
        self.draw_marks(fb, cam);
        // The panel is the player's own: no word of the other side.
        fb.fill_rect(0, VIEW_H, VIEW_W, PANEL_H, palette::PANEL);
        draw_panel(fb, &g.world.map, cam);
        self.draw_minimap(fb);
        self.draw_bar(fb);
        self.draw_info(fb);
        self.draw_card(fb);
        if self.enemy_open {
            self.draw_enemy(fb);
        }
        if let Some((m, _)) = &self.message {
            let w = text_width(m) + 8;
            let (x, y) = ((VIEW_W - w) / 2, VIEW_H - 24);
            fb.fill_rect(x, y, w, 13, palette::PANEL_DARK);
            text(fb, x + 4, y + 3, m, palette::WHITE);
        }
    }

    /// Selection marks, the building being placed, and the box being dragged.
    fn draw_marks(&self, fb: &mut Framebuffer, cam: Camera) {
        let g = &self.game;
        match &self.selection {
            Selection::Building(b) => {
                if let Some(bd) = g.building(*b) {
                    let k = &g.building_kinds[bd.kind];
                    let (x, y) = (bd.x * 32 - cam.x, bd.y * 32 - cam.y);
                    if y < VIEW_H {
                        fb.rect_outline(x, y, k.w * 32, (k.h * 32).min(VIEW_H - y), palette::SELECT);
                    }
                }
            }
            Selection::Units(ids) => {
                for &id in ids {
                    let Some(u) = g.world.unit(id) else { continue };
                    let r = g.world.kinds[u.kind].radius / SUB + 3;
                    let (sx, sy) = (u.pos.x / SUB - cam.x, u.pos.y / SUB - cam.y);
                    for i in 0..32 {
                        let a = i as f64 * std::f64::consts::TAU / 32.0;
                        let (x, y) = (sx + (r as f64 * a.cos()).round() as i32, sy + (r as f64 * a.sin()).round() as i32);
                        if y < VIEW_H {
                            fb.set(x, y, palette::SELECT);
                        }
                    }
                }
            }
            Selection::None => {}
        }
        if let (Some(k), Some((lx, ly))) = (self.placing, self.pointer)
            && ly < VIEW_H
        {
            let (x, y) = self.placement_at(k, lx + cam.x, ly + cam.y);
            let bk = &g.building_kinds[k];
            let ok = g.can_place(self.me, k, x, y) && g.check_build(self.me, k).is_ok();
            let c = if ok { palette::SELECT } else { palette::HP_LOW };
            let (sx, sy) = (x * 32 - cam.x, y * 32 - cam.y);
            for yy in (0..bk.h * 32).step_by(2) {
                for xx in (0..bk.w * 32).step_by(2) {
                    if (xx / 2 + yy / 2) % 2 == 0 && sy + yy < VIEW_H {
                        fb.set(sx + xx, sy + yy, c);
                    }
                }
            }
            fb.rect_outline(sx, sy, bk.w * 32, (bk.h * 32).min(VIEW_H - sy).max(1), c);
        }
        if let (Some((x0, y0)), Some((lx, ly))) = (self.drag, self.pointer) {
            let (ax, ay) = (x0 - cam.x, y0 - cam.y);
            let (bx, by) = (lx.clamp(0, VIEW_W - 1), ly.clamp(0, VIEW_H - 1));
            let (l, t, r, b) = (ax.min(bx), ay.min(by).max(0), ax.max(bx), ay.max(by).min(VIEW_H - 1));
            if r > l && b > t {
                fb.rect_outline(l, t, r - l + 1, b - t + 1, palette::SELECT);
            }
        }
    }

    /// The minimap's units and buildings, only those the player can see, and black
    /// where the player has never looked.
    fn draw_minimap(&self, fb: &mut Framebuffer) {
        let g = &self.game;
        let (mw, mh) = minimap_size(&g.world.map);
        for y in 0..mh {
            for x in 0..mw {
                if !g.explored(self.me, x, y) {
                    fb.set(MINIMAP_X + x, MINIMAP_Y + y, palette::BLACK);
                }
            }
        }
        for b in &g.buildings {
            if b.owner != self.me && !g.can_see(self.me, Target::Building(b.id)) {
                continue;
            }
            let k = &g.building_kinds[b.kind];
            let c = if b.owner == 1 { palette::BUILDING_1 } else { palette::BUILDING_2 };
            fb.fill_rect(MINIMAP_X + b.x, MINIMAP_Y + b.y, k.w, k.h, c);
        }
        for u in &g.world.units {
            if u.hidden || (u.owner != self.me && !g.can_see(self.me, Target::Unit(u.id))) {
                continue;
            }
            let c = if u.owner == 1 { palette::UNIT_1 } else { palette::UNIT_2 };
            fb.set(MINIMAP_X + u.pos.x / (32 * SUB), MINIMAP_Y + u.pos.y / (32 * SUB), c);
        }
    }

    /// The top bar: resources, supply, the clock, and pause and speed.
    fn draw_bar(&self, fb: &mut Framebuffer) {
        let g = &self.game;
        let p = g.player(self.me);
        fb.fill_rect(0, 0, VIEW_W, BAR_H, palette::PANEL_DARK);
        let half = |h: u32| if h.is_multiple_of(2) { format!("{}", h / 2) } else { format!("{}.5", h / 2) };
        let blocked = g.buildings.iter().filter(|b| b.owner == self.me).any(|b| {
            b.queue.iter().any(|j| matches!(j, Job::Train { kind, .. } if p.supply_used2 + g.units[*kind].supply2 > p.supply_cap2))
        });
        let secs = g.world.tick / 24;
        let line = format!(
            "MATTER {}   ENERGY {}   SUPPLY {}/{}{}   {}:{:02}",
            p.matter(),
            p.energy(),
            half(p.supply_used2),
            half(p.supply_cap2),
            if blocked { " BLOCKED" } else { "" },
            secs / 60,
            secs % 60
        );
        text(fb, 6, 3, &line, palette::WHITE);
        let speed = if self.paused { "PAUSED".to_string() } else { format!("SPEED {}%", SPEEDS[self.speed]) };
        let (bx, _, _, _) = bar_buttons()[0].1;
        text(fb, bx - 8 - text_width(&speed), 3, &speed, if self.paused { palette::BAR_BUILD } else { palette::TEXT_DIM });
        for (a, (x, y, w, h)) in bar_buttons() {
            let hover = self.pointer.is_some_and(|p| inside((x, y, w, h), p));
            fb.fill_rect(x, y, w, h, if hover { palette::PANEL_LIGHT } else { palette::PANEL });
            let enemy = format!("ENEMY UNITS {}", self.enemy_sheets().len());
            let t = match a {
                Action::Pause => if self.paused { "PLAY" } else { "PAUSE" },
                Action::Slower => "-",
                Action::EnemyUnits => enemy.as_str(),
                _ => "+",
            };
            let lit = a == Action::EnemyUnits && self.enemy_open;
            text(fb, x + (w - text_width(t)) / 2, y + 3, t, if lit { palette::BAR_BUILD } else { palette::WHITE });
        }
    }

    /// The selection's details, and the tip for the button under the pointer.
    fn draw_info(&self, fb: &mut Framebuffer) {
        let g = &self.game;
        let (x, mut y) = (INFO_X, VIEW_H + 10);
        let max_chars = ((CARD_X - 8 - INFO_X) / ADVANCE) as usize;
        let mut line = |fb: &mut Framebuffer, s: &str, c: Index| {
            let s: String = s.chars().take(max_chars).collect();
            text(fb, x, y, &s, c);
            y += 11;
        };
        let pct = |done: u32, total: u32| 100 * done / total.max(1);
        match &self.selection {
            Selection::Building(b) => {
                if let Some(bd) = g.building(*b) {
                    let k = &g.building_kinds[bd.kind];
                    line(fb, &k.name.to_uppercase(), palette::WHITE);
                    line(fb, &format!("HEALTH {}/{}", bd.hp.max(0) / 1000, k.hp / 1000), palette::TEXT_DIM);
                    if !bd.complete {
                        line(fb, &format!("BUILDING {}%", pct(k.build_ticks - bd.build_ticks_left, k.build_ticks)), palette::BAR_BUILD);
                    }
                    for a in &bd.active {
                        let (name, total) = match a.job {
                            Job::Train { kind, .. } => (g.world.kinds[kind].name.to_uppercase(), g.units[kind].build_ticks),
                            Job::Research { index, .. } => (k.research[index].name.to_uppercase(), k.research[index].ticks),
                        };
                        line(fb, &format!("MAKING {name} {}%", pct(total - a.ticks_left, total)), palette::BAR_WORK);
                    }
                    if !bd.queue.is_empty() {
                        let names: Vec<String> = bd
                            .queue
                            .iter()
                            .map(|j| match j {
                                Job::Train { kind, .. } => g.world.kinds[*kind].name.to_uppercase(),
                                Job::Research { index, .. } => k.research[*index].name.to_uppercase(),
                            })
                            .collect();
                        line(fb, &format!("NEXT: {}", names.join(", ")), palette::TEXT_DIM);
                    }
                }
            }
            Selection::Units(ids) => {
                if ids.len() == 1 {
                    let u = g.world.unit(ids[0]).unwrap();
                    let f = g.fighter(ids[0]);
                    line(fb, &g.world.kinds[u.kind].name.to_uppercase(), palette::WHITE);
                    if let Some(f) = f {
                        let mut s = format!("HEALTH {}/{}", f.hp.max(0) / 1000, g.max_hp(u.kind) / 1000);
                        let mm = g.max_mana(u.owner, u.kind);
                        if mm > 0 {
                            s += &format!("   MANA {}/{}", f.mana / 1000, mm / 1000);
                        }
                        line(fb, &s, palette::TEXT_DIM);
                    }
                    if self.is_scout(ids[0]) {
                        line(fb, "SCOUTING", palette::BAR_WORK);
                    } else if let Some(r) = g.jobs.get(&ids[0]) {
                        line(fb, &format!("GATHERS {}", if *r == Resource::Matter { "MATTER" } else { "ENERGY" }), palette::TEXT_DIM);
                    } else if u.owner == self.me {
                        line(fb, "THE BOT CONTROLS IT", palette::TEXT_DIM);
                    }
                } else {
                    let workers = self.workers_selected().len();
                    line(fb, &format!("{} SELECTED{}", ids.len(), if workers > 0 { format!(", {workers} WORKERS") } else { String::new() }), palette::WHITE);
                }
            }
            Selection::None => {
                let hint = if self.placing.is_some() { "CLICK THE MAP TO PLACE IT. RIGHT-CLICK TO CANCEL." } else { "CHOOSE A BUILDING TO PLACE." };
                line(fb, hint, palette::TEXT_DIM);
            }
        }
        // The tip for the button under the pointer.
        if let Some(p) = self.pointer {
            let card = self.card();
            if let Some((i, b)) = card.iter().enumerate().find(|(i, _)| inside(button_rect(*i), p)) {
                let _ = i;
                let tip = match &b.blocked {
                    Some(why) => format!("{} - {}", b.tip, why),
                    None => b.tip.clone(),
                };
                let s: String = tip.chars().take(max_chars).collect();
                text(fb, INFO_X, VIEW_H + PANEL_H - 14, &s, if b.blocked.is_some() { palette::BAR_BUILD } else { palette::WHITE });
            }
        }
    }

    /// The list of enemy units seen, over the right of the map.
    fn draw_enemy(&self, fb: &mut Framebuffer) {
        let (x, y, w, h) = self.enemy_rect();
        fb.fill_rect(x, y, w, h, palette::PANEL_DARK);
        fb.rect_outline(x, y, w, h, palette::TEXT_DIM);
        let sheets = self.enemy_sheets();
        text(fb, x + 4, y + 4, "ENEMY UNITS SEEN SO FAR (TAB HIDES THIS)", palette::BAR_BUILD);
        if sheets.is_empty() {
            text(fb, x + 4, y + 16, "NONE YET. A SCOUT WOULD FIND SOME.", palette::TEXT_DIM);
        }
        let max_chars = ((SHEET_W - 4) / ADVANCE) as usize;
        for (sheet, (sx, sy)) in sheets.iter().zip(self.enemy_layout()) {
            for (i, l) in sheet.iter().enumerate() {
                let l: String = l.chars().take(max_chars).collect();
                text(fb, sx, sy + 10 * i as i32, &l, if i == 0 { palette::WHITE } else { palette::TEXT_DIM });
            }
        }
    }

    fn draw_card(&self, fb: &mut Framebuffer) {
        for (i, b) in self.card().iter().enumerate() {
            let (x, y, w, h) = button_rect(i);
            let hover = self.pointer.is_some_and(|p| inside((x, y, w, h), p));
            let chosen = matches!(b.action, Action::Place(k) if self.placing == Some(k));
            let bg = if chosen { palette::BAR_WORK } else if hover { palette::PANEL_LIGHT } else { palette::PANEL_DARK };
            fb.fill_rect(x, y, w, h, bg);
            fb.rect_outline(x, y, w, h, if b.blocked.is_some() { palette::PANEL } else { palette::TEXT_DIM });
            let c = if b.blocked.is_some() { palette::TEXT_DIM } else { palette::WHITE };
            for (n, l) in b.label.lines().enumerate() {
                text(fb, x + 3, y + 4 + 11 * n as i32, l, c);
            }
            let k = b.key.to_string();
            text(fb, x + w - 3 - text_width(&k), y + h - 10, &k, palette::BAR_BUILD);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use autorts_sim::terrain::Pos;

    /// A test player: clicks in logical pixels, moves the camera as a minimap click
    /// would, and keeps the window ticking.
    struct Player {
        play: Play,
        cam: Camera,
    }

    impl Player {
        fn new(faction: usize) -> Player {
            let play = Play::with_seed(faction, 7);
            let cam = play.start_camera();
            Player { play, cam }
        }

        fn look_at(&mut self, wx: i32, wy: i32) {
            self.cam.center_on(wx, wy, &self.play.game.world.map);
        }

        /// Clicks a world pixel, looking there first.
        fn click_world(&mut self, wx: i32, wy: i32) {
            self.look_at(wx, wy);
            let l = (wx - self.cam.x, wy - self.cam.y);
            assert!(l.1 > BAR_H && l.1 < VIEW_H);
            assert!(self.play.left_down(l, self.cam));
            self.play.left_up(l, self.cam);
        }

        /// Clicks the card's button for an action.
        fn click_button(&mut self, action: Action) {
            let card = self.play.card();
            let i = card.iter().position(|b| b.action == action).unwrap_or_else(|| panic!("no button for {action:?}: {card:?}"));
            assert!(card[i].blocked.is_none(), "{action:?} is blocked: {:?}", card[i].blocked);
            let (x, y, w, h) = button_rect(i);
            assert!(self.play.left_down((x + w / 2, y + h / 2), self.cam));
        }

        fn click_bar(&mut self, action: Action) {
            let (_, (x, y, w, h)) = bar_buttons().into_iter().find(|(a, _)| *a == action).unwrap();
            assert!(self.play.left_down((x + w / 2, y + h / 2), self.cam));
        }

        fn wait(&mut self, seconds: u32) {
            for _ in 0..seconds * 24 {
                self.play.step();
            }
        }

        fn kind(&self, id: &str) -> usize {
            let fi = self.play.game.player(1).faction;
            self.play.game.building_kind_index(fi, id).unwrap()
        }

        fn count(&self, id: &str, complete: bool) -> usize {
            let k = self.kind(id);
            self.play.game.buildings.iter().filter(|b| b.owner == 1 && b.kind == k && (b.complete || !complete)).count()
        }

        /// A free spot for a building near the main, as world pixels at its middle.
        fn spot(&self, id: &str) -> (i32, i32) {
            let k = self.kind(id);
            let g = &self.play.game;
            let (sx, sy) = g.start_tile(1).unwrap();
            let bk = &g.building_kinds[k];
            for r in 3i32..20 {
                for dy in -r..=r {
                    for dx in -r..=r {
                        let (x, y) = (sx + dx, sy + dy);
                        let clear = (y - 1..y + bk.h + 1).all(|ty| (x - 1..x + bk.w + 1).all(|tx| !g.world.is_blocked(tx, ty)));
                        if (dx.abs() == r || dy.abs() == r) && g.can_place(1, k, x, y) && clear {
                            // The middle of the footprint maps back to (x, y).
                            return (x * 32 + (bk.w - 1) / 2 * 32 + 16, y * 32 + (bk.h - 1) / 2 * 32 + 16);
                        }
                    }
                }
            }
            panic!("nowhere for {id}");
        }

        /// The middle of one of the player's buildings.
        fn building_at(&self, id: &str) -> (u32, (i32, i32)) {
            let k = self.kind(id);
            let b = self.play.game.buildings.iter().find(|b| b.owner == 1 && b.kind == k).unwrap();
            let c = self.play.game.building_center(b);
            (b.id, (c.x / SUB, c.y / SUB))
        }
    }

    #[test]
    fn a_whole_opening_by_mouse_alone_paused_and_unpaused() {
        let mut p = Player::new(0);
        // Pause, and do the first orders while paused.
        p.click_bar(Action::Pause);
        assert!(p.play.paused);
        let (cc, at) = p.building_at("command_center");
        p.click_world(at.0, at.1);
        assert_eq!(p.play.selection, Selection::Building(cc));
        let scv = p.play.game.world.kind_index("scv").unwrap();
        p.click_button(Action::Train(scv, Some(Resource::Matter)));
        assert_eq!(p.play.game.player(1).matter(), 0);
        let tick = p.play.game.world.tick;
        p.wait(2);
        assert_eq!(p.play.game.world.tick, tick, "paused: nothing moves");
        p.click_bar(Action::Pause);

        // SCVs while the money comes in; a Supply Depot at 100.
        let mut queued = 1;
        let mut depot = false;
        let mut barracks = false;
        let mut refinery = false;
        for _ in 0..240 {
            p.wait(1);
            let m = p.play.game.player(1).matter();
            if !depot && m >= 100 && queued >= 4 {
                p.right_click();
                p.click_button(Action::Place(p.kind("supply_depot")));
                let (x, y) = p.spot("supply_depot");
                p.click_world(x, y);
                assert_eq!(p.play.placing, None, "placed");
                depot = true;
            } else if depot && !barracks && m >= 150 {
                p.right_click();
                p.click_button(Action::Place(p.kind("barracks")));
                let (x, y) = p.spot("barracks");
                p.click_world(x, y);
                barracks = true;
            } else if barracks && !refinery && m >= 100 {
                p.right_click();
                p.click_button(Action::Place(p.kind("refinery")));
                // Click near the main's first energy node; the refinery snaps onto it.
                let g = &p.play.game;
                let (sx, sy) = g.start_tile(1).unwrap();
                let n = g.nodes.iter().filter(|n| n.resource == Resource::Energy).min_by_key(|n| (n.rect.0 - sx).pow(2) + (n.rect.1 - sy).pow(2)).unwrap();
                let (x, y) = (n.rect.0 * 32 + 40, n.rect.1 * 32 + 40);
                p.click_world(x, y);
                refinery = true;
            } else if queued < 12 && m >= 50 {
                let (_, at) = p.building_at("command_center");
                p.click_world(at.0, at.1);
                // Only when the queue has room, as a player would see from the button.
                let free = p.play.card().iter().any(|b| b.action == Action::Train(scv, Some(Resource::Matter)) && b.blocked.is_none());
                if free {
                    p.click_button(Action::Train(scv, Some(Resource::Matter)));
                    queued += 1;
                }
            }
            if refinery && p.count("refinery", true) > 0 {
                break;
            }
        }
        assert!(p.count("supply_depot", true) == 1 && p.count("barracks", false) == 1 && p.count("refinery", true) == 1);

        // Three workers to energy: drag a box round some, switch them.
        let (_, at) = p.building_at("command_center");
        p.look_at(at.0, at.1);
        let ids: Vec<u32> = p
            .play
            .game
            .jobs
            .iter()
            .filter(|(id, r)| **r == Resource::Matter && p.play.game.world.unit(**id).is_some_and(|u| u.owner == 1 && !u.hidden))
            .map(|(id, _)| *id)
            .take(1)
            .collect();
        let u = p.play.game.world.unit(ids[0]).unwrap().pos;
        p.click_world(u.x / SUB, u.y / SUB);
        assert!(matches!(&p.play.selection, Selection::Units(v) if !v.is_empty()));
        p.click_button(Action::Job(Resource::Energy));
        p.wait(20);
        assert!(p.play.game.player(1).gathered_energy_milli > 0, "energy is coming in");

        // A Marine from the Barracks, by key, at double speed.
        p.play.key(Key::Faster);
        p.play.key(Key::Faster);
        assert_eq!(SPEEDS[p.play.speed], 200);
        p.wait(30);
        let (_, at) = p.building_at("barracks");
        p.click_world(at.0, at.1);
        let marine = p.play.game.world.kind_index("marine").unwrap();
        let key = p.play.card().iter().find(|b| b.action == Action::Train(marine, None)).unwrap().key;
        assert!(p.play.key(Key::Letter(key)));
        p.wait(20);
        assert!(p.play.game.world.units.iter().any(|u| u.owner == 1 && u.kind == marine));
    }

    #[test]
    fn buttons_say_why_they_cant_be_used() {
        let p = Player::new(0);
        let card = p.play.card();
        let fac = card.iter().find(|b| b.action == Action::Place(p.kind("factory"))).unwrap();
        assert_eq!(fac.blocked.as_deref(), Some("NEEDS BARRACKS"));
        let depot = card.iter().find(|b| b.action == Action::Place(p.kind("supply_depot"))).unwrap();
        assert_eq!(depot.blocked.as_deref(), Some("NOT ENOUGH RESOURCES"));
        // Every button has its own key.
        let mut keys: Vec<char> = card.iter().map(|b| b.key).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), card.len());
    }

    #[test]
    fn a_zerg_player_gets_drones_for_matter_or_energy() {
        let mut p = Player::new(1);
        let (_, at) = p.building_at("hatchery");
        p.click_world(at.0, at.1);
        let drone = p.play.game.world.kind_index("drone").unwrap();
        let card = p.play.card();
        assert!(card.iter().any(|b| b.action == Action::Train(drone, Some(Resource::Energy))));
        p.click_button(Action::Train(drone, Some(Resource::Energy)));
        let _ = Pos::new(0, 0);
    }

    /// Henry: "let's allow a player to click a button on any unit to turn it into a
    /// scout." A worker is clicked, then its Scout button; it leaves for the enemy's
    /// base, and can't be sent twice.
    #[test]
    fn any_unit_can_be_made_a_scout_by_its_button() {
        for faction in [0, 1] {
            let mut p = Player::new(faction);
            p.wait(2);
            let enemy_home = {
                let (x, y) = p.play.game.start_tile(2).unwrap();
                Pos::tile_center(x + 2, y + 1)
            };
            let (id, at) = p.play.game.world.units.iter().find(|u| u.owner == 1 && !u.hidden && p.play.game.jobs.contains_key(&u.id)).map(|u| (u.id, u.pos)).unwrap();
            p.click_world(at.x / SUB, at.y / SUB);
            assert_eq!(p.play.selection, Selection::Units(vec![id]));
            p.click_button(Action::Scout);
            assert!(p.play.is_scout(id));
            let card = p.play.card();
            let again = card.iter().find(|b| b.action == Action::Scout).unwrap();
            assert_eq!(again.blocked.as_deref(), Some("ALREADY SCOUTING"));
            // The other buttons kept their keys, and every key is its own.
            let mut keys: Vec<char> = card.iter().map(|b| b.key).collect();
            keys.sort();
            keys.dedup();
            assert_eq!(keys.len(), card.len());
            p.wait(10);
            let now = p.play.game.world.unit(id).unwrap().pos;
            assert!(now.dist(enemy_home) + 8 * 32 * SUB as i64 <= at.dist(enemy_home), "the scout is on its way");
            assert!(!p.play.game.tasks.contains_key(&id), "and off work");
        }
    }

    /// Henry: "we should populate that information somewhere during live gameplay
    /// for the human, not force them to spot, click, and memorize it." A scout is
    /// sent; what it sees is written up in the list without the player clicking
    /// on any of it, and stays there.
    #[test]
    fn enemy_units_seen_are_written_up_for_the_player() {
        let mut p = Player::new(1);
        p.wait(2);
        assert!(p.play.enemy_sheets().is_empty());
        let (id, at) = p.play.game.world.units.iter().find(|u| u.owner == 1 && !u.hidden && p.play.game.jobs.contains_key(&u.id)).map(|u| (u.id, u.pos)).unwrap();
        p.click_world(at.x / SUB, at.y / SUB);
        p.click_button(Action::Scout);
        let mut announced = false;
        for _ in 0..120 {
            p.wait(1);
            announced |= p.play.message.as_ref().is_some_and(|m| m.0.starts_with("NEW ENEMY: "));
            if announced && !p.play.is_scout(id) {
                break;
            }
        }
        assert!(announced, "the first sighting is announced");
        let sheets = p.play.enemy_sheets();
        let scv = sheets.iter().find(|s| s[0].starts_with("SCV")).expect("the scout saw workers");
        assert_eq!(scv[0], "SCV: 50 MATTER, 1 SUPPLY");
        assert_eq!(scv[1], "HEALTH 60, DEFENSE 0/0/20%, SPEED 3.66");
        assert_eq!(scv[2], "MELEE 5 EVERY 0.63S, RANGE 0.5, HITS GROUND");
        // The button on the top bar and Tab both show and hide the list.
        assert!(!p.play.enemy_open);
        p.click_bar(Action::EnemyUnits);
        assert!(p.play.enemy_open);
        // While it shows, a click on it doesn't reach the map under it.
        p.play.selection = Selection::None;
        let (x, y, _, _) = p.play.enemy_rect();
        p.play.left_down((x + 10, y + 10), p.cam);
        p.play.left_up((x + 10, y + 10), p.cam);
        assert_eq!(p.play.selection, Selection::None);
        assert!(p.play.key(Key::EnemyUnits));
        assert!(!p.play.enemy_open);
        // It's remembered after the units are out of sight.
        p.wait(20);
        assert!(p.play.enemy_sheets().iter().any(|s| s[0].starts_with("SCV")));
    }

    #[test]
    fn a_unit_is_written_up_from_its_numbers() {
        let g = Game::on_demo_map(&[0, 1]);
        let k = |id: &str| g.world.kind_index(id).unwrap();
        assert_eq!(
            unit_sheet(&g, k("wraith")),
            vec![
                "WRAITH: 185 MATTER, 65 ENERGY, 2 SUPPLY",
                "HEALTH 120, DEFENSE 0/0/0%, SPEED 4.96, FLIES, MANA 200",
                "RANGED 8 EVERY 1.25S, RANGE 5, HITS GROUND",
                "RANGED 20 EVERY 0.92S, RANGE 5, HITS AIR",
                "CAN: CLOAK"
            ]
        );
        assert_eq!(unit_sheet(&g, k("firebat"))[2], "SPECIAL 16 EVERY 0.92S, RANGE 1, HITS GROUND, CONE 1");
        let sunken = g.building_kind_index(1, "sunken_colony").unwrap();
        assert_eq!(building_sheet(&g, sunken)[0], "SUNKEN COLONY (BUILDING)");
    }

    impl Player {
        fn right_click(&mut self) {
            self.play.right_down();
            self.play.right_down();
        }
    }
}
