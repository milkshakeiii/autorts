//! Playing a match (stage 5): the player places buildings, queues units and
//! research, and chooses what workers gather; the bot's tactical layer runs the
//! units. The other side is played by the bot (`BOT`).
//!
//! Every mode's match is one of these (`mode`): a campaign level, a draft's battle, a designed
//! team's match, or a test match.
//!
//! Every order the player gives is recorded, with its tick, so the match can be
//! replayed exactly (see `autorts_bot::replay`). The match ends when one side
//! wins, or when the player leaves (the Leave button, clicked twice, or Esc with
//! nothing to cancel, twice); then `done` is set once the player has seen the end.
//!
//! Everything here works in logical pixels (the 960×540 framebuffer), so a test
//! can play by "clicking" just as a person does. Every action is a button, and every
//! button has a key.
//!
//! - Left-click a building or unit to select it, or drag a box round units: the
//!   player's, or with none of the player's in it, the enemy's. One unit
//!   selected shows its numbers.
//! - With nothing or workers selected, the right of the panel shows what can be
//!   built: pick one, then click the map to place it. Right-click or Esc cancels.
//! - With a building selected, it shows what the building trains and researches.
//!   A worker that can gather both resources has two buttons, one for each.
//! - With workers selected, the first two buttons switch what they gather.
//! - The bar along the top pauses, slows and speeds up the game.
//! - Every kind of enemy unit the player's side has seen is written up, with its
//!   numbers, in a list that the Enemy Units button (or Tab) opens over the map.

use std::path::Path;

use autorts_bot::matches::{Setup, Team};
use autorts_bot::replay::{Command, Recorder, Refused};
use autorts_sim::combat::{AbilityInfo, AbilityRules, CastTarget, Target};
use autorts_sim::data::{Cost, Resource};
use autorts_sim::game::{Building, Game, Job, Refusal};
use autorts_sim::terrain::{Pos, SUB};
use autorts_sim::test_factions::TestFaction;

use crate::fog;
use crate::font::{ADVANCE, text, text_width};
use crate::mode::Mode;
use crate::palette::{self, Index};
use crate::present::Framebuffer;
use crate::unit_art::MatchArt;
use crate::view::{
    Camera, MINIMAP_X, MINIMAP_Y, PANEL_H, VIEW_H, VIEW_W, draw_match_selected, draw_panel, minimap_size, outline_view,
};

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
pub const BAR_H: i32 = 12;
/// Between the minimap and the selection's details, and the least room the minimap has.
const INFO_GAP: i32 = 12;
const MINIMAP_LEAST: i32 = 96;

/// What the player has selected: units, or buildings, but not both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Selection {
    None,
    /// One building or several. Orders for several go to the least busy one that
    /// can carry them out.
    Buildings(Vec<u32>),
    Units(Vec<u32>),
}

/// How many control groups there are: keys 1 to 9 and 0.
pub const GROUPS: usize = 10;

/// Window ticks within which a second click or key press counts as a double.
const DOUBLE: u64 = 8;

/// The selection's make-up, in the panel: columns and rows of kinds.
const MAKEUP_W: i32 = 140;
const MAKEUP_ROWS: i32 = 7;

/// A unit is out of the enemy's way to change into another with none this near.
const CHANGE_CLEAR: i64 = 12 * 32 * SUB as i64;

/// What a button does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Start placing a building of this kind.
    Place(usize),
    /// Queue a unit at the selected building, gathering this resource if it gathers both.
    Train(usize, Option<Resource>),
    /// Queue a research at the selected building.
    Research(String),
    /// Upgrade the selected building into this kind.
    Upgrade(usize),
    /// Turn a unit into this kind: one of the selected ones, or with the building selected
    /// that it needs, any of the player's.
    Change(usize),
    /// Switch the selected workers to gathering this.
    Job(Resource),
    /// Turn the selected units into scouts: they go and look at the enemy's base.
    Scout,
    /// Hand the selected buildings over to the bot to choose what they make
    /// (true), or take them back (false).
    Automate(bool),
    /// Stop placing a building.
    Cancel,
    Pause,
    Slower,
    Faster,
    /// Show or hide the list of enemy units seen so far.
    EnemyUnits,
    /// End the match: the first press asks, the second leaves.
    Leave,
    /// After the match: go on to the notes.
    Continue,
    /// Manual control (`Play::manual`): the selected units' next order, aimed with a click on
    /// the map.
    Aim(Aim),
    /// Manual control: the selected units stop, or hold where they stand.
    Stop,
    Hold,
    /// Manual control: the selected units use an ability, by its name: at once, or aimed.
    Ability(String),
}

/// What the next click on the map does, under manual control.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Aim {
    Move,
    /// Attack what's clicked, or move there fighting what's met on the way.
    Attack,
    Ability(String),
}

/// Whether an ability is aimed with a click (true), used at once (false), or works by itself
/// (none: it has no button).
fn aims(r: &AbilityRules) -> Option<bool> {
    match r {
        AbilityRules::Detection | AbilityRules::Heal { .. } | AbilityRules::Worker => None,
        AbilityRules::Invisibility { .. } | AbilityRules::Stim { .. } | AbilityRules::Transform { .. } => Some(false),
        // Switched on and off, if there's anything to save by it.
        AbilityRules::EnhancedAttack { .. } => r.switches().then_some(false),
        AbilityRules::Buff { .. } if r.is_aura() => None,
        AbilityRules::Buff { .. } if r.on_its_caster() => Some(false),
        _ => Some(true),
    }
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
    /// A digit: a control group. With Ctrl it's set, with Shift added to, and
    /// alone it's selected (twice quickly, the camera goes there too).
    Group(u8),
    /// Enter: go on, once the match is over.
    Enter,
    Backspace,
    /// Delete (or Backspace, when nothing's being typed): on the army-building
    /// screen, removes what's selected.
    Delete,
}

/// How a match ended for the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Result_ {
    Won,
    Lost,
    Left,
}

/// A match that's over, for the notes afterwards.
#[derive(Clone, Debug)]
pub struct Summary {
    /// The replay's name, like match-003, if it was saved.
    pub name: Option<String>,
    pub faction: String,
    pub enemy_faction: String,
    pub enemy_bot: String,
    /// The player's start: 1 top left, 2 bottom right.
    pub start: u8,
    /// The map, by its name in a setup line: one of the game's, or `own`
    /// for a map of the match's own.
    pub map: String,
    pub result: Result_,
    pub ticks: u64,
    pub build: String,
}

impl Summary {
    /// One line, like "YOU WON AS TERRAN AGAINST THE BOT (ZERG) IN 8:12".
    pub fn line(&self) -> String {
        let secs = self.ticks / 24;
        let time = format!("{}:{:02}", secs / 60, secs % 60);
        let what = match self.result {
            Result_::Won => format!("YOU WON AS {} AGAINST {} ({}) IN {time}", self.faction, self.enemy_bot, self.enemy_faction),
            Result_::Lost => format!("YOU LOST AS {} AGAINST {} ({}) IN {time}", self.faction, self.enemy_bot, self.enemy_faction),
            Result_::Left => format!("YOU LEFT AT {time}, AS {} AGAINST {} ({})", self.faction, self.enemy_bot, self.enemy_faction),
        };
        format!("{what} ON {}", map_title(&self.map)).to_uppercase()
    }
}

/// What runs the player's units: the bot's tactical layer
/// alone, scouting and raids included (Henry, 2026-12-12: "the player should
/// always get the best unit micro, including scouting and harassing and so
/// forth"). What gets built and trained is the player's to decide.
pub const HUMAN_BOT: &str = "tactics5";

/// The bot, which plays the other side. There's one (Henry, 2026-12-26: "we should consider
/// removing all AI bots except the current, best one"); easier opponents are still to be made.
pub const BOT: &str = "v5";

/// A map to try: every match started in this run of the program is played on
/// it (`autorts --map FILE` with `--test-match`, `--watch` or `--replay SETUP`),
/// whatever its mode and whatever map the test match's screen says. (The campaign's
/// levels keep their own.) For a map that isn't one of the game's
/// own (`autorts_sim::game::MAPS`), which that screen offers.
static TRY_MAP: std::sync::OnceLock<autorts_bot::matches::MapChoice> = std::sync::OnceLock::new();

/// Sets the map to try, once, before any match is started.
pub fn try_map(map: autorts_bot::matches::MapChoice) {
    let _ = TRY_MAP.set(map);
}

/// A map's name as the player sees it: BACK DOOR for `back-door`, and for a
/// map that isn't one of the game's own, A MAP OF ITS OWN.
pub fn map_title(name: &str) -> String {
    if autorts_sim::game::MAPS.iter().any(|m| m.0 == name) { name.replace('-', " ").to_uppercase() } else { "A MAP OF ITS OWN".into() }
}

/// Who plays a side, as the player sees it: the bot, or a script (`autorts_bot::BOTS`).
pub fn bot_title(name: &str) -> String {
    match name {
        BOT => "THE BOT".into(),
        script => format!("THE SCRIPT {}", script.to_uppercase()),
    }
}

pub struct Play {
    pub game: Game,
    /// Its units as drawn.
    pub art: MatchArt,
    /// The bots, by player: the tactical layer for the player's units, and a
    /// whole bot for the other side.
    bots: Vec<autorts_bot::Bot>,
    /// The replay, written as the match goes.
    pub recorder: Recorder,
    /// How it ended, once it has.
    pub result: Option<Result_>,
    /// The match is over and the player has moved on.
    pub done: bool,
    /// The first press of Leave: window ticks left to press it again.
    leave_armed: u32,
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
    /// The control groups, by digit.
    pub groups: Vec<Selection>,
    /// Shift and Ctrl, held.
    shift: bool,
    ctrl: bool,
    /// Window ticks so far, paused or not, for telling double clicks.
    ui_tick: u64,
    /// The last control group selected, and when.
    last_group: Option<(u8, u64)>,
    /// The last thing clicked on the map, and when: for double clicks.
    last_click: Option<(Selection, u64)>,
    /// Where the window should move the camera to (world pixels), once.
    pub look_at: Option<(i32, i32)>,
    /// A unit screen's test yard (`Play::yard`), not a match: it never ends, nothing in it is
    /// announced, both sides show, and its screen shows its messages.
    yard: bool,
    /// The mode it's part of. In a draft's battle, a button that trains a unit shows its card
    /// small (its picture in its colours, and its price), and one that places a building the
    /// cards are trained at shows their rarity's gems.
    pub mode: Mode,
    /// What a yard does before each tick of its game (its enemies' minds).
    pub hook: Option<Hook>,
    /// Traditional RTS control of the player's units, by hand (Henry, 2026-12-18: the campaign
    /// will need it, and the unit screen's yard has it): a right click moves, attacks or
    /// gathers, and the card has MOVE, ATTACK, STOP, HOLD and the units' abilities.
    pub manual: bool,
    /// The order the next click on the map aims, under manual control.
    aiming: Option<Aim>,
    /// A campaign level's rules (`autorts_sim::campaign`), ticked before each tick of the
    /// game: its waves, lives, hero levels and gates, and whether it's won or lost.
    pub script: Option<autorts_sim::campaign::Script>,
}

/// What a yard does before each tick of its game.
pub type Hook = Box<dyn FnMut(&mut Game)>;

fn refusal_text(r: &Refusal) -> String {
    match r {
        Refusal::Missing(b) => format!("NEEDS {}", b.to_uppercase()),
        Refusal::CantAfford => "NOT ENOUGH RESOURCES".into(),
        Refusal::QueueFull => "QUEUE FULL".into(),
        Refusal::Researched => "DONE".into(),
        Refusal::Upgrading => "UPGRADING".into(),
        Refusal::NotBuiltYet => "NOT FINISHED".into(),
        Refusal::NoBuilder => "NO WORKER CAN BUILD IT".into(),
        Refusal::BadSpot => "CAN'T BUILD THERE".into(),
        Refusal::NeedsResearch(r) => format!("NEEDS {}", r.replace('_', " ").to_uppercase()),
        Refusal::NotEnoughMana => "NO MANA".into(),
        Refusal::NotEnoughHealth => "NO HEALTH".into(),
        Refusal::CoolingDown => "COOLING DOWN".into(),
        Refusal::BadTarget => "BAD TARGET".into(),
        Refusal::Busy => "BUSY".into(),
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

/// Gives each button a key: the first letter of its label that's free. W, A, S
/// and D move the camera, so no button has them.
fn assign_keys(buttons: &mut [Button]) {
    let mut used: Vec<char> = vec!['W', 'A', 'S', 'D'];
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
pub fn bar_buttons() -> [(Action, (i32, i32, i32, i32)); 5] {
    let x = VIEW_W - 4 - 3 * 40;
    [
        (Action::Pause, (x, 0, 38, BAR_H)),
        (Action::Slower, (x + 40, 0, 38, BAR_H)),
        (Action::Faster, (x + 80, 0, 38, BAR_H)),
        (Action::EnemyUnits, (x - 190, 0, 104, BAR_H)),
        (Action::Leave, (x - 250, 0, 54, BAR_H)),
    ]
}

/// The box shown over the map once the match is over; a click in it goes on.
pub fn end_rect() -> (i32, i32, i32, i32) {
    let (w, h) = (360, 64);
    ((VIEW_W - w) / 2, (VIEW_H - h) / 2, w, h)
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
            EffectRules::Lifelink { .. } => ", LIFELINK",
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

/// One unit's numbers as they stand for its owner, research counted: for the
/// panel, when it's the only thing selected. (Henry, 2026-12-07: "units show
/// their basic stats when you have one unit selected".)
pub fn unit_stats(g: &Game, owner: u8, kind: usize) -> Vec<String> {
    use autorts_sim::combat::AbilityRules;
    use autorts_sim::data::Stat;
    let ck = &g.combat_kinds[kind];
    let defense = (g.bonus(owner, kind, Stat::Defense) * 10.0).round() as i64;
    let d = |i: usize| num((ck.defenses[i] + defense) as f64 / 10.0);
    let mut body = format!("SPEED {}   SIGHT {}", num(ck.speed + g.bonus(owner, kind, Stat::Speed)), num(g.sight(owner, kind) as f64 / (32 * SUB) as f64));
    if ck.flies {
        body += "   FLIES";
    }
    let mut out = vec![body, format!("DEFENSE: MELEE {}%, RANGED {}%, SPECIAL {}%", d(0), d(1), d(2))];
    let faster = 1.0 + g.bonus(owner, kind, Stat::AttackSpeedPercent) / 100.0;
    out.extend(ck.attacks.iter().map(|a| {
        let mut a = a.clone();
        a.damage = g.attack_damage(owner, kind, &a);
        a.range = g.attack_range(owner, kind, &a);
        a.cooldown = (a.cooldown as f64 / faster).round() as _;
        attack_line(&a)
    }));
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
    /// A match from its setup, with the player playing `me`, whose bot should be
    /// the tactical layer alone (`HUMAN_BOT`). With a path, the replay is written
    /// there as the match goes.
    pub fn from_setup(mode: Mode, setup: Setup, me: u8, replay: Option<&Path>) -> Result<Play, String> {
        let (game, bots) = setup.start()?;
        let recorder = Recorder::new(setup, vec![me], crate::BUILD, replay);
        Ok(Play::with_game(mode, game, bots.into(), recorder, me))
    }

    /// What records a game that isn't a match from a setup, which is nothing: such a game isn't
    /// saved anywhere. (Its setup says two teams of their own, with nothing in them.)
    fn unrecorded(me: u8) -> Recorder {
        Recorder::new(Setup::own([String::new(), String::new()], ["idle", "idle"], 0, 0), vec![me], crate::BUILD, None)
    }

    /// A unit screen's test yard: a game set up by hand, with its bots, played as `me`, while
    /// designing in one of the modes. It isn't recorded anywhere.
    pub fn yard(mode: Mode, game: Game, bots: Vec<autorts_bot::Bot>, me: u8) -> Play {
        let mut p = Play::with_game(mode, game, bots, Play::unrecorded(me), me);
        p.yard = true;
        p
    }

    fn with_game(mode: Mode, game: Game, bots: Vec<autorts_bot::Bot>, recorder: Recorder, me: u8) -> Play {
        let art = MatchArt::new(&game);
        Play {
            game,
            art,
            bots,
            recorder,
            result: None,
            done: false,
            leave_armed: 0,
            me,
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
            groups: vec![Selection::None; GROUPS],
            shift: false,
            ctrl: false,
            ui_tick: 0,
            last_group: None,
            last_click: None,
            look_at: None,
            yard: false,
            mode,
            hook: None,
            manual: false,
            aiming: None,
            script: None,
        }
    }

    /// A campaign level, set up, with its bots. It isn't recorded anywhere. The hero and
    /// the fliers are the player's to order by hand; where there are only buildings to
    /// choose from (lanes), they start selected.
    pub fn level(run: autorts_sim::campaign::Run, bots: Vec<autorts_bot::Bot>) -> Play {
        let me = autorts_sim::campaign::ME;
        let mut p = Play::with_game(Mode::Campaign, run.game, bots, Play::unrecorded(me), me);
        p.manual = run.script.level.manual();
        if run.script.level.genre == autorts_sim::campaign::Genre::Lanes {
            p.selection = Selection::Buildings(p.game.buildings.iter().filter(|b| b.owner == me).map(|b| b.id).collect());
        } else if p.manual {
            p.selection = Selection::Units(p.game.world.units.iter().filter(|u| u.owner == me).map(|u| u.id).collect());
        }
        p.script = Some(run.script);
        p
    }

    /// Whether the whole field shows, with no fog: a yard, and a level whose enemy a script
    /// sends in.
    fn unfogged(&self) -> bool {
        self.yard || self.script.as_ref().is_some_and(|s| s.level.scripted())
    }

    /// The same match on one of the game's maps, by name. (But a map to try,
    /// `try_map`, is tried whatever's chosen.)
    pub fn on_map(mut setup: Setup, name: &str) -> Setup {
        if TRY_MAP.get().is_none() {
            setup.map = autorts_bot::matches::MapChoice::Named(name.to_string());
        }
        setup
    }

    /// The setup for a match: the player's team and start, the enemy's team and who plays it,
    /// and a seed. It's on the demo map, unless the program was started with a map to try
    /// (`try_map`).
    pub fn setup(mine: Team, me: u8, theirs: Team, enemy_bot: &str, seed: u64) -> Setup {
        let mut teams = [mine, theirs];
        let mut bots = [HUMAN_BOT, enemy_bot];
        if me == 2 {
            teams.swap(0, 1);
            bots.swap(0, 1);
        }
        Setup { map: TRY_MAP.get().cloned().unwrap_or_default(), ..Setup::new(teams, bots, seed, 0) }
    }

    /// The same test match every time, for tests: the player is player 1 with this test
    /// faction, against the bot with the other.
    pub fn with_seed(faction: TestFaction, seed: u64) -> Play {
        let setup = Play::setup(Team::Test(faction), 1, Team::Test(faction.other()), BOT, seed);
        Play::from_setup(Mode::TestMatch, setup, 1, None).expect("the bots exist")
    }

    /// The match so far, for the notes.
    pub fn summary(&self) -> Summary {
        let s = &self.recorder.replay.setup;
        let (mine, theirs) = (self.me as usize - 1, 2 - self.me as usize);
        let name = |i: usize| self.game.factions[self.game.players[i].faction].faction.name.clone();
        Summary {
            name: self.recorder.path.as_ref().and_then(|p| p.file_stem()).map(|n| n.to_string_lossy().to_string()),
            faction: name(mine),
            enemy_faction: name(theirs),
            enemy_bot: bot_title(&s.bots[theirs]),
            start: self.me,
            map: s.map.name().to_string(),
            result: self.result.unwrap_or(Result_::Left),
            ticks: self.game.world.tick,
            build: self.recorder.replay.build.clone(),
        }
    }

    /// Gives an order for the player, and records it if it's carried out.
    fn order(&mut self, command: Command) -> Result<(), Refused> {
        if self.result.is_some() {
            return Err(Refused::Other("THE MATCH IS OVER".into()));
        }
        command.apply(&mut self.game, &mut self.bots, self.me)?;
        self.recorder.record(&self.game, self.me, command);
        Ok(())
    }

    /// Ends the match where it stands.
    fn end(&mut self, result: Result_) {
        if self.result.is_some() {
            return;
        }
        self.result = Some(result);
        self.paused = true;
        self.placing = None;
        let winner = match result {
            Result_::Won => Some(self.me),
            Result_::Lost => Some(3 - self.me),
            Result_::Left => None,
        };
        self.recorder.finish(&self.game, winner);
    }

    /// The window is closing: a match still going is recorded as left.
    pub fn close(&mut self) {
        self.end(Result_::Left);
    }

    /// Leave, or the first press of it.
    fn leave(&mut self) {
        if self.result.is_some() {
            self.done = true;
        } else if self.leave_armed > 0 {
            self.end(Result_::Left);
            self.done = true;
        } else {
            self.leave_armed = 3 * 24;
            self.say("PRESS LEAVE AGAIN (OR ESC) TO END THE MATCH");
        }
    }

    pub fn start_camera(&self) -> Camera {
        // (A level may start the player with no building: on what's theirs then.)
        if self.script.is_some() {
            let at = autorts_sim::campaign::core(&self.game, self.me);
            let at = self.game.world.units.iter().find(|u| u.owner == self.me && self.manual).map_or(at, |u| u.pos);
            let mut cam = Camera { x: 0, y: 0 };
            cam.center_on(at.x / SUB, at.y / SUB, &self.game.world.map);
            return cam;
        }
        Camera::at_start(&self.game.world.map, self.me)
    }

    fn say(&mut self, msg: impl Into<String>) {
        self.message = Some((msg.into(), 3 * 24));
    }

    /// What was last said, while it shows.
    pub fn message_text(&self) -> Option<&str> {
        self.message.as_ref().map(|m| m.0.as_str())
    }

    fn refused(&mut self, r: Refused) {
        match r {
            Refused::Game(r) => self.say(refusal_text(&r)),
            Refused::Other(why) => self.say(why),
        }
    }

    /// One window tick: the game advances at its speed, unless paused.
    pub fn step(&mut self) {
        if let Some((_, t)) = self.message.as_mut() {
            *t = t.saturating_sub(1);
            if *t == 0 {
                self.message = None;
            }
        }
        self.leave_armed = self.leave_armed.saturating_sub(1);
        self.ui_tick += 1;
        if self.paused {
            return;
        }
        self.acc += SPEEDS[self.speed];
        while self.acc >= 100 {
            self.acc -= 100;
            if let Some(h) = &mut self.hook {
                h(&mut self.game);
            }
            if let Some(s) = &mut self.script {
                s.tick(&mut self.game);
            }
            autorts_bot::matches::step(&mut self.game, &mut self.bots);
        }
        self.art.update(&self.game);
        // A kind of enemy unit seen for the first time is announced; its numbers
        // are in the list from then on.
        let known = self.enemy_sheets().len();
        if self.yard || self.script.is_some() || self.enemy_open {
            self.enemy_read = known;
        } else if known > self.enemy_read && self.message.is_none() {
            let newest = self.enemy_sheets().first().map(|s| s[0].split(':').next().unwrap_or("").to_string()).unwrap_or_default();
            self.say(format!("NEW ENEMY: {newest}. TAB SHOWS ITS NUMBERS."));
            self.enemy_read = known;
        }
        // Forget what's gone.
        match &mut self.selection {
            Selection::Buildings(ids) => {
                // (And the enemy's that have gone out of sight: what they're up to isn't known.)
                let (g, me) = (&self.game, self.me);
                ids.retain(|&id| g.building(id).is_some_and(|b| b.owner == me || g.can_see(me, Target::Building(id))));
                if ids.is_empty() {
                    self.selection = Selection::None;
                }
            }
            Selection::Units(ids) => {
                // (And the enemy's units that have gone out of sight.)
                let (g, me) = (&self.game, self.me);
                ids.retain(|&id| g.world.unit(id).is_some_and(|u| u.owner == me || g.can_see(me, Target::Unit(id))));
                if ids.is_empty() {
                    self.selection = Selection::None;
                }
            }
            Selection::None => {}
        }
        // A level's script says when it's over; a match is over when one side has no
        // building left.
        match &self.script {
            Some(s) => {
                if let Some(won) = s.outcome() {
                    self.end(if won { Result_::Won } else { Result_::Lost });
                }
            }
            None => {
                if let Some(w) = self.game.winner().filter(|_| !self.yard) {
                    self.end(if w == self.me { Result_::Won } else { Result_::Lost });
                }
            }
        }
    }

    /// The message showing, if one is.
    pub fn message(&self) -> Option<&str> {
        self.message.as_ref().map(|(m, _)| m.as_str())
    }

    /// A button of the card pressed: what it does, or why it can't.
    pub fn press(&mut self, b: &Button) {
        match &b.blocked {
            Some(why) => self.say(why.clone()),
            None => self.act(&b.action.clone()),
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

    /// The player's own buildings in the selection.
    fn own_buildings(&self) -> Vec<u32> {
        match &self.selection {
            Selection::Buildings(ids) => ids.iter().copied().filter(|&id| self.game.building(id).is_some_and(|b| b.owner == self.me)).collect(),
            _ => Vec::new(),
        }
    }

    /// Of the selected buildings that `can` take an order, the one with the least
    /// to do (made and waiting), and the first of those.
    fn least_busy(&self, can: impl Fn(&Game, u32) -> bool) -> Option<u32> {
        self.own_buildings()
            .into_iter()
            .filter(|&b| can(&self.game, b))
            .min_by_key(|&b| {
                let bd = self.game.building(b).unwrap();
                (bd.active.len() + bd.queue.len(), b)
            })
    }

    /// The player's own units in the selection.
    fn own_selected(&self) -> Vec<u32> {
        match &self.selection {
            Selection::Units(ids) => ids.iter().copied().filter(|&id| self.game.world.unit(id).is_some_and(|u| u.owner == self.me)).collect(),
            _ => Vec::new(),
        }
    }

    /// The player's units that turn into a kind for a price, whether they could now or not:
    /// among the selected, or with buildings selected, all of them.
    fn changers(&self, into: usize) -> Vec<u32> {
        let g = &self.game;
        let turns = |id: &u32| g.world.unit(*id).is_some_and(|u| g.paid_forms(u.kind).contains(&into));
        match &self.selection {
            Selection::Units(_) => self.own_selected().into_iter().filter(turns).collect(),
            _ => g.world.units.iter().filter(|u| u.owner == self.me).map(|u| u.id).filter(turns).collect(),
        }
    }

    /// The button that turns one of the player's units into another kind.
    fn change_button(&self, from: usize, into: usize) -> Button {
        let g = &self.game;
        let checks: Vec<Result<(), Refusal>> = self.changers(into).iter().map(|&id| g.check_transform(id, into)).collect();
        let (name, first) = (g.world.kinds[into].name.to_uppercase(), g.world.kinds[from].name.to_uppercase());
        let blocked = if checks.is_empty() {
            Some(format!("NEEDS {first}"))
        } else if checks.iter().any(|c| c.is_ok()) {
            None
        } else {
            checks.iter().find_map(|c| c.clone().err()).map(|r| refusal_text(&r))
        };
        Button { label: label(&name), key: ' ', action: Action::Change(into), blocked, tip: format!("{name}: {}, FROM {first}", cost_text(g.units[into].cost)) }
    }

    /// The tactical layer that runs the player's units.
    fn tactics(&self) -> Option<&autorts_bot::tactics::Tactics> {
        self.bots.get(self.me as usize - 1).and_then(|b| b.tactics.as_ref())
    }

    /// Whether a building of the player's has been handed over to the bot.
    pub fn is_automated(&self, building: u32) -> bool {
        self.bots.get(self.me as usize - 1).is_some_and(|b| b.automated(building))
    }

    /// Whether a unit of the player's is out scouting.
    pub fn is_scout(&self, id: u32) -> bool {
        self.tactics().is_some_and(|t| t.is_scout(id))
    }

    /// The buttons for building: every building of the player's faction.
    fn build_buttons(&self) -> Vec<Button> {
        let fi = self.game.player(self.me).faction;
        (0..self.game.building_kinds.len())
            .filter(|&k| self.game.building_kinds[k].faction == fi)
            .map(|k| {
                let bk = &self.game.building_kinds[k];
                let check = self.game.check_build(self.me, k);
                let blocked = check.err().map(|r| refusal_text(&r));
                let tip = format!("{}: {}", bk.name.to_uppercase(), cost_text(bk.cost));
                Button { label: label(&bk.name), key: ' ', action: Action::Place(k), blocked, tip }
            })
            .collect()
    }

    /// The buttons on the card for the current selection.
    pub fn card(&self) -> Vec<Button> {
        let g = &self.game;
        let mut out = Vec::new();
        match &self.selection {
            Selection::Buildings(_) => {
                // Every selected building's buttons together. A button works if it
                // works for any of them, and says why not from the first.
                let own = self.own_buildings();
                let mut seen: Vec<Action> = Vec::new();
                for &b in &own {
                    let bd = g.building(b).unwrap();
                    let k = &g.building_kinds[bd.kind];
                    for &uk in &k.trains {
                        let name = g.world.kinds[uk].name.clone();
                        let jobs: Vec<Option<Resource>> =
                            if g.units[uk].gather.len() > 1 { vec![Some(Resource::Matter), Some(Resource::Energy)] } else { vec![None] };
                        for job in jobs {
                            let action = Action::Train(uk, job);
                            if seen.contains(&action) {
                                continue;
                            }
                            seen.push(action.clone());
                            let checks: Vec<Result<(), Refusal>> =
                                own.iter().filter(|&&o| g.building(o).is_some_and(|ob| g.building_kinds[ob.kind].trains.contains(&uk))).map(|&o| g.check_train(o, uk).map(|_| ())).collect();
                            let blocked = if checks.iter().any(|c| c.is_ok()) { None } else { checks.iter().find_map(|c| c.clone().err()).map(|r| refusal_text(&r)) };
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
                            out.push(Button { label: lab, key: ' ', action, blocked, tip });
                        }
                    }
                    for r in &k.research {
                        let action = Action::Research(r.id.clone());
                        if seen.contains(&action) {
                            continue;
                        }
                        seen.push(action.clone());
                        let checks: Vec<_> = own
                            .iter()
                            .filter(|&&o| g.building(o).is_some_and(|ob| g.building_kinds[ob.kind].research.iter().any(|x| x.id == r.id)))
                            .map(|&o| g.check_research(o, &r.id))
                            .collect();
                        let ok = checks.iter().find_map(|c| c.as_ref().ok().copied());
                        let tip = match ok {
                            Some((_, level, cost)) => format!("{}{}: {}", r.name.to_uppercase(), if r.levels > 1 { format!(" {level}") } else { String::new() }, cost_text(cost)),
                            None => r.name.to_uppercase(),
                        };
                        let blocked = if ok.is_some() { None } else { checks.iter().find_map(|c| c.clone().err()).map(|e| refusal_text(&e)) };
                        out.push(Button { label: label(&r.name), key: ' ', action, blocked, tip });
                    }
                    // What this building is needed for others to turn into: any of the
                    // player's units that can, as the tactical layer moves them all.
                    let fi = g.player(self.me).faction;
                    for from in (0..g.units.len()).filter(|&k| g.units[k].faction == fi) {
                        for into in g.paid_forms(from) {
                            let action = Action::Change(into);
                            if !seen.contains(&action) && g.units[into].requires.iter().any(|r| k.counts_as.contains(r)) {
                                seen.push(action);
                                out.push(self.change_button(from, into));
                            }
                        }
                    }
                    // Upgrades (Henry, 2026-12-07): it becomes the new building,
                    // keeping what it could make.
                    for &t in &k.upgrades {
                        let action = Action::Upgrade(t);
                        if seen.contains(&action) {
                            continue;
                        }
                        seen.push(action.clone());
                        let checks: Vec<_> = own.iter().filter(|&&o| g.building(o).is_some_and(|ob| g.building_kinds[ob.kind].upgrades.contains(&t))).map(|&o| g.check_upgrade(o, t)).collect();
                        let blocked = if checks.iter().any(|c| c.is_ok()) { None } else { checks.iter().find_map(|c| c.clone().err()).map(|e| refusal_text(&e)) };
                        let name = g.building_kinds[t].name.to_uppercase();
                        let tip = format!("UPGRADE TO {name}: {}. IT KEEPS WHAT IT TRAINS AND RESEARCHES, AND MAKES NOTHING ELSE MEANWHILE", cost_text(g.building_kinds[t].cost));
                        out.push(Button { label: format!("UPGRADE\n{}", name.chars().take(10).collect::<String>()), key: ' ', action, blocked, tip });
                    }
                }
                // Handing them over to the bot: it keeps its place on a full card.
                // (Not where a script sends the enemy in: nobody plays the player's side there.)
                let can: Vec<u32> = own.iter().copied().filter(|&b| autorts_bot::automate::can_automate(g, b)).collect();
                if !can.is_empty() && !self.script.as_ref().is_some_and(|s| s.level.scripted()) {
                    let all = can.iter().all(|&b| self.is_automated(b));
                    out.truncate((CARD_COLS * CARD_ROWS) as usize - 1 - self.placing.is_some() as usize);
                    let (label, tip) = if all {
                        ("STOP\nAUTOMATING", "TAKE IT BACK FROM THE BOT")
                    } else {
                        ("AUTOMATE", "AUTOMATE: THE BOT CHOOSES WHAT IT MAKES, AS IT WOULD FOR ITSELF")
                    };
                    out.push(Button { label: label.into(), key: ' ', action: Action::Automate(!all), blocked: None, tip: tip.into() });
                }
            }
            Selection::Units(_) => {
                let own = self.own_selected();
                if self.manual && !own.is_empty() {
                    // (With what they turn into among their abilities.)
                    out.extend(self.order_buttons(&own));
                } else {
                    let kinds: std::collections::BTreeSet<usize> = own.iter().filter_map(|&id| g.world.unit(id)).map(|u| u.kind).collect();
                    out.extend(kinds.into_iter().flat_map(|k| g.paid_forms(k).into_iter().map(move |into| (k, into))).map(|(k, into)| self.change_button(k, into)));
                }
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

    /// Manual control's buttons for the player's selected units: move, attack, stop, hold, and
    /// the abilities among theirs that are used by hand.
    fn order_buttons(&self, own: &[u32]) -> Vec<Button> {
        let g = &self.game;
        let plain = |label: &str, action: Action| Button { label: label.into(), key: ' ', action, blocked: None, tip: label.into() };
        let mut out = vec![
            plain("MOVE", Action::Aim(Aim::Move)),
            plain("ATTACK", Action::Aim(Aim::Attack)),
            plain("STOP", Action::Stop),
            plain("HOLD", Action::Hold),
        ];
        let mut seen: Vec<String> = Vec::new();
        for &id in own {
            let Some(u) = g.world.unit(id) else { continue };
            for a in &g.combat_kinds[u.kind].abilities {
                if aims(&a.rules).is_none() || seen.contains(&a.name) {
                    continue;
                }
                seen.push(a.name.clone());
                // It works if any of them can use it now, and says why not from the first.
                let checks: Vec<Result<(), Refusal>> = own.iter().filter_map(|&o| self.ability_of(o, &a.name).map(|(ai, _)| g.check_ability(o, ai))).collect();
                let blocked = if checks.iter().any(|c| c.is_ok()) { None } else { checks.iter().find_map(|c| c.clone().err()).map(|r| refusal_text(&r)) };
                out.push(Button { label: label(&a.name), key: ' ', action: Action::Ability(a.name.clone()), blocked, tip: a.name.to_uppercase() });
            }
        }
        out
    }

    /// One of a unit's abilities, by name, and its number among them.
    fn ability_of(&self, id: u32, name: &str) -> Option<(usize, &AbilityInfo)> {
        let u = self.game.world.unit(id)?;
        self.game.combat_kinds[u.kind].abilities.iter().enumerate().find(|(_, a)| a.name == name)
    }

    /// Whether a button's order is the one being aimed or placed.
    pub fn chosen(&self, a: &Action) -> bool {
        match a {
            Action::Place(k) => self.placing == Some(*k),
            Action::Aim(x) => self.aiming.as_ref() == Some(x),
            // An attack that costs something shows as chosen while any of them has it on.
            Action::Ability(n) => {
                self.aiming == Some(Aim::Ability(n.clone()))
                    || self.own_selected().iter().any(|&id| self.ability_of(id, n).is_some_and(|(ai, a)| a.rules.switches() && self.game.fighter(id).is_some_and(|f| f.switched_off & (1 << ai) == 0)))
            }
            _ => false,
        }
    }

    /// What's under a world pixel that an order can be aimed at: a unit or a building.
    fn target_at(&self, wx: i32, wy: i32) -> Option<Target> {
        match self.pick(wx, wy) {
            Selection::Units(ids) => ids.first().map(|&id| Target::Unit(id)),
            Selection::Buildings(ids) => ids.first().map(|&id| Target::Building(id)),
            Selection::None => None,
        }
    }

    fn is_enemy(&self, t: Target) -> bool {
        match t {
            Target::Unit(id) => self.game.world.unit(id).is_some_and(|u| u.owner != self.me),
            Target::Building(id) => self.game.building(id).is_some_and(|b| b.owner != self.me),
        }
    }

    /// An aimed order, at a world pixel.
    fn aimed(&mut self, a: Aim, wx: i32, wy: i32) {
        let own = self.own_selected();
        if own.is_empty() {
            return;
        }
        let at = Pos::new(wx * SUB, wy * SUB);
        let thing = self.target_at(wx, wy);
        match a {
            Aim::Move => self.game.order_move_units(&own, at),
            Aim::Attack => match thing {
                Some(t) if self.is_enemy(t) => self.game.order_attack(&own, t),
                _ => self.game.order_attack_move(&own, at),
            },
            Aim::Ability(name) => {
                let target = match thing {
                    Some(Target::Unit(id)) => CastTarget::Unit(id),
                    Some(Target::Building(id)) => CastTarget::Building(id),
                    None => CastTarget::Point(at),
                };
                // One of them casts it: the nearest that can.
                let mut casters: Vec<u32> = own.into_iter().filter(|&id| self.ability_of(id, &name).is_some()).collect();
                // A blink goes to the spot, whatever stands on it.
                let blinks = casters.first().and_then(|&id| self.ability_of(id, &name)).is_some_and(|(_, a)| matches!(a.rules, AbilityRules::Blink { .. }));
                let target = if blinks { CastTarget::Point(at) } else { target };
                casters.sort_by_key(|&id| (self.game.world.unit(id).map_or(i64::MAX, |u| u.pos.dist(at)), id));
                let mut why = None;
                for id in casters {
                    match self.game.cast(id, &name, target) {
                        Ok(()) => return,
                        Err(r) => why = why.or(Some(r)),
                    }
                }
                if let Some(r) = why {
                    self.say(refusal_text(&r));
                }
            }
        }
    }

    /// The right button under manual control, at a point on the map: it cancels aiming or
    /// placing, or orders the player's selected units there. An enemy is attacked; at a
    /// resource node, or the player's building on one, workers that gather it go and gather;
    /// otherwise they move there.
    pub fn order_at(&mut self, (lx, ly): (i32, i32), cam: Camera) {
        self.pointer = Some((lx, ly));
        if self.aiming.take().is_some() || self.placing.take().is_some() {
            return;
        }
        let own = self.own_selected();
        if own.is_empty() {
            return;
        }
        let (wx, wy) = (lx + cam.x, ly + cam.y);
        let at = Pos::new(wx * SUB, wy * SUB);
        let thing = self.target_at(wx, wy);
        if let Some(t) = thing.filter(|&t| self.is_enemy(t)) {
            self.game.order_attack(&own, t);
            return;
        }
        let g = &self.game;
        let (tx, ty) = (wx.div_euclid(32), wy.div_euclid(32));
        let node = g.nodes.iter().find(|n| {
            let (x, y, w, h) = n.rect;
            (tx >= x && ty >= y && tx < x + w && ty < y + h) || matches!(thing, Some(Target::Building(b)) if n.building == Some(b))
        });
        let mut workers = Vec::new();
        if let Some(r) = node.map(|n| n.resource) {
            workers = self.workers_selected().into_iter().filter(|&w| g.world.unit(w).is_some_and(|u| g.units[u.kind].gather.iter().any(|s| s.resource == r))).collect();
            for &w in &workers {
                self.game.jobs.insert(w, r);
                self.game.order_stop_units(&[w]);
                self.game.resume_work(w);
            }
        }
        let rest: Vec<u32> = own.into_iter().filter(|id| !workers.contains(id)).collect();
        if !rest.is_empty() {
            self.game.order_move_units(&rest, at);
        }
    }

    /// Whether a box is being dragged on the map.
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    // ---- Doing things ----

    /// Does a button's action.
    pub fn act(&mut self, action: &Action) {
        match action {
            // Once it's over, it stays paused.
            Action::Pause => self.paused = !self.paused || self.result.is_some(),
            Action::Leave => self.leave(),
            Action::Continue => {
                if self.result.is_some() {
                    self.done = true;
                }
            }
            Action::Cancel => self.placing = None,
            Action::Slower => self.speed = self.speed.saturating_sub(1),
            Action::Faster => self.speed = (self.speed + 1).min(SPEEDS.len() - 1),
            Action::Place(k) => match self.game.check_build(self.me, *k) {
                Ok(_) => self.placing = Some(*k),
                Err(r) => self.say(refusal_text(&r)),
            },
            Action::Train(uk, job) => {
                // To the least busy selected building that can take it.
                let target = self.least_busy(|g, b| g.check_train(b, *uk).is_ok()).or_else(|| self.own_buildings().first().copied());
                if let Some(b) = target
                    && let Err(r) = self.order(Command::Train { building: b, unit: *uk, job: *job })
                {
                    self.refused(r);
                }
            }
            Action::Research(id) => {
                let target = self.least_busy(|g, b| g.check_research(b, id).is_ok()).or_else(|| self.own_buildings().first().copied());
                if let Some(b) = target
                    && let Err(r) = self.order(Command::Research { building: b, research: id.clone() })
                {
                    self.refused(r);
                }
            }
            Action::Upgrade(t) => {
                let target = self.least_busy(|g, b| g.check_upgrade(b, *t).is_ok()).or_else(|| self.own_buildings().first().copied());
                if let Some(b) = target
                    && let Err(r) = self.order(Command::Upgrade { building: b, into: *t })
                {
                    self.refused(r);
                }
            }
            Action::Change(into) => {
                // One that isn't by an enemy if there is one, the nearest to a building of the
                // player's: it stands still while it changes.
                let g = &self.game;
                let from_home = |at: Pos| g.buildings.iter().filter(|b| b.owner == self.me).map(|b| g.building_center(b).dist(at)).min().unwrap_or(i64::MAX);
                let by_enemy = |at: Pos| g.world.units.iter().any(|u| u.owner != self.me && u.pos.dist(at) < CHANGE_CLEAR && g.can_see(self.me, Target::Unit(u.id)));
                let all = self.changers(*into);
                let able = all.iter().copied().filter(|&id| g.check_transform(id, *into).is_ok());
                let best = able.filter_map(|id| g.world.unit(id)).min_by_key(|u| (by_enemy(u.pos), from_home(u.pos), u.id)).map(|u| u.id);
                match best.or(all.first().copied()) {
                    Some(unit) => {
                        if let Err(r) = self.order(Command::Change { unit, into: *into }) {
                            self.refused(r);
                        }
                    }
                    None => self.say("NONE TO CHANGE"),
                }
            }
            Action::EnemyUnits => self.enemy_open = !self.enemy_open,
            Action::Automate(on) => {
                let buildings: Vec<u32> = self.own_buildings().into_iter().filter(|&b| autorts_bot::automate::can_automate(&self.game, b)).collect();
                if !buildings.is_empty() {
                    let n = buildings.len();
                    if self.order(Command::Automate { buildings, on: *on }).is_ok() {
                        let what = if n == 1 { "IT".to_string() } else { format!("THESE {n}") };
                        self.say(if *on { format!("THE BOT CHOOSES WHAT {what} MAKE{} NOW", if n == 1 { "S" } else { "" }) } else { format!("{what} {} YOURS AGAIN", if n == 1 { "IS" } else { "ARE" }) });
                    }
                }
            }
            Action::Scout => {
                // Only the ones that can go are sent, and recorded.
                let units: Vec<u32> = match self.tactics() {
                    Some(t) => self.own_selected().into_iter().filter(|&id| t.can_scout(&self.game, id).is_ok()).collect(),
                    None => Vec::new(),
                };
                if units.is_empty() {
                    let why = self.own_selected().first().and_then(|&id| self.tactics().and_then(|t| t.can_scout(&self.game, id).err())).unwrap_or("NO ONE TO SEND");
                    self.say(why);
                } else if let Err(r) = self.order(Command::Scout { units }) {
                    self.refused(r);
                }
            }
            Action::Job(r) => {
                let workers = self.workers_selected();
                if !workers.is_empty() {
                    let _ = self.order(Command::Job { workers, resource: *r });
                }
            }
            // Manual control. (Not commands: a match with it would record them first.)
            Action::Aim(a) => {
                if !self.own_selected().is_empty() {
                    self.placing = None;
                    self.aiming = Some(a.clone());
                }
            }
            Action::Stop => {
                let own = self.own_selected();
                self.game.order_stop_units(&own);
            }
            Action::Hold => {
                let own = self.own_selected();
                self.game.order_hold(&own);
            }
            Action::Ability(name) => {
                let own: Vec<u32> = self.own_selected().into_iter().filter(|&id| self.ability_of(id, name).is_some()).collect();
                match own.first().and_then(|&id| self.ability_of(id, name)).and_then(|(_, a)| aims(&a.rules)) {
                    Some(true) => {
                        self.placing = None;
                        self.aiming = Some(Aim::Ability(name.clone()));
                    }
                    // Each of them uses it.
                    Some(false) => {
                        let mut why = None;
                        let mut used = false;
                        for id in own {
                            match self.game.cast(id, name, CastTarget::Myself) {
                                Ok(()) => used = true,
                                Err(r) => why = why.or(Some(r)),
                            }
                        }
                        if let (false, Some(r)) = (used, why) {
                            self.say(refusal_text(&r));
                        }
                    }
                    None => {}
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

    /// Whether a building can go somewhere as far as the player knows: by the buildings they
    /// see and remember and the enemies they see. (One they don't know of refuses the order.)
    fn looks_free(&self, kind: usize, x: i32, y: i32) -> bool {
        let (g, me) = (&self.game, self.me);
        if self.unfogged() {
            return g.can_place(me, kind, x, y);
        }
        let seen = Some(self.art.fog.of(me));
        let known: Vec<_> = fog::buildings(g, seen).map(|(b, _)| (b.x, b.y, g.building_kinds[b.kind].w, g.building_kinds[b.kind].h)).collect();
        let built = |tx, ty| known.iter().any(|&(x, y, w, h)| (x..x + w).contains(&tx) && (y..y + h).contains(&ty));
        g.can_place_among(me, kind, (x, y), |n| !fog::node(g, seen, n).built, built, |u| g.can_see(me, Target::Unit(u.id)))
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
        match self.order(Command::Build { kind: k, x, y }) {
            Ok(()) => self.placing = None,
            Err(r) => self.refused(r),
        }
    }

    /// What's under a world pixel: one of the player's buildings, or a unit.
    fn pick(&self, wx: i32, wy: i32) -> Selection {
        let (px, py) = (wx * SUB, wy * SUB);
        for b in &self.game.buildings {
            let k = &self.game.building_kinds[b.kind];
            let (x0, y0) = (b.x * 32 * SUB, b.y * 32 * SUB);
            if px >= x0 && py >= y0 && px < x0 + k.w * 32 * SUB && py < y0 + k.h * 32 * SUB && (b.owner == self.me || self.game.can_see(self.me, Target::Building(b.id))) {
                return Selection::Buildings(vec![b.id]);
            }
        }
        // The unit drawn there, or failing that one whose footprint is near.
        if let Some(id) = self.art.unit_at(&self.game, wx, wy, self.me) {
            return Selection::Units(vec![id]);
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

    /// The player's units in a box (world pixels); if there are none, the
    /// player's buildings that the box touches; and if none of those either,
    /// the enemy's units in it that can be seen. (Henry, 2026-12-07:
    /// "box-selection works on enemy units if the box only contains enemy
    /// units (same as most RTSs)".)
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
        if !mine.is_empty() {
            return Selection::Units(mine);
        }
        let buildings: Vec<u32> = self
            .game
            .buildings
            .iter()
            .filter(|bd| {
                let k = &self.game.building_kinds[bd.kind];
                let (bx0, by0) = (bd.x * 32 * SUB, bd.y * 32 * SUB);
                bd.owner == self.me && bx0 <= r && by0 <= b && bx0 + k.w * 32 * SUB >= l && by0 + k.h * 32 * SUB >= t
            })
            .map(|bd| bd.id)
            .collect();
        if !buildings.is_empty() {
            return Selection::Buildings(buildings);
        }
        let theirs: Vec<u32> = self
            .game
            .world
            .units
            .iter()
            .filter(|u| u.owner != self.me && !u.hidden && u.pos.x >= l && u.pos.x <= r && u.pos.y >= t && u.pos.y <= b && self.game.can_see(self.me, Target::Unit(u.id)))
            .map(|u| u.id)
            .collect();
        if theirs.is_empty() { Selection::None } else { Selection::Units(theirs) }
    }

    /// Everything of the player's of the same kind as what's picked: buildings
    /// anywhere, units in view.
    fn all_like(&self, picked: &Selection, cam: Camera) -> Selection {
        match picked {
            Selection::Buildings(ids) if ids.len() == 1 => {
                let Some(b) = self.game.building(ids[0]).filter(|b| b.owner == self.me) else { return picked.clone() };
                Selection::Buildings(self.game.buildings.iter().filter(|o| o.owner == self.me && o.kind == b.kind).map(|o| o.id).collect())
            }
            Selection::Units(ids) if ids.len() == 1 => {
                let Some(u) = self.game.world.unit(ids[0]).filter(|u| u.owner == self.me) else { return picked.clone() };
                let (l, t) = (cam.x * SUB, cam.y * SUB);
                let (r, b) = (l + VIEW_W * SUB, t + VIEW_H * SUB);
                let kind = u.kind;
                Selection::Units(
                    self.game.world.units.iter().filter(|o| o.owner == self.me && !o.hidden && o.kind == kind && o.pos.x >= l && o.pos.x < r && o.pos.y >= t && o.pos.y < b).map(|o| o.id).collect(),
                )
            }
            _ => picked.clone(),
        }
    }

    /// With Shift held, what's picked is added to the selection, or taken out of it
    /// if it was all in it already. Units and buildings don't mix: picking one
    /// kind with the other selected starts again.
    fn combine(&self, picked: Selection) -> Selection {
        let own = |s: &Selection| -> bool {
            match s {
                Selection::Buildings(ids) => ids.iter().all(|&b| self.game.building(b).is_some_and(|b| b.owner == self.me)),
                Selection::Units(ids) => ids.iter().all(|&u| self.game.world.unit(u).is_some_and(|u| u.owner == self.me)),
                Selection::None => true,
            }
        };
        if !self.shift || !own(&picked) || !own(&self.selection) {
            return picked;
        }
        let merge = |old: &[u32], new: &[u32]| -> Vec<u32> {
            if new.iter().all(|id| old.contains(id)) {
                old.iter().copied().filter(|id| !new.contains(id)).collect()
            } else {
                let mut v = old.to_vec();
                v.extend(new.iter().copied().filter(|id| !old.contains(id)));
                v
            }
        };
        let out = match (&self.selection, &picked) {
            (_, Selection::None) => self.selection.clone(),
            (Selection::Buildings(old), Selection::Buildings(new)) => Selection::Buildings(merge(old, new)),
            (Selection::Units(old), Selection::Units(new)) => Selection::Units(merge(old, new)),
            _ => picked,
        };
        match out {
            Selection::Buildings(v) | Selection::Units(v) if v.is_empty() => Selection::None,
            other => other,
        }
    }

    /// The kinds in the selection, with how many of each, in the order the panel
    /// shows them: most first.
    pub fn makeup(&self) -> Vec<(usize, usize)> {
        let g = &self.game;
        let kinds: Vec<usize> = match &self.selection {
            Selection::Units(ids) => ids.iter().filter_map(|&id| g.world.unit(id)).map(|u| u.kind).collect(),
            Selection::Buildings(ids) => ids.iter().filter_map(|&id| g.building(id)).map(|b| b.kind).collect(),
            Selection::None => Vec::new(),
        };
        let mut counts: Vec<(usize, usize)> = Vec::new();
        for k in kinds {
            match counts.iter_mut().find(|c| c.0 == k) {
                Some(c) => c.1 += 1,
                None => counts.push((k, 1)),
            }
        }
        counts.sort_by_key(|&(k, n)| (std::cmp::Reverse(n), k));
        counts
    }

    /// Where the selection's details go, between the minimap (as wide as the map) and the card.
    fn info_x(&self) -> i32 {
        MINIMAP_X + minimap_size(&self.game.world.map).0.max(MINIMAP_LEAST) + INFO_GAP
    }

    /// Where each kind of the make-up is shown in the panel.
    fn makeup_rect(&self, i: usize) -> (i32, i32, i32, i32) {
        let (col, row) = (i as i32 / MAKEUP_ROWS, i as i32 % MAKEUP_ROWS);
        (self.info_x() + col * MAKEUP_W, VIEW_H + 20 + row * 11, MAKEUP_W - 4, 11)
    }

    /// Narrows the selection to one kind, or with Shift takes that kind out.
    pub fn narrow(&mut self, kind: usize) {
        let g = &self.game;
        let shift = self.shift;
        let keep = |k: usize| (k == kind) != shift;
        self.selection = match &self.selection {
            Selection::Units(ids) => Selection::Units(ids.iter().copied().filter(|&id| g.world.unit(id).is_some_and(|u| keep(u.kind))).collect()),
            Selection::Buildings(ids) => Selection::Buildings(ids.iter().copied().filter(|&id| g.building(id).is_some_and(|b| keep(b.kind))).collect()),
            Selection::None => Selection::None,
        };
        if matches!(&self.selection, Selection::Units(v) | Selection::Buildings(v) if v.is_empty()) {
            self.selection = Selection::None;
        }
    }

    /// Shift and Ctrl, as they are now.
    pub fn set_modifiers(&mut self, shift: bool, ctrl: bool) {
        self.shift = shift;
        self.ctrl = ctrl;
    }

    /// A control group key.
    fn group(&mut self, n: u8) {
        let i = n as usize % GROUPS;
        // What of the selection can go in a group: the player's own.
        let own = match &self.selection {
            Selection::Units(_) => Selection::Units(self.own_selected()),
            Selection::Buildings(_) => Selection::Buildings(self.own_buildings()),
            Selection::None => Selection::None,
        };
        let own = match own {
            Selection::Units(v) | Selection::Buildings(v) if v.is_empty() => Selection::None,
            other => other,
        };
        if self.ctrl {
            self.groups[i] = own;
            self.say(format!("GROUP {n} SET"));
            return;
        }
        if self.shift {
            let joined = match (&self.groups[i], &own) {
                (_, Selection::None) => return,
                (Selection::None, _) => own.clone(),
                (Selection::Units(a), Selection::Units(b)) => Selection::Units(a.iter().chain(b.iter().filter(|x| !a.contains(x))).copied().collect()),
                (Selection::Buildings(a), Selection::Buildings(b)) => Selection::Buildings(a.iter().chain(b.iter().filter(|x| !a.contains(x))).copied().collect()),
                _ => {
                    self.say("A GROUP HOLDS UNITS OR BUILDINGS, NOT BOTH");
                    return;
                }
            };
            self.groups[i] = joined;
            self.say(format!("ADDED TO GROUP {n}"));
            return;
        }
        // Select it, without what's gone.
        let g = &self.game;
        let alive = match &self.groups[i] {
            Selection::Units(v) => Selection::Units(v.iter().copied().filter(|&id| g.world.unit(id).is_some()).collect()),
            Selection::Buildings(v) => Selection::Buildings(v.iter().copied().filter(|&id| g.building(id).is_some()).collect()),
            Selection::None => Selection::None,
        };
        let alive = match alive {
            Selection::Units(v) | Selection::Buildings(v) if v.is_empty() => Selection::None,
            other => other,
        };
        self.groups[i] = alive.clone();
        if alive == Selection::None {
            self.say(format!("GROUP {n} IS EMPTY. CTRL+{n} PUTS THE SELECTION IN IT"));
            return;
        }
        self.placing = None;
        self.selection = alive;
        // Twice quickly: the camera goes there.
        if self.last_group.is_some_and(|(m, t)| m == n && self.ui_tick <= t + DOUBLE) {
            self.look_at = self.selection_center();
        }
        self.last_group = Some((n, self.ui_tick));
    }

    /// The middle of the selection, in world pixels: of its first part, if it's
    /// spread out.
    fn selection_center(&self) -> Option<(i32, i32)> {
        let g = &self.game;
        let points: Vec<(i32, i32)> = match &self.selection {
            Selection::Units(v) => v.iter().filter_map(|&id| g.world.unit(id)).map(|u| (u.pos.x / SUB, u.pos.y / SUB)).collect(),
            Selection::Buildings(v) => v.iter().filter_map(|&id| g.building(id)).map(|b| {
                let c = g.building_center(b);
                (c.x / SUB, c.y / SUB)
            }).collect(),
            Selection::None => Vec::new(),
        };
        let first = *points.first()?;
        // Only those near the first, so a group across the map centres on one place.
        let near: Vec<&(i32, i32)> = points.iter().filter(|p| (p.0 - first.0).abs() < VIEW_W && (p.1 - first.1).abs() < VIEW_H).collect();
        let n = near.len() as i32;
        Some((near.iter().map(|p| p.0).sum::<i32>() / n, near.iter().map(|p| p.1).sum::<i32>() / n))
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
        if self.result.is_some() && inside(end_rect(), (lx, ly)) {
            self.done = true;
            return true;
        }
        if ly >= VIEW_H {
            // A kind in the selection's make-up: narrow to it.
            let makeup = self.makeup();
            if makeup.len() > 1
                && let Some(i) = (0..makeup.len()).find(|&i| inside(self.makeup_rect(i), (lx, ly)))
            {
                self.narrow(makeup[i].0);
                return true;
            }
            let card = self.card();
            for (i, b) in card.iter().enumerate() {
                if inside(button_rect(i), (lx, ly)) {
                    self.press(b);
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
        if let Some(a) = self.aiming.take() {
            self.aimed(a, wx, wy);
        } else if self.placing.is_some() {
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
        let click = (x1 - x0).abs() < 4 && (y1 - y0).abs() < 4;
        let mut picked = if click { self.pick(x0, y0) } else { self.pick_box(x0, y0, x1, y1) };
        if click {
            // A double click, or Ctrl and a click: all of that kind.
            let double = self.last_click.as_ref().is_some_and(|(s, t)| *s == picked && self.ui_tick <= t + DOUBLE);
            self.last_click = Some((picked.clone(), self.ui_tick));
            if double || self.ctrl {
                picked = self.all_like(&picked, cam);
            }
        }
        self.selection = self.combine(picked);
    }

    /// Stops aiming or placing, if either was going on.
    pub fn cancel(&mut self) -> bool {
        self.aiming.take().is_some() || self.placing.take().is_some()
    }

    /// The right button: cancels aiming or placing, or clears the selection.
    pub fn right_down(&mut self) {
        if self.aiming.take().is_none() && self.placing.take().is_none() {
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
                if self.aiming.take().is_none() && self.placing.take().is_none() {
                    if self.selection == Selection::None {
                        // Nothing to cancel: Esc is a way out of the match.
                        self.leave();
                        return true;
                    }
                    self.selection = Selection::None;
                }
            }
            Key::Enter => {
                if self.result.is_none() {
                    return false;
                }
                self.done = true;
            }
            Key::Backspace | Key::Delete => return false,
            Key::Group(n) => self.group(n),
            Key::Letter(c) => {
                let c = c.to_ascii_uppercase();
                let card = self.card();
                let Some(b) = card.iter().find(|b| b.key == c) else { return false };
                self.press(b);
            }
        }
        true
    }

    // ---- Drawing ----

    pub fn draw(&self, fb: &mut Framebuffer, cam: Camera) {
        let g = &self.game;
        let (units, buildings): (&[u32], &[u32]) = match &self.selection {
            Selection::Units(ids) => (ids, &[]),
            Selection::Buildings(ids) => (&[], ids),
            Selection::None => (&[], &[]),
        };
        // (A yard shows both sides.)
        draw_match_selected(fb, g, cam, Some(self.me).filter(|_| !self.unfogged()), &self.art, units, buildings);
        self.draw_level_marks(fb, cam);
        self.draw_marks(fb, cam);
        // The panel is the player's own: no word of the other side.
        fb.fill_rect(0, VIEW_H, VIEW_W, PANEL_H, palette::PANEL);
        draw_panel(fb, &g.world.map, cam, self.art.ground());
        self.draw_minimap(fb, cam);
        self.draw_bar(fb);
        self.draw_hud(fb);
        self.draw_info(fb);
        self.draw_card(fb);
        self.draw_says(fb);
        if self.enemy_open {
            self.draw_enemy(fb);
        }
        if let Some(r) = self.result {
            let (x, y, w, h) = end_rect();
            fb.fill_rect(x, y, w, h, palette::PANEL_DARK);
            fb.rect_outline(x, y, w, h, palette::BAR_BUILD);
            let big = match r {
                Result_::Won => "YOU WIN",
                Result_::Lost => "YOU LOSE",
                Result_::Left => "YOU LEFT",
            };
            crate::font::text_scaled(fb, x + (w - 3 * text_width(big)) / 2, y + 10, big, palette::WHITE, 3);
            // (Only a test match has notes after it.)
            let go = if self.mode == Mode::TestMatch { "ENTER: NOTES" } else { "ENTER: BACK" };
            text(fb, x + (w - text_width(go)) / 2, y + h - 16, go, palette::BAR_BUILD);
        }
        if let Some((m, _)) = self.message.as_ref().filter(|_| !self.yard) {
            let w = text_width(m) + 8;
            let (x, y) = ((VIEW_W - w) / 2, VIEW_H - 24);
            fb.fill_rect(x, y, w, 13, palette::PANEL_DARK);
            text(fb, x + 4, y + 3, m, palette::WHITE);
        }
    }

    /// A level's numbers, under the bar: waves, lives, the hero's level, gates, time left.
    /// Words and numbers only (Henry: "icons and numbers", no sentences).
    pub fn hud_text(&self) -> Option<String> {
        let s = self.script.as_ref()?;
        let hud = s.hud(&self.game);
        let mut parts = Vec::new();
        if let Some((n, of)) = hud.wave {
            parts.push(match of {
                Some(of) => format!("WAVE {n}/{of}"),
                None => format!("WAVE {n}"),
            });
        }
        if let Some(n) = hud.next_wave.filter(|_| hud.left.is_none()) {
            parts.push(format!("NEXT {}:{:02}", n / 60, n % 60));
        }
        if let Some(n) = hud.lives {
            parts.push(format!("LIVES {n}"));
        }
        if let Some((level, xp, next)) = hud.hero {
            parts.push(format!("LEVEL {level}"));
            parts.push(format!("XP {xp}/{next}"));
        }
        if let Some((n, of)) = hud.gate {
            parts.push(format!("GATE {n}/{of}"));
        }
        if let Some(n) = hud.left {
            parts.push(format!("{}:{:02}", n / 60, n % 60));
        }
        (!parts.is_empty()).then(|| parts.join("   "))
    }

    fn draw_hud(&self, fb: &mut Framebuffer) {
        let Some(line) = self.hud_text() else { return };
        let w = text_width(&line) + 12;
        let (x, y) = ((VIEW_W - w) / 2, BAR_H + 3);
        fb.fill_rect(x, y, w, 13, palette::PANEL_DARK);
        fb.rect_outline(x, y, w, 13, palette::TEXT_DIM);
        text(fb, x + 6, y + 3, &line, palette::WHITE);
        // The hero's experience into its level, as a bar under the numbers.
        if let Some((_, xp, next)) = self.script.as_ref().and_then(|s| s.hud(&self.game).hero) {
            fb.fill_rect(x, y + 13, w, 3, palette::BAR_BACK);
            fb.fill_rect(x, y + 13, w * xp.min(next) as i32 / next.max(1) as i32, 3, palette::MANA);
        }
    }

    /// The places a level marks on the map: where runners come in and get out, and the
    /// next gate to fly through.
    fn draw_level_marks(&self, fb: &mut Framebuffer, cam: Camera) {
        use autorts_sim::campaign::Marker;
        let Some(s) = &self.script else { return };
        for (at, kind) in s.markers() {
            let (cx, cy) = (at.x / SUB - cam.x, at.y / SUB - cam.y);
            let (r, color, word) = match kind {
                Marker::Spawn => (20, palette::HP_LOW, "IN"),
                Marker::Exit => (20, palette::HP_LOW, "OUT"),
                Marker::Gate => (72, palette::BAR_BUILD, "GATE"),
            };
            // A ring, pulsing a little so it reads as a mark and not as ground.
            let r = r + (self.ui_tick / 6 % 3) as i32;
            let steps = 8 * r;
            for k in 0..steps {
                let t = k as f32 / steps as f32 * std::f32::consts::TAU;
                let (x, y) = (cx + (r as f32 * t.cos()).round() as i32, cy + (r as f32 * t.sin()).round() as i32);
                if (BAR_H..VIEW_H).contains(&y) && (0..VIEW_W).contains(&x) {
                    fb.set(x, y, color);
                }
            }
            let (tx, ty) = (cx - text_width(word) / 2, cy - 3);
            if (BAR_H..VIEW_H - 8).contains(&ty) && tx > 0 && tx < VIEW_W - text_width(word) {
                text(fb, tx, ty, word, color);
            }
        }
    }

    /// Selection marks, the building being placed, and the box being dragged.
    fn draw_marks(&self, fb: &mut Framebuffer, cam: Camera) {
        let g = &self.game;
        // Automated buildings say so in their corner.
        for bd in g.buildings.iter().filter(|b| b.owner == self.me && self.is_automated(b.id)) {
            let (x, y) = (bd.x * 32 - cam.x + 3, bd.y * 32 - cam.y + 3);
            if x > -40 && x < VIEW_W && y > BAR_H && y < VIEW_H - 10 {
                fb.fill_rect(x - 1, y - 1, text_width("AUTO") + 2, 9, palette::PANEL_DARK);
                text(fb, x, y, "AUTO", palette::BAR_WORK);
            }
        }
        match &self.selection {
            Selection::Buildings(ids) => {
                for bd in ids.iter().filter_map(|&b| g.building(b)) {
                    let k = &g.building_kinds[bd.kind];
                    let (x, y) = (bd.x * 32 - cam.x, bd.y * 32 - cam.y);
                    if y < VIEW_H {
                        fb.rect_outline(x, y, k.w * 32, (k.h * 32).min(VIEW_H - y), palette::SELECT);
                    }
                }
            }
            // The units' rings are drawn under them (`unit_art`).
            Selection::Units(_) | Selection::None => {}
        }
        if let (Some(k), Some((lx, ly))) = (self.placing, self.pointer)
            && ly < VIEW_H
        {
            let (x, y) = self.placement_at(k, lx + cam.x, ly + cam.y);
            let bk = &g.building_kinds[k];
            let ok = self.looks_free(k, x, y) && g.check_build(self.me, k).is_ok();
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

    /// The minimap's fog, the buildings the player remembers under it, and over it the units
    /// and buildings they can see.
    fn draw_minimap(&self, fb: &mut Framebuffer, cam: Camera) {
        let g = &self.game;
        let (mw, mh) = minimap_size(&g.world.map);
        let mark = |fb: &mut Framebuffer, b: &Building| {
            let k = &g.building_kinds[b.kind];
            let c = if b.owner == 1 { palette::BUILDING_1 } else { palette::BUILDING_2 };
            fb.fill_rect(MINIMAP_X + b.x, MINIMAP_Y + b.y, k.w, k.h, c);
        };
        if !self.unfogged() {
            for b in self.art.fog.of(self.me).remembered(g) {
                mark(fb, &b.building);
            }
            for (x, y) in (0..mh).flat_map(|y| (0..mw).map(move |x| (x, y))) {
                fb.set_light(MINIMAP_X + x, MINIMAP_Y + y, self.art.fog.light(self.me, x, y));
            }
            // (The fog isn't over the camera's frame.)
            outline_view(fb, &g.world.map, cam);
        }
        for b in &g.buildings {
            if b.owner != self.me && !g.can_see(self.me, Target::Building(b.id)) {
                continue;
            }
            mark(fb, b);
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
            b.queue.iter().any(|j| matches!(j, Job::Train { kind, .. } if !p.has_supply_for(g.units[*kind].supply2)))
        });
        let secs = g.world.tick / 24;
        // Less what's promised to buildings on the way (Henry, 2026-12-09).
        let (matter, energy) = g.spendable(self.me);
        let line = format!(
            "MATTER {}   ENERGY {}   SUPPLY {}/{}{}   {}:{:02}",
            matter,
            energy,
            half(p.supply_used2),
            half(p.supply_cap2),
            if blocked { " BLOCKED" } else { "" },
            secs / 60,
            secs % 60
        );
        // (With a hero or a squad and nothing to buy, only the clock.)
        let line = if self.script.as_ref().is_some_and(|s| s.level.manual()) { format!("{}:{:02}", secs / 60, secs % 60) } else { line };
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
                Action::Leave => if self.leave_armed > 0 { "LEAVE?" } else { "LEAVE" },
                _ => "+",
            };
            let lit = (a == Action::EnemyUnits && self.enemy_open) || (a == Action::Leave && self.leave_armed > 0);
            text(fb, x + (w - text_width(t)) / 2, y + 3, t, if lit { palette::BAR_BUILD } else { palette::WHITE });
        }
    }

    /// The selection's details, and the tip for the button under the pointer.
    fn draw_info(&self, fb: &mut Framebuffer) {
        let g = &self.game;
        let (x, mut y) = (self.info_x(), VIEW_H + 10);
        let max_chars = ((CARD_X - 8 - self.info_x()) / ADVANCE) as usize;
        let mut line = |fb: &mut Framebuffer, s: &str, c: Index| {
            let s: String = s.chars().take(max_chars).collect();
            text(fb, x, y, &s, c);
            y += 11;
        };
        let pct = |done: u32, total: u32| 100 * done / total.max(1);
        match &self.selection {
            Selection::Buildings(ids) if ids.len() > 1 => {
                let busy: usize = ids.iter().filter_map(|&b| g.building(b)).map(|b| b.active.len()).sum();
                let waiting: usize = ids.iter().filter_map(|&b| g.building(b)).map(|b| b.queue.len()).sum();
                let auto = ids.iter().filter(|&&b| self.is_automated(b)).count();
                let auto = if auto > 0 { format!(", {auto} AUTOMATED") } else { String::new() };
                line(fb, &format!("{} BUILDINGS{auto}, MAKING {busy}, {waiting} WAITING. ORDERS GO TO THE LEAST BUSY.", ids.len()), palette::WHITE);
                self.draw_makeup(fb, |k| g.building_kinds[k].name.to_uppercase(), |_| None);
            }
            Selection::Buildings(ids) => {
                if let Some(bd) = g.building(ids[0]) {
                    let k = &g.building_kinds[bd.kind];
                    line(fb, &k.name.to_uppercase(), palette::WHITE);
                    if self.is_automated(bd.id) {
                        line(fb, "AUTOMATED: THE BOT CHOOSES WHAT IT MAKES", palette::BAR_WORK);
                    }
                    line(fb, &format!("HEALTH {}/{}", bd.hp.max(0) / 1000, k.hp / 1000), palette::TEXT_DIM);
                    if !bd.complete {
                        line(fb, &format!("BUILDING {}%", pct(k.build_ticks - bd.build_ticks_left, k.build_ticks)), palette::BAR_BUILD);
                    }
                    for a in &bd.active {
                        let (name, total) = (g.job_name(bd.kind, &a.job).to_uppercase(), g.job_ticks(bd.kind, &a.job));
                        line(fb, &format!("MAKING {name} {}%", pct(total - a.ticks_left, total)), palette::BAR_WORK);
                    }
                    if !bd.queue.is_empty() {
                        let names: Vec<String> = bd
                            .queue
                            .iter()
                            .map(|j| g.job_name(bd.kind, j).to_uppercase())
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
                        // (Not a hero or a squad, which are the player's to order.)
                        if !self.manual {
                            line(fb, "THE BOT CONTROLS IT", palette::TEXT_DIM);
                        }
                    } else {
                        line(fb, "THE ENEMY'S", palette::BAR_BUILD);
                    }
                    for l in unit_stats(g, u.owner, u.kind) {
                        line(fb, &l, palette::TEXT_DIM);
                    }
                } else {
                    line(fb, &format!("{} SELECTED. CLICK A KIND TO KEEP ONLY THOSE, SHIFT-CLICK TO DROP THEM.", ids.len()), palette::WHITE);
                    // Each kind's health, all together.
                    let health = |k: usize| -> Option<u32> {
                        let (mut hp, mut max) = (0i64, 0i64);
                        for &id in ids.iter() {
                            if let (Some(u), Some(f)) = (g.world.unit(id), g.fighter(id))
                                && u.kind == k
                            {
                                hp += f.hp.max(0);
                                max += g.max_hp(k);
                            }
                        }
                        (max > 0).then(|| (100 * hp / max) as u32)
                    };
                    self.draw_makeup(fb, |k| g.world.kinds[k].name.to_uppercase(), health);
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
                text(fb, self.info_x(), VIEW_H + PANEL_H - 14, &s, if b.blocked.is_some() { palette::BAR_BUILD } else { palette::WHITE });
            }
        }
    }

    /// The selection's make-up: each kind, how many, and (for units) their health.
    fn draw_makeup(&self, fb: &mut Framebuffer, name: impl Fn(usize) -> String, health: impl Fn(usize) -> Option<u32>) {
        let makeup = self.makeup();
        let shown = (MAKEUP_ROWS * ((CARD_X - 8 - self.info_x()) / MAKEUP_W)) as usize;
        for (i, &(k, n)) in makeup.iter().enumerate().take(shown) {
            let (x, y, w, h) = self.makeup_rect(i);
            if i + 1 == shown && makeup.len() > shown {
                text(fb, x, y, &format!("AND {} MORE KINDS", makeup.len() - i), palette::TEXT_DIM);
                break;
            }
            if self.pointer.is_some_and(|p| inside((x - 2, y - 2, w, h), p)) {
                fb.fill_rect(x - 2, y - 2, w, h, palette::PANEL_LIGHT);
            }
            let mut s = format!("{n} {}", name(k));
            if let Some(pc) = health(k) {
                s += &format!(" {pc}%");
            }
            let s: String = s.chars().take(((MAKEUP_W - 6) / ADVANCE) as usize).collect();
            text(fb, x, y, &s, palette::TEXT_DIM);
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
            let chosen = self.chosen(&b.action);
            let bg = if chosen { palette::BAR_WORK } else if hover { palette::PANEL_LIGHT } else { palette::PANEL_DARK };
            fb.fill_rect(x, y, w, h, bg);
            fb.rect_outline(x, y, w, h, if b.blocked.is_some() { palette::PANEL } else { palette::TEXT_DIM });
            let c = if b.blocked.is_some() { palette::TEXT_DIM } else { palette::WHITE };
            // (A worker's two buttons, for matter and for energy, keep their words.)
            let as_card = self.mode == Mode::Draft
                && match &b.action {
                    Action::Train(uk, None) => self.draw_card_small(fb, (x, y, w, h), *uk, b.blocked.is_some()),
                    Action::Research(id) => self.draw_research_small(fb, (x, y, w, h), id, b.blocked.is_some()),
                    Action::Change(k) => {
                        let drawn = self.draw_card_small(fb, (x, y, w, h), *k, b.blocked.is_some());
                        if drawn {
                            crate::card::symbol(fb, x + 34, y + h - 11, crate::card::TURN, [c; 3]);
                        }
                        drawn
                    }
                    _ => false,
                };
            if !as_card {
                for (n, l) in b.label.lines().enumerate() {
                    text(fb, x + 3, y + 4 + 11 * n as i32, l, c);
                }
            }
            if let (Mode::Draft, Action::Place(k)) = (self.mode, &b.action) {
                // The rarity it opens, as its gems.
                let mine = &self.game.factions[self.game.player(self.me).faction];
                if let Some(r) = autorts_sim::cards::opens(mine, &self.game.building_kinds[*k].id) {
                    let metal = if b.blocked.is_some() { palette::TEXT_DIM } else { crate::card::rarity_colours(r).0 };
                    for n in 0..crate::card::gems(r) {
                        crate::card::symbol(fb, x + 3 + n * 8, y + h - 10, crate::card::GEM, [metal, metal, c]);
                    }
                }
            }
            let k = b.key.to_string();
            text(fb, x + w - 3 - text_width(&k), y + h - 10, &k, palette::BAR_BUILD);
        }
    }
}

impl Play {
    /// What the card on the button under the pointer does, over the foot of the map.
    fn draw_says(&self, fb: &mut Framebuffer) {
        use crate::describe;
        let Some(p) = self.pointer.filter(|_| self.mode == Mode::Draft) else { return };
        let Some(action) = self.card().iter().enumerate().find(|(i, _)| inside(button_rect(*i), p)).map(|(_, b)| b.action.clone()) else { return };
        let g = &self.game;
        let mine = &g.factions[g.player(self.me).faction];
        let lines = match action {
            Action::Train(uk, None) | Action::Change(uk) => mine.units.iter().find(|u| u.id == g.world.kinds[uk].id).map_or(Vec::new(), |u| describe::unit_lines(u, mine)),
            // (What has to stand first is said by the button's tip.)
            Action::Research(id) => autorts_sim::cards::Study::of(&id).map_or(Vec::new(), |s| describe::research_lines(&s, None)),
            _ => return,
        };
        describe::draw(fb, VIEW_H - 4 - describe::strip_height(lines.len()), &lines, describe::On::Dark);
    }

    /// A research card small, on the button that starts it: a frame in the colour of who it
    /// helps, the symbols of what it raises, and its price; once it's done, its rarity's gems
    /// where the price was. False if the research is from no card.
    fn draw_research_small(&self, fb: &mut Framebuffer, (x, y, w, h): (i32, i32, i32, i32), id: &str, blocked: bool) -> bool {
        use crate::card;
        use autorts_sim::cards::{self, Reach, Study};
        let Some(s) = Study::of(id) else { return false };
        let k = s.kind();
        let (main, shade) = match k.reach {
            Reach::Adjective => cards::cards().palette(&s.who).map_or(card::STONE, card::frame_colours),
            Reach::Family => card::STONE,
            Reach::Everyone if self.me == 1 => (palette::UNIT_1, palette::BUILDING_1),
            Reach::Everyone => (palette::UNIT_2, palette::BUILDING_2),
        };
        fb.rect_outline(x, y, w, h, if blocked { shade } else { main });
        let (ax, ay, aw, ah) = (x + 2, y + 2, 30, h - 4);
        fb.fill_rect(ax, ay, aw, ah, shade);
        let arts: Vec<card::Art> = card::study_raises(&s).iter().map(|r| r.0).collect();
        card::big_symbols(fb, &arts, (ax + aw / 2, ay + ah / 2), if arts.len() > 1 { 1 } else { 2 }, [palette::WHITE, palette::TEXT_DIM, palette::WHITE]);
        if self.game.player(self.me).research.contains_key(id) {
            let (metal, dark) = card::rarity_colours(k.rarity);
            for n in 0..card::gems(k.rarity) {
                card::symbol(fb, x + 35 + n * 8, y + 4, card::GEM, [metal, dark, palette::WHITE]);
            }
            return true;
        }
        let c = if blocked { palette::TEXT_DIM } else { palette::WHITE };
        card::symbol(fb, x + 34, y + 2, card::CRYSTAL, if blocked { [palette::TEXT_DIM; 3] } else { card::MATTER_COLOURS });
        text(fb, x + 44, y + 3, &k.cost.matter.to_string(), c);
        true
    }

    /// A unit's card small, on the button that trains it: a frame in its palette's colour,
    /// its picture as it's drawn in the match, and its price. False if the unit has no
    /// picture to show.
    fn draw_card_small(&self, fb: &mut Framebuffer, (x, y, w, h): (i32, i32, i32, i32), uk: usize, blocked: bool) -> bool {
        use crate::card;
        use autorts_sim::data::Movement;
        let g = &self.game;
        let fi = g.player(self.me).faction;
        let Some(u) = g.factions[fi].units.iter().find(|u| u.id == g.world.kinds[uk].id) else { return false };
        let flies = u.movement.contains(&Movement::Fly) && !u.movement.contains(&Movement::Walk);
        let Some(pic) = card::portrait(&u.sprite, flies) else { return false };
        let (main, shade) = crate::colors::skin_entries(u.skin.as_deref());
        fb.rect_outline(x, y, w, h, if blocked { shade } else { main });
        let (ax, ay, aw, ah) = (x + 2, y + 2, 30, h - 4);
        fb.fill_rect(ax, ay, aw, ah, palette::BLACK);
        // (One taller than the window, from its top down.)
        let cy = if pic.h as i32 > ah { ay + pic.h as i32 / 2 } else { ay + ah / 2 };
        card::blit(fb, pic, self.art.table_of(uk, self.me), (ax + aw / 2, cy), 1, (ax, ay, ax + aw, ay + ah));
        let c = if blocked { palette::TEXT_DIM } else { palette::WHITE };
        let matter = if blocked { [palette::TEXT_DIM; 3] } else { card::MATTER_COLOURS };
        let energy = if blocked { [palette::TEXT_DIM; 3] } else { card::ENERGY_COLOURS };
        card::symbol(fb, x + 34, y + 2, card::CRYSTAL, matter);
        text(fb, x + 44, y + 3, &u.cost.matter.to_string(), c);
        if u.cost.energy > 0 {
            card::symbol(fb, x + 34, y + 12, card::BOLT, energy);
            text(fb, x + 44, y + 13, &u.cost.energy.to_string(), c);
        }
        true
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
        fn new(faction: TestFaction) -> Player {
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
                        // (Nor where a worker's on its way to build something else.)
                        let clear = clear && !g.tasks.values().any(|t| matches!(t, autorts_sim::game::Task::Build { kind, x: bx, y: by, .. } if {
                            let o = &g.building_kinds[*kind];
                            x <= bx + o.w && *bx <= x + bk.w && y <= by + o.h && *by <= y + bk.h
                        }));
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

    /// Every map's fog can be drawn (the tallest map's minimap runs off the screen).
    #[test]
    fn every_maps_fog_draws() {
        for (name, ..) in autorts_sim::game::MAPS {
            let team = |f| Team::Test(f);
            let setup = Play::on_map(Play::setup(team(TestFaction::Terran), 1, team(TestFaction::Zerg), BOT, 7), name);
            let play = Play::from_setup(Mode::TestMatch, setup, 1, None).unwrap();
            let cam = play.start_camera();
            let mut p = Player { play, cam };
            p.wait(1);
            let mut fb = Framebuffer::new();
            p.play.draw(&mut fb, p.cam);
            let map = &p.play.game.world.map;
            p.play.draw(&mut fb, Camera { x: map.width_px() - VIEW_W, y: map.height_px() - VIEW_H });
            assert!(fb.light.contains(&crate::fog::UNSEEN), "{name}");
        }
    }

    /// What the player hasn't seen doesn't show in where a building seems able to go, nor in
    /// what's selected.
    #[test]
    fn placing_and_selecting_give_nothing_away() {
        let mut p = Player::new(TestFaction::Terran);
        p.wait(5);
        let depot = p.kind("supply_depot");
        let halls: Vec<(u8, u32, i32, i32)> = p.play.game.buildings.iter().map(|b| (b.owner, b.id, b.x, b.y)).collect();
        for &(owner, _, x, y) in &halls {
            assert!(!p.play.game.can_place(1, depot, x, y));
            assert_eq!(p.play.looks_free(depot, x, y), owner != 1, "player {owner}'s hall");
        }
        let id = |owner| halls.iter().find(|h| h.0 == owner).unwrap().1;
        for (owner, kept) in [(1, true), (2, false)] {
            p.play.selection = Selection::Buildings(vec![id(owner)]);
            p.wait(1);
            assert_eq!(p.play.selection != Selection::None, kept, "player {owner}'s hall");
        }
    }

    /// The minimap shows the whole map from the start, dim where the player hasn't been, with
    /// nothing of the enemy's on it.
    #[test]
    fn the_minimap_shows_the_map_and_not_the_enemy() {
        let mut p = Player::new(TestFaction::Terran);
        p.wait(20);
        let mut fb = Framebuffer::new();
        p.play.draw(&mut fb, p.cam);
        let g = &p.play.game;
        let enemy = g.buildings.iter().find(|b| b.owner != p.play.me).unwrap();
        let own = g.buildings.iter().find(|b| b.owner == p.play.me).unwrap();
        let at = |b: &Building| (MINIMAP_Y + b.y + 1) as usize * crate::present::FB_W + (MINIMAP_X + b.x + 1) as usize;
        assert_eq!(fb.light[at(own)], crate::present::LIT);
        assert_eq!(fb.light[at(enemy)], crate::fog::UNSEEN);
        let mut bare = Framebuffer::new();
        draw_panel(&mut bare, &g.world.map, p.cam, p.play.art.ground());
        assert_eq!((fb.px[at(enemy)], fb.ground[at(enemy)]), (bare.px[at(enemy)], bare.ground[at(enemy)]));
        assert!(fb.shown(&p.play.art.palette(), at(enemy)) != 0);
        // Seen once, it stays there, under the fog.
        let (spot, tile) = (at(enemy), (enemy.x, enemy.y - 2));
        let me = p.play.me;
        let scout = autorts_sim::fights::place(&mut p.play.game, me, "scv", 1, tile)[0];
        p.wait(20);
        p.play.game.world.units.retain(|u| u.id != scout);
        p.wait(20);
        p.play.draw(&mut fb, p.cam);
        assert_eq!((fb.px[spot], fb.light[spot]), (palette::BUILDING_2, crate::fog::REMEMBERED));
    }

    #[test]
    fn a_whole_opening_by_mouse_alone_paused_and_unpaused() {
        let mut p = Player::new(TestFaction::Terran);
        // Pause, and do the first orders while paused.
        p.click_bar(Action::Pause);
        assert!(p.play.paused);
        let (cc, at) = p.building_at("command_center");
        p.click_world(at.0, at.1);
        assert_eq!(p.play.selection, Selection::Buildings(vec![cc]));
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
            // (What the screen shows: the matter not yet promised to a building
            // a worker is on its way to start.)
            let m = p.play.game.spendable(1).0;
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
        // (Within forty seconds. Twenty was enough for a first load until the
        // enemy's scout came by on another path, 2026-12-13: now the worker is
        // called off for ten seconds to see to it, as any worker near it is.)
        for _ in 0..8 {
            p.wait(5);
            if p.play.game.player(1).gathered_energy_milli > 0 {
                break;
            }
        }
        assert!(p.play.game.player(1).gathered_energy_milli > 0, "energy is coming in");

        // A Marine from the Barracks, by key, at double speed.
        p.play.key(Key::Faster);
        p.play.key(Key::Faster);
        assert_eq!(SPEEDS[p.play.speed], 200);
        // (As soon as it's up: with nobody to defend it the base doesn't last long.)
        for _ in 0..30 {
            if p.count("barracks", true) > 0 {
                break;
            }
            p.wait(1);
        }
        let (_, at) = p.building_at("barracks");
        p.click_world(at.0, at.1);
        let marine = p.play.game.world.kind_index("marine").unwrap();
        let key = p.play.card().iter().find(|b| b.action == Action::Train(marine, None)).unwrap().key;
        assert!(p.play.key(Key::Letter(key)));
        p.wait(20);
        assert!(p.play.game.world.units.iter().any(|u| u.owner == 1 && u.kind == marine));

        // Leaving: Esc clears the selection, then asks, then leaves.
        assert!(p.play.key(Key::Cancel));
        assert_eq!(p.play.selection, Selection::None);
        assert!(p.play.key(Key::Cancel));
        assert_eq!(p.play.result, None, "asked first");
        assert!(p.play.key(Key::Cancel));
        assert_eq!((p.play.result, p.play.done), (Some(Result_::Left), true));
        let tick = p.play.game.world.tick;
        p.wait(5);
        assert_eq!(p.play.game.world.tick, tick, "over: nothing moves");

        // The whole opening, at its two speeds and with its pauses, replays exactly
        // from what was recorded, and survives being written out and read back.
        let replay = p.play.recorder.replay.clone();
        assert!(replay.entries.len() >= 15, "{} orders", replay.entries.len());
        let end = replay.end.clone().expect("the end is recorded");
        assert_eq!(end.tick, tick);
        assert_eq!(end.hash, autorts_bot::matches::outcome(&p.play.game, None).hash);
        let read = autorts_bot::replay::Replay::parse(&replay.to_text()).unwrap();
        assert_eq!(read, replay);
        let out = read.play_through().unwrap();
        assert_eq!((out.ticks, out.hash), (end.tick, end.hash), "the replay plays out the same");
    }

    /// The start screen has the game's four modes, and apart from them the test match. Each
    /// button goes into its own mode, whose way back is the start screen again.
    #[test]
    fn every_mode_has_its_own_button_and_comes_back() {
        use crate::scene::Scene;
        use crate::screens::{Menu, MenuAction};
        let dir = std::env::temp_dir().join(format!("autorts-test-modes-{}", std::process::id())).join("replays");
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
        std::fs::create_dir_all(&dir).unwrap();
        let buttons = Menu::new(&dir).buttons();
        let modes: Vec<Mode> = buttons.iter().filter_map(|b| if let MenuAction::Go(m) = b.0 { Some(m) } else { None }).collect();
        assert_eq!(modes, [Mode::Campaign, Mode::Draft, Mode::Sockets, Mode::FreeDesign, Mode::TestMatch]);
        // The test match isn't among the game's own.
        assert!(!Mode::GAME.contains(&Mode::TestMatch));
        for (a, r, label, _) in &buttons {
            let MenuAction::Go(m) = a else { continue };
            assert_eq!(label, m.title());
            let mut scene = Scene::menu(dir.clone());
            assert_eq!(scene.mode(), None);
            assert!(scene.screen_click((r.0 + r.2 / 2, r.1 + r.3 / 2)));
            assert!(scene.step(), "{label}");
            assert_eq!(scene.mode(), Some(*m), "{label}");
            match &mut scene {
                Scene::Campaign(c) => c.back = true,
                Scene::Draft(d) => d.back = true,
                Scene::Editor(e) => e.back = true,
                Scene::TestSetup(t) => t.back = true,
                _ => panic!("{label} doesn't start on its first screen"),
            }
            assert!(scene.step(), "{label}");
            assert!(matches!(scene, Scene::Menu(_)), "{label} doesn't come back");
        }
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    /// Terran and Zerg are for testing, and are loaded only where one of them plays: a drafted
    /// deck's battle has the two decks and nothing else.
    #[test]
    fn a_battle_has_no_test_faction_in_it() {
        use autorts_sim::cards::{self, Deck};
        let decks = [1, 2].map(|s| cards::faction(&Deck::drafted(s)).unwrap());
        let setup = Play::setup(Team::Own(decks[0].to_toml()), 1, Team::Own(decks[1].to_toml()), BOT, 1);
        let play = Play::from_setup(Mode::Draft, setup, 1, None).unwrap();
        let names: Vec<&str> = play.game.factions.iter().map(|f| f.faction.name.as_str()).collect();
        assert_eq!(names, decks.iter().map(|f| f.faction.name.as_str()).collect::<Vec<_>>());
        let test = Play::with_seed(TestFaction::Terran, 1);
        assert_eq!(test.game.factions.iter().map(|f| f.faction.name.as_str()).collect::<Vec<_>>(), ["Terran", "Zerg"]);
    }

    /// Henry's first playtests, end to end: the test match's screen, a match from either start,
    /// leaving it, notes, and that screen again. The replay and the notes are in the folder.
    #[test]
    fn a_test_match_its_notes_and_back() {
        use crate::scene::Scene;
        use crate::screens::{MenuAction, NotesAction, TestAction, TestChoices, TestSetup};

        let dir = std::env::temp_dir().join(format!("autorts-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut scene = Scene::menu(dir.clone());
        let click = |scene: &mut Scene, r: (i32, i32, i32, i32)| assert!(scene.screen_click((r.0 + r.2 / 2, r.1 + r.3 / 2)));
        let Scene::Menu(m) = &scene else { panic!() };
        let test = m.buttons().into_iter().find(|b| b.0 == MenuAction::Go(Mode::TestMatch)).unwrap().1;
        click(&mut scene, test);
        assert!(scene.step(), "on to its screen");
        // Zerg, on the map called fords.
        let Scene::TestSetup(m) = &scene else { panic!() };
        let find = |m: &TestSetup, a: TestAction| m.buttons().into_iter().find(|b| b.0 == a).unwrap().1;
        let (zerg, start) = (find(m, TestAction::Faction(Some(TestFaction::Zerg))), find(m, TestAction::Start));
        let fords = find(m, TestAction::Map(Some("fords")));
        let plain = find(m, TestAction::Terrain(crate::map_art::Look::Plain));
        click(&mut scene, plain);
        click(&mut scene, zerg);
        click(&mut scene, fords);
        click(&mut scene, start);
        assert!(scene.step(), "on to the match");
        let Scene::TestMatch(play, _) = &mut scene else { panic!("not playing") };
        let me = play.me;
        assert_eq!(play.recorder.replay.setup.teams[me as usize - 1], Team::Test(TestFaction::Zerg));
        assert_eq!(play.recorder.replay.setup.bots[2 - me as usize], BOT);
        assert_eq!(play.recorder.replay.setup.bots[me as usize - 1], HUMAN_BOT);
        assert_eq!(play.recorder.replay.setup.map.name(), "fords");
        // Some orders: a Drone, and two workers to energy.
        let (hatch, _) = play.game.buildings.iter().find(|b| b.owner == me).map(|b| (b.id, b.kind)).unwrap();
        play.selection = Selection::Buildings(vec![hatch]);
        let drone = play.game.world.kind_index("drone").unwrap();
        play.act(&Action::Train(drone, Some(Resource::Matter)));
        for _ in 0..24 * 30 {
            scene.step();
        }
        let Scene::TestMatch(play, _) = &mut scene else { panic!() };
        let two: Vec<u32> = play.game.jobs.keys().copied().filter(|id| play.game.world.unit(*id).is_some_and(|u| u.owner == me)).take(2).collect();
        play.selection = Selection::Units(two);
        play.act(&Action::Job(Resource::Energy));
        play.selection = Selection::None;
        let r = bar_buttons().into_iter().find(|b| b.0 == Action::Leave).unwrap().1;
        let cam = play.start_camera();
        play.left_down((r.0 + 5, r.1 + 5), cam);
        play.left_down((r.0 + 5, r.1 + 5), cam);
        assert!(scene.step(), "on to the notes");

        // The notes: 4 for fun, and a line of text.
        let Scene::Notes(notes, _) = &scene else { panic!("no notes") };
        assert!(notes.summary.line().starts_with("YOU LEFT AT 0:30, AS ZERG AGAINST THE BOT ("), "{}", notes.summary.line());
        let four = notes.buttons().into_iter().find(|b| b.0 == NotesAction::Fun(4)).unwrap().1;
        let again = notes.buttons().into_iter().find(|b| b.0 == NotesAction::Again).unwrap().1;
        click(&mut scene, four);
        assert!(scene.takes_text());
        scene.type_text("Drones are fun?");
        assert!(scene.key(Key::Backspace));
        assert!(scene.key(Key::Enter));
        scene.type_text("Yes!");
        click(&mut scene, again);
        assert!(scene.step(), "back to the test match's screen");
        let Scene::TestSetup(m) = &scene else { panic!("not the test match's screen") };
        assert_eq!(m.choices, TestChoices { faction: Some(TestFaction::Zerg), enemy_faction: None, map: Some("fords"), look: crate::map_art::Look::Plain }, "the choices are kept");
        assert_eq!(crate::map_art::look(), crate::map_art::Look::Own, "and no other mode is drawn by them");

        // The files.
        let notes = std::fs::read_to_string(dir.join("match-001.notes.txt")).unwrap();
        assert!(notes.contains("Fun, 1 to 5: 4\n"), "{notes}");
        assert!(notes.contains("Played: Zerg from start"), "{notes}");
        assert!(notes.ends_with("Drones are fun\nYes!\n"), "{notes}");
        let replay = autorts_bot::replay::Replay::load(dir.join("match-001.replay").to_str().unwrap()).unwrap();
        assert_eq!(replay.humans, vec![me]);
        assert_eq!(replay.entries.len(), 2);
        let end = replay.end.clone().unwrap();
        assert_eq!(replay.play_through().unwrap().hash, end.hash);
        // The next match gets the next name.
        assert_eq!(autorts_bot::replay::next_name(&dir), "match-002");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A test match as its screen opens is against the bot, with the player's own units
    /// run as ever, and the bot plays: two minutes in, it has trained workers and built something.
    #[test]
    fn a_test_match_is_against_the_bot() {
        let (setup, me) = crate::screens::TestChoices::default().setup(7);
        assert_eq!(setup.bots[2 - me as usize], BOT);
        assert_eq!(setup.bots[me as usize - 1], HUMAN_BOT);
        let mut play = Play::from_setup(Mode::TestMatch, setup, me, None).expect("the bots exist");
        let them = 3 - me;
        let count = |p: &Play| (p.game.world.units.iter().filter(|u| u.owner == them).count(), p.game.buildings.iter().filter(|b| b.owner == them).count());
        let (units, buildings) = count(&play);
        for _ in 0..24 * 120 {
            play.step();
        }
        let (units_now, buildings_now) = count(&play);
        assert!(units_now > units && buildings_now > buildings, "{units} to {units_now} units, {buildings} to {buildings_now} buildings");
    }

    /// The test match's screen offers every map of the game's by name, and any of them
    /// at random, which is how it opens (Henry, 2026-12-12, of the six drawn
    /// that day: "I think we should keep them all until we discover strong
    /// evidence against one"). The row fits on the screen, and no button lies
    /// on another. A map chosen is the map the match is on, and the match's
    /// summary and its notes say which.
    #[test]
    fn the_test_match_offers_every_map() {
        use crate::present::FB_W;
        use crate::screens::{Notes, TestAction, TestChoices, TestSetup};
        use autorts_bot::matches::MapChoice;
        use autorts_sim::game::MAPS;
        let mut menu = TestSetup::new(std::path::Path::new("."), TestChoices::default());
        let maps: Vec<_> = menu.buttons().into_iter().filter_map(|(a, r, label, chosen)| if let TestAction::Map(m) = a { Some((m, r, label, chosen)) } else { None }).collect();
        assert_eq!(maps.iter().map(|m| m.0).collect::<Vec<_>>(), std::iter::once(None).chain(MAPS.iter().map(|m| Some(m.0))).collect::<Vec<_>>());
        assert_eq!(maps.iter().filter(|m| m.3).map(|m| m.0).collect::<Vec<_>>(), [None], "left to chance as it opens");
        assert_eq!(maps.iter().map(|m| m.2.as_str()).collect::<Vec<_>>(), ["RANDOM", "DEMO", "BACK DOOR", "TWO FRONTS", "MESA", "FORDS", "CANYON", "CAUSEWAYS"]);
        for (_, (x, _, w, _), label, _) in &maps {
            assert!(crate::font::text_width(label) + 8 <= *w, "{label} doesn't fit its button");
            assert!(x + w <= FB_W as i32 - 8, "{label} runs off the screen");
        }
        let all = menu.buttons();
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                let (r, q) = (a.1, b.1);
                assert!(r.0 + r.2 <= q.0 || q.0 + q.2 <= r.0 || r.1 + r.3 <= q.1 || q.1 + q.3 <= r.1, "{} lies on {}", a.2, b.2);
            }
        }
        // Left to chance, every map comes up. Chosen, it's the one.
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..200 {
            seen.insert(TestChoices::default().setup(seed).0.map.name().to_string());
        }
        assert_eq!(seen.len(), MAPS.len(), "{seen:?}");
        menu.act(&TestAction::Map(Some("mesa")));
        assert_eq!(menu.buttons().into_iter().filter(|b| b.3 && matches!(b.0, TestAction::Map(_))).map(|b| b.2).collect::<Vec<_>>(), ["MESA"]);
        for seed in 0..10 {
            assert_eq!(menu.choices.setup(seed).0.map, MapChoice::Named("mesa".into()));
        }
        // The terrain row chooses how the maps are drawn: each in its own tileset as it opens.
        use crate::map_art::{Look, Theme, look};
        let terrain = |menu: &TestSetup| menu.buttons().into_iter().filter_map(|(a, _, label, chosen)| if let TestAction::Terrain(l) = a { Some((l, label, chosen)) } else { None }).collect::<Vec<_>>();
        assert_eq!(terrain(&menu).iter().map(|t| t.1.as_str()).collect::<Vec<_>>(), ["EACH MAP'S OWN", "MOON", "PREHISTORIC", "CAVE", "ARENA", "PLAIN TILES"]);
        assert_eq!(terrain(&menu).iter().filter(|t| t.2).map(|t| t.0).collect::<Vec<_>>(), [Look::Own]);
        menu.act(&TestAction::Terrain(Look::All(Theme::Moon)));
        assert_eq!(menu.choices.look, Look::All(Theme::Moon));
        assert_eq!(look(), Look::Own, "every other mode's maps are drawn as they were");
        assert_eq!(terrain(&menu).iter().filter(|t| t.2).map(|t| t.1.as_str()).collect::<Vec<_>>(), ["MOON"]);
        menu.act(&TestAction::Terrain(Look::Own));
        // And the match says where it was played.
        let (setup, me) = menu.choices.setup(3);
        let play = Play::from_setup(Mode::TestMatch, setup, me, None).expect("the bots exist");
        assert!(play.summary().line().ends_with(" ON MESA"), "{}", play.summary().line());
        let notes = Notes::new(play.summary(), std::path::Path::new("."));
        assert!(notes.file_text().contains("\nMap: mesa\n"), "{}", notes.file_text());
    }

    /// Which start the player gets is left to chance, and so is a faction chosen
    /// as random; a faction chosen isn't.
    #[test]
    fn starts_are_left_to_chance() {
        use crate::screens::TestChoices;
        let fixed = TestChoices { faction: Some(TestFaction::Terran), enemy_faction: Some(TestFaction::Zerg), map: Some("demo"), ..TestChoices::default() };
        let mut starts = [0; 2];
        for seed in 0..40 {
            let (setup, me) = fixed.setup(seed);
            starts[me as usize - 1] += 1;
            assert_eq!(setup.teams[me as usize - 1], Team::Test(TestFaction::Terran));
            assert_eq!(setup.teams[2 - me as usize], Team::Test(TestFaction::Zerg));
            assert_eq!(setup.bots[me as usize - 1], HUMAN_BOT);
            assert_eq!(setup.bots[2 - me as usize], BOT);
        }
        assert!(starts[0] >= 10 && starts[1] >= 10, "{starts:?}");
        let random = TestChoices { faction: None, enemy_faction: None, map: Some("demo"), ..TestChoices::default() };
        let mut kinds = std::collections::BTreeSet::new();
        for seed in 0..40 {
            let (setup, _) = random.setup(seed);
            kinds.insert(setup.teams.map(|t| t.name()));
        }
        assert_eq!(kinds.len(), 4, "every pairing comes up");
    }

    #[test]
    fn buttons_say_why_they_cant_be_used() {
        let p = Player::new(TestFaction::Terran);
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
        let mut p = Player::new(TestFaction::Zerg);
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
        for faction in TestFaction::ALL {
            let mut p = Player::new(faction);
            p.wait(2);
            let enemy_home = {
                let (x, y) = p.play.game.start_tile(2).unwrap();
                Pos::tile_center(x + 2, y + 1)
            };
            // A worker at work that isn't behind another where it stands.
            let (g, art) = (&p.play.game, &p.play.art);
            let (id, at) = g
                .world
                .units
                .iter()
                .find(|u| u.owner == 1 && !u.hidden && g.jobs.contains_key(&u.id) && art.unit_at(g, u.pos.x / SUB, u.pos.y / SUB, 1).is_none_or(|o| o == u.id))
                .map(|u| (u.id, u.pos))
                .unwrap();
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
        let mut p = Player::new(TestFaction::Zerg);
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
        let g = Game::test_match(&[TestFaction::Terran, TestFaction::Zerg]);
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

    /// Somewhere near the player's start where a building of this kind fits, with
    /// room around it.
    fn open_spot(g: &Game, kind: usize) -> (i32, i32) {
        let (sx, sy) = g.start_tile(1).unwrap();
        let fits = |x: i32, y: i32| (-2..=2).all(|oy| (-2..=2).all(|ox| g.can_place(1, kind, x + ox, y + oy)));
        (0..20).flat_map(|d| [(sx + 10 + d, sy + 2), (sx + 2, sy + 10 + d), (sx + 10 + d, sy + 10)]).find(|&(x, y)| fits(x, y)).expect("room for it")
    }

    /// Henry's wishlist: several buildings selected at once, with orders spread
    /// across them. A double click selects every building of a kind, a Shift-click
    /// takes one out again, and a box round buildings (and no units) selects them.
    #[test]
    fn orders_for_several_buildings_go_to_the_least_busy() {
        let mut p = Player::new(TestFaction::Terran);
        p.wait(1);
        let cc = p.kind("command_center");
        let (x, y) = open_spot(&p.play.game, cc);
        let second = p.play.game.add_building(cc, 1, x, y, true);
        let first = p.play.game.buildings.iter().find(|b| b.owner == 1 && b.kind == cc && b.id != second).unwrap().id;
        // A double click on the new one: both.
        let center = |g: &Game, b: u32| {
            let c = g.building_center(g.building(b).unwrap());
            (c.x / SUB, c.y / SUB)
        };
        let (cx, cy) = center(&p.play.game, second);
        p.click_world(cx, cy);
        assert_eq!(p.play.selection, Selection::Buildings(vec![second]));
        p.click_world(cx, cy);
        let Selection::Buildings(mut both) = p.play.selection.clone() else { panic!() };
        both.sort();
        assert_eq!(both, vec![first.min(second), first.max(second)]);
        assert!(p.play.makeup() == vec![(cc, 2)]);
        // Four SCVs: two each, the least busy first.
        let scv = p.play.game.world.kind_index("scv").unwrap();
        p.play.game.players[0].matter_milli += 1_000_000;
        let before = p.play.recorder.replay.entries.len();
        for _ in 0..4 {
            p.click_button(Action::Train(scv, Some(Resource::Matter)));
        }
        let to: Vec<u32> = p.play.recorder.replay.entries[before..]
            .iter()
            .map(|e| match e.command {
                Command::Train { building, .. } => building,
                _ => panic!(),
            })
            .collect();
        assert_eq!(to.iter().filter(|&&b| b == first).count(), 2, "{to:?}");
        assert_eq!(to.iter().filter(|&&b| b == second).count(), 2, "{to:?}");
        // Shift-click the new one: it's taken out.
        p.wait(1);
        p.play.set_modifiers(true, false);
        p.click_world(cx, cy);
        p.play.set_modifiers(false, false);
        assert_eq!(p.play.selection, Selection::Buildings(vec![first]));
        // A box round the new one alone, where no units are.
        p.wait(1);
        let (kw, kh) = (p.play.game.building_kinds[cc].w * 32, p.play.game.building_kinds[cc].h * 32);
        let (bx, by) = (x * 32 - 4, y * 32 - 4);
        p.look_at(bx + kw / 2, by + kh / 2);
        let cam = p.cam;
        let units_there = p.play.game.world.units.iter().any(|u| u.owner == 1 && (u.pos.x / SUB) >= bx && (u.pos.x / SUB) <= bx + kw + 8 && (u.pos.y / SUB) >= by && (u.pos.y / SUB) <= by + kh + 8);
        assert!(!units_there, "the new one is out of the way");
        assert!(p.play.left_down((bx - cam.x, by - cam.y), cam));
        p.play.left_up((bx + kw + 8 - cam.x, by + kh + 8 - cam.y), cam);
        assert_eq!(p.play.selection, Selection::Buildings(vec![second]));
    }

    /// Henry's wishlist: what a selection of several units is made of, shown in the
    /// panel, where a click on a kind keeps only those and a Shift-click drops them.
    #[test]
    fn the_panel_shows_what_a_selection_is_made_of() {
        let mut p = Player::new(TestFaction::Terran);
        p.wait(1);
        let (marine, scv) = (p.play.game.world.kind_index("marine").unwrap(), p.play.game.world.kind_index("scv").unwrap());
        let (sx, sy) = p.play.game.start_tile(1).unwrap();
        let at = Pos::tile_center(sx + 3, sy + 6);
        let marines: Vec<u32> = (0..3).map(|i| p.play.game.spawn_unit(1, marine, Pos::new(at.x + i * 12 * SUB, at.y))).collect();
        let scvs: Vec<u32> = p.play.game.world.units.iter().filter(|u| u.owner == 1 && u.kind == scv).map(|u| u.id).collect();
        let mut all = scvs.clone();
        all.extend(&marines);
        p.play.selection = Selection::Units(all);
        assert_eq!(p.play.makeup(), vec![(scv, scvs.len()), (marine, 3)]);
        // Shift-click the Marines' line: they're dropped.
        let (x, y, w, h) = p.play.makeup_rect(1);
        p.play.set_modifiers(true, false);
        assert!(p.play.left_down((x + w / 2, y + h / 2), p.cam));
        p.play.set_modifiers(false, false);
        assert_eq!(p.play.selection, Selection::Units(scvs.clone()));
        // Back, and a click keeps only them.
        let mut all = scvs.clone();
        all.extend(&marines);
        p.play.selection = Selection::Units(all);
        assert!(p.play.left_down((x + w / 2, y + h / 2), p.cam));
        assert_eq!(p.play.selection, Selection::Units(marines.clone()));
        // The workers' buttons go with the workers: Marines alone can only scout.
        assert!(p.play.card().iter().all(|b| b.action == Action::Scout));
    }

    /// Henry, 2026-12-07: "units show their basic stats when you have one unit
    /// selected, and box-selection works on enemy units if the box only
    /// contains enemy units (same as most RTSs)".
    #[test]
    fn one_unit_shows_its_numbers_and_a_box_of_only_enemies_selects_them() {
        let mut p = Player::new(TestFaction::Terran);
        p.wait(1);
        let k = |p: &Player, id: &str| p.play.game.world.kind_index(id).unwrap();
        let (marine, zergling) = (k(&p, "marine"), k(&p, "zergling"));
        let (sx, sy) = p.play.game.start_tile(1).unwrap();
        let at = Pos::tile_center(sx + 3, sy + 6);
        let mine = p.play.game.spawn_unit(1, marine, at);
        let theirs: Vec<u32> = (0..3).map(|i| p.play.game.spawn_unit(2, zergling, Pos::new(at.x + (60 + i * 14) * SUB, at.y))).collect();
        p.wait(1);
        let pos = |p: &Player, id: u32| p.play.game.world.unit(id).map(|u| (u.pos.x / SUB, u.pos.y / SUB)).unwrap();
        let drag = |p: &mut Player, (x0, y0): (i32, i32), (x1, y1): (i32, i32)| {
            p.look_at((x0 + x1) / 2, (y0 + y1) / 2);
            let l = |x: i32, y: i32| (x - p.cam.x, y - p.cam.y);
            assert!(p.play.left_down(l(x0, y0), p.cam));
            p.play.left_up(l(x1, y1), p.cam);
        };
        // A box round the enemy's units alone selects them, and the card has
        // nothing for them.
        let (xs, ys): (Vec<i32>, Vec<i32>) = theirs.iter().map(|&id| pos(&p, id)).unzip();
        let (l, r, t, b) = (xs.iter().min().unwrap() - 8, xs.iter().max().unwrap() + 8, ys.iter().min().unwrap() - 8, ys.iter().max().unwrap() + 8);
        drag(&mut p, (l, t), (r, b));
        let mut got = match &p.play.selection {
            Selection::Units(ids) => ids.clone(),
            other => panic!("{other:?}"),
        };
        got.sort();
        assert_eq!(got, theirs);
        assert!(p.play.card().is_empty(), "{:?}", p.play.card());
        // With one of the player's own in the box, it's the player's alone.
        let (mx, my) = pos(&p, mine);
        drag(&mut p, (l.min(mx - 8), t.min(my - 8)), (r.max(mx + 8), b.max(my + 8)));
        assert_eq!(p.play.selection, Selection::Units(vec![mine]));
        // One unit's numbers, with its owner's research counted.
        assert_eq!(unit_stats(&p.play.game, 1, marine), vec!["SPEED 2.98   SIGHT 7", "DEFENSE: MELEE 0%, RANGED 0%, SPECIAL 20%", "RANGED 6 EVERY 0.63S, RANGE 4, HITS BOTH"]);
        p.play.game.players[0].research.insert("infantry_weapons".into(), 2);
        p.play.game.players[0].research.insert("infantry_armor".into(), 1);
        let after = unit_stats(&p.play.game, 1, marine);
        assert_eq!(after[1], "DEFENSE: MELEE 10%, RANGED 10%, SPECIAL 30%");
        assert_eq!(after[2], "RANGED 8 EVERY 0.63S, RANGE 4, HITS BOTH");
        assert_eq!(unit_stats(&p.play.game, 2, marine)[2], "RANGED 6 EVERY 0.63S, RANGE 4, HITS BOTH", "the enemy's research is its own");
        // An enemy unit that goes out of sight leaves the selection.
        p.play.selection = Selection::Units(theirs.clone());
        let far = Pos::tile_center(sx + 40, sy + 40);
        p.play.game.world.units.iter_mut().find(|u| u.id == theirs[0]).unwrap().pos = far;
        p.wait(1);
        let Selection::Units(left) = &p.play.selection else { panic!("{:?}", p.play.selection) };
        assert!(!left.contains(&theirs[0]) && left.len() < 3, "{left:?}");
    }

    /// Henry, 2026-12-07: "buildings can become other buildings by researching
    /// an upgrade". The building's card has a button for it; the building goes
    /// on making what it made; the order is in the replay.
    #[test]
    fn a_building_upgrades_from_its_button() {
        use autorts_sim::edit::{add_upgrade, minimal_kit};
        let mut f = minimal_kit();
        let keep = add_upgrade(&mut f, "base").unwrap();
        let setup = Play::setup(Team::Own(f.to_toml()), 1, Team::Test(TestFaction::Zerg), "idle", 7);
        let play = Play::from_setup(Mode::FreeDesign, setup, 1, None).unwrap();
        let cam = play.start_camera();
        let mut p = Player { play, cam };
        let fi = p.play.game.player(1).faction;
        let (k, worker) = (p.play.game.building_kind_index(fi, &keep).unwrap(), p.play.game.unit_kind_index(fi, "worker").unwrap());
        p.play.game.players[0].matter_milli = 5_000_000;
        let hall = p.play.game.buildings.iter().find(|b| b.owner == 1).unwrap().id;
        p.play.selection = Selection::Buildings(vec![hall]);
        let card = p.play.card();
        let b = card.iter().find(|b| b.action == Action::Upgrade(k)).unwrap_or_else(|| panic!("{card:?}"));
        assert_eq!(b.label, "UPGRADE\nBASE II");
        assert!(b.tip.starts_with("UPGRADE TO BASE II: 400"), "{}", b.tip);
        p.click_button(Action::Upgrade(k));
        // Asked twice, it says it's at it already.
        assert_eq!(p.play.card().iter().find(|b| b.action == Action::Upgrade(k)).unwrap().blocked.as_deref(), Some("UPGRADING"));
        let ticks = p.play.game.building_kinds[k].build_ticks;
        for _ in 0..ticks + 2 {
            p.play.step();
        }
        assert_eq!(p.play.game.building(hall).unwrap().kind, k);
        assert!(p.play.card().iter().any(|b| b.action == Action::Train(worker, Some(Resource::Matter))), "it still makes workers");
        assert!(p.play.recorder.replay.to_text().contains(&format!("upgrade {hall} {keep}")));
    }

    /// Henry's wishlist: control groups. Ctrl and a digit set one, Shift and a digit
    /// add to it, the digit selects it, and the digit twice moves the camera to it.
    /// No button uses W, A, S or D, which move the camera.
    #[test]
    fn control_groups() {
        let mut p = Player::new(TestFaction::Zerg);
        p.wait(1);
        let drones: Vec<u32> = p.play.game.world.units.iter().filter(|u| u.owner == 1 && p.play.game.jobs.contains_key(&u.id)).map(|u| u.id).collect();
        let hatch = p.play.game.buildings.iter().find(|b| b.owner == 1).unwrap().id;
        p.play.selection = Selection::Units(drones[..2].to_vec());
        p.play.set_modifiers(false, true);
        assert!(p.play.key(Key::Group(1)));
        p.play.set_modifiers(false, false);
        p.play.selection = Selection::Units(drones[2..4].to_vec());
        p.play.set_modifiers(true, false);
        assert!(p.play.key(Key::Group(1)));
        // Buildings and units don't mix in a group.
        p.play.selection = Selection::Buildings(vec![hatch]);
        assert!(p.play.key(Key::Group(1)));
        assert!(p.play.message.as_ref().unwrap().0.contains("NOT BOTH"));
        p.play.set_modifiers(false, true);
        assert!(p.play.key(Key::Group(4)));
        p.play.set_modifiers(false, false);
        p.play.selection = Selection::None;
        assert!(p.play.key(Key::Group(1)));
        assert_eq!(p.play.selection, Selection::Units(drones[..4].to_vec()));
        assert_eq!(p.play.look_at, None);
        p.wait(4);
        assert!(p.play.key(Key::Group(4)));
        assert_eq!(p.play.selection, Selection::Buildings(vec![hatch]));
        assert!(p.play.key(Key::Group(4)), "twice quickly");
        let c = p.play.game.building_center(p.play.game.building(hatch).unwrap());
        assert_eq!(p.play.look_at, Some((c.x / SUB, c.y / SUB)));
        assert!(p.play.key(Key::Group(7)));
        assert!(p.play.message.as_ref().unwrap().0.starts_with("GROUP 7 IS EMPTY"));
        // No button takes the camera's keys, whatever is selected.
        for sel in [Selection::None, Selection::Units(drones.clone()), Selection::Buildings(vec![hatch])] {
            p.play.selection = sel;
            assert!(p.play.card().iter().all(|b| !"WASD".contains(b.key)));
        }
    }

    /// Henry's wishlist: "an 'automate this building' button that causes the AI
    /// to take over what a building should produce". Handed over, a Hatchery keeps
    /// making Drones, and Overlords before supply runs out; Barracks make the bot's
    /// army mix. Taken back, they stop. It's in the replay, which plays out the same.
    #[test]
    fn automated_buildings_make_what_the_bot_would() {
        // Zerg: the Hatchery alone.
        let mut p = Player::new(TestFaction::Zerg);
        p.wait(1);
        let hatch = p.play.game.buildings.iter().find(|b| b.owner == 1).unwrap().id;
        let (drone, overlord) = (p.play.game.world.kind_index("drone").unwrap(), p.play.game.world.kind_index("overlord").unwrap());
        let c = p.play.game.building_center(p.play.game.building(hatch).unwrap());
        p.click_world(c.x / SUB, c.y / SUB);
        p.click_button(Action::Automate(true));
        assert!(p.play.is_automated(hatch));
        assert!(p.play.card().iter().any(|b| b.action == Action::Automate(false)), "the button now takes it back");
        let mut capped = 0;
        for _ in 0..4 * 60 {
            p.wait(1);
            let pl = p.play.game.player(1);
            if pl.supply_used2 >= pl.supply_cap2 {
                capped += 1;
            }
        }
        let g = &p.play.game;
        assert!(g.count_units(1, drone) >= 16, "{} drones", g.count_units(1, drone));
        assert!(g.count_units(1, overlord) >= 3, "{} overlords", g.count_units(1, overlord));
        assert!(capped < 30, "supply ran out for {capped} seconds");
        // Taken back: nothing new is started.
        p.click_button(Action::Automate(false));
        assert!(!p.play.is_automated(hatch));
        p.wait(30);
        let bd = p.play.game.building(hatch).unwrap();
        assert!(bd.active.is_empty() && bd.queue.is_empty());
        // The replay has both orders and plays out the same.
        p.play.close();
        let replay = p.play.recorder.replay.clone();
        let texts: Vec<String> = replay.entries.iter().map(|e| e.command.to_text(&p.play.game)).collect();
        assert_eq!(texts, vec![format!("automate on {hatch}"), format!("automate off {hatch}")]);
        let end = replay.end.clone().unwrap();
        assert_eq!(autorts_bot::replay::Replay::parse(&replay.to_text()).unwrap().play_through().unwrap().hash, end.hash);

        // Terran: two Barracks and plenty of money. The Barracks make the bot's mix
        // of infantry, not just Marines.
        let mut p = Player::new(TestFaction::Terran);
        p.wait(1);
        let (rax, depot) = (p.kind("barracks"), p.kind("supply_depot"));
        let mut ids = Vec::new();
        for kind in [rax, rax, depot, depot, depot, depot] {
            let (x, y) = open_spot(&p.play.game, kind);
            ids.push(p.play.game.add_building(kind, 1, x, y, true));
        }
        let academy = p.kind("academy");
        let (x, y) = open_spot(&p.play.game, academy);
        p.play.game.add_building(academy, 1, x, y, true);
        p.play.game.players[0].matter_milli += 3_000_000;
        p.play.game.players[0].energy_milli += 1_000_000;
        p.play.selection = Selection::Buildings(ids[..2].to_vec());
        p.click_button(Action::Automate(true));
        p.wait(150);
        let g = &p.play.game;
        let made: Vec<(String, usize)> = ["marine", "firebat", "medic"].iter().map(|id| (id.to_string(), g.count_units(1, g.world.kind_index(id).unwrap()))).collect();
        assert!(made.iter().filter(|m| m.1 > 0).count() >= 2, "{made:?}");
        assert!(made.iter().map(|m| m.1).sum::<usize>() >= 8, "{made:?}");
    }

    impl Player {
        fn right_click(&mut self) {
            self.play.right_down();
            self.play.right_down();
        }
    }

    /// Whole deck battles by a stand-in for a player, to see whether they can be won: it only
    /// presses buttons (workers, Depots as supply runs short, the Den, the Lair and the
    /// Sanctum in turn and more of them as matter piles up, AUTOMATE on each of them, and a
    /// Hall at the next field at a minute and a half, at four and at seven), and the tactical
    /// layer fights. Run it
    /// with `--ignored --nocapture`; it says how each battle went.
    #[test]
    #[ignore]
    fn deck_battles_by_a_stand_in_player() {
        use crate::draft::{Draft, DraftAction};
        use autorts_sim::cards::{self, DRAFT};
        // (On the first setup, or the one AUTORTS_SETUP names. Against the bot, as the draft's battle is, or the one AUTORTS_AGAINST names.)
        let against = std::env::var("AUTORTS_AGAINST").unwrap_or(BOT.to_string());
        let setup = std::env::var("AUTORTS_SETUP").map_or(0, |id| cards::setups().iter().position(|s| s.id == id).expect("AUTORTS_SETUP is a setup"));
        println!("{} against {against}", cards::setups()[setup].name);
        let setup_at = setup;
        let setup = &cards::setups()[setup];
        for seed in 1..=6u64 {
            let mut d = Draft::trial(&std::env::temp_dir().join("autorts-deck-test").join("replays"), seed);
            d.act(DraftAction::Setup(setup_at));
            d.act(DraftAction::Worker((seed % 3) as usize));
            for k in 0..DRAFT.len() {
                d.act(DraftAction::Pick((seed as usize + k) % 3));
            }
            let deck = d.deck();
            let play = d.battle_against(seed, 1, &against).expect("the battle starts");
            let cam = play.start_camera();
            let mut p = Player { play, cam };
            let worker = p.play.game.world.kind_index(&deck.worker).unwrap();
            // The setup's buildings in turn, the ones that train cards, and which go up again:
            // those that train, the commons' most; where the Hall trains them all, the Hall.
            // (And a Workshop, if there is one, after them.)
            let mut tiers: Vec<String> = setup.groups.iter().map(|g| g.opened_by().to_string()).collect();
            tiers.dedup();
            let trainers: Vec<String> = setup.groups.iter().filter(|g| g.from.is_empty()).map(|g| g.at.clone()).collect();
            let changing = setup.groups.iter().any(|g| !g.from.is_empty());
            let again: Vec<String> = if setup.groups.iter().all(|g| g.needs.is_none() || g.research || !g.from.is_empty()) {
                // (The Sanctum trains nothing where it's only for what others turn into.)
                let order: &[usize] = if changing { &[0, 0, 1, 0, 1, 0] } else if tiers.len() < 6 { &[0, 0, 1, 0, 2, 0] } else { &[0, 3, 1, 4, 0, 3] };
                order.iter().map(|&i| tiers[i].clone()).collect()
            } else {
                vec!["hall".to_string(); 6]
            };
            let affordable = |p: &Player, a: &Action| p.play.card().iter().any(|b| b.action == *a && b.blocked.is_none());
            let (mut for_matter, mut for_energy) = (0, 0);
            let mut placed = vec![false; tiers.len()];
            let mut automated: Vec<u32> = Vec::new();
            let mut depots = 0;
            let mut extra = 0;
            let mut seconds = 0;
            let mut changed = 0;
            while p.play.result.is_none() && seconds < 40 * 60 {
                p.wait(1);
                seconds += 1;
                if p.play.result.is_some() {
                    break;
                }
                if seconds % 60 == 0 && std::env::var("AUTORTS_TIMELINE").is_ok() {
                    let g = &p.play.game;
                    let side = |o: u8| {
                        let workers = g.world.units.iter().filter(|u| u.owner == o && !g.units[u.kind].gather.is_empty()).count();
                        let army = g.world.units.iter().filter(|u| u.owner == o && g.units[u.kind].gather.is_empty()).count();
                        let b: Vec<String> = (0..g.building_kinds.len())
                            .filter(|&k| g.building_kinds[k].faction == g.player(o).faction)
                            .map(|k| format!("{} {}", g.buildings.iter().filter(|b| b.owner == o && b.kind == k).count(), g.building_kinds[k].id))
                            .collect();
                        format!("{workers} workers, {army} army, {}, {} matter, lost {}", b.join(", "), g.player(o).matter(), g.player(o).lost)
                    };
                    println!("  {:>2} min  me: {}  |  bot: {}", seconds / 60, side(1), side(2));
                }
                let m = p.play.game.spendable(1).0;
                let me = p.play.game.player(1);
                let max2 = (p.play.game.rules.max_supply * 2.0).round() as u32;
                let short = me.supply_cap2 < max2 && me.supply_cap2.saturating_sub(me.supply_used2) <= 12 && p.count("depot", false) == p.count("depot", true);
                let up = |p: &Player, id: &str| setup.building(id).unwrap().requires.iter().all(|r| p.count(r, true) > 0);
                let next = (0..tiers.len()).find(|&i| !placed[i]).filter(|&i| up(&p, &tiers[i]));
                let all = placed.iter().all(|&x| x);
                // (With all three up and matter piling up, another of them, in turn.)
                // (And another Den while the Lair or the Sanctum waits on the one before it.)
                let waiting = placed[0] && next.is_none() && !all && m >= 250 && extra < 2;
                let more = (all && m >= 200 && extra < 12).then(|| again[extra % 6].clone()).or(waiting.then(|| again[0].clone()));
                let place = if short && for_matter >= 2 { Some("depot".to_string()) } else { next.map(|i| tiers[i].clone()).or(more) };
                // A second Hall at the nearest free field from a minute and a half in, a third
                // from four and a fourth from seven (about when the bot takes its own): a
                // field has a place for only so many workers.
                let halls = p.count("hall", false);
                if (seconds >= 90 && halls < 2 || seconds >= 240 && halls < 3 || seconds >= 420 && halls < 4) && m >= 120 {
                    p.right_click();
                    let hall = p.kind("hall");
                    let g = &p.play.game;
                    let home = g.start_tile(1).unwrap();
                    let spot = g.base_spots().into_iter().filter(|&(x, y)| g.can_place(1, hall, x, y)).min_by_key(|&(x, y)| (x - home.0).pow(2) + (y - home.1).pow(2));
                    if let Some((x, y)) = spot.filter(|_| affordable(&p, &Action::Place(hall))) {
                        let bk = &p.play.game.building_kinds[hall];
                        let at = (x * 32 + (bk.w - 1) / 2 * 32 + 16, y * 32 + (bk.h - 1) / 2 * 32 + 16);
                        p.click_button(Action::Place(hall));
                        p.click_world(at.0, at.1);
                        continue;
                    }
                }
                // A finished building that trains cards, not yet automated: the Hall once
                // there's something for it to train.
                let fi = p.play.game.player(1).faction;
                let to_automate = p.play.game.buildings.iter().find(|b| {
                    let id = &p.play.game.building_kinds[b.kind].id;
                    b.owner == 1 && b.complete && !automated.contains(&b.id) && p.play.game.building_kinds[b.kind].faction == fi && trainers.contains(id) && p.count(&tiers[0], true) > 0
                });
                if let Some(b) = to_automate {
                    let (id, c) = (b.id, p.play.game.building_center(b));
                    p.click_world(c.x / SUB, c.y / SUB);
                    if affordable(&p, &Action::Automate(true)) {
                        p.click_button(Action::Automate(true));
                    }
                    automated.push(id);
                } else if let Some(id) = place {
                    p.right_click();
                    if affordable(&p, &Action::Place(p.kind(&id))) {
                        p.click_button(Action::Place(p.kind(&id)));
                        let (x, y) = p.spot(&id);
                        p.click_world(x, y);
                        if id == "depot" {
                            depots += 1;
                        } else if let Some(i) = tiers.iter().position(|t| *t == id) {
                            if placed[i] {
                                extra += 1;
                            }
                            placed[i] = true;
                        } else {
                            extra += 1;
                        }
                        continue;
                    }
                }
                // What units turn into, every few seconds: the first that can be paid for, at the
                // Sanctum before the Lair.
                if changing && seconds % 4 == 0 {
                    for at in tiers.iter().rev() {
                        if p.count(at, true) == 0 {
                            continue;
                        }
                        let c = p.building_at(at).1;
                        p.click_world(c.0, c.1);
                        if let Some(a) = p.play.card().into_iter().find(|b| matches!(b.action, Action::Change(_)) && b.blocked.is_none()).map(|b| b.action) {
                            p.click_button(a);
                            changed += 1;
                            break;
                        }
                    }
                }
                // Workers: sixteen a Hall, to forty-eight, three for matter to one for energy,
                // and the ones lost made again.
                let halls = p.count("hall", true);
                let living = p.play.game.world.units.iter().filter(|u| u.owner == 1 && u.kind == worker).count();
                let queued: usize = p.play.game.buildings.iter().filter(|b| b.owner == 1).map(|b| b.queue.len()).sum::<usize>().min(4);
                if living + queued < (16 * halls).min(48) && m >= 60 && halls > 0 {
                    // (The Hall with the shortest queue, as the screen shows it.)
                    let hall = p.kind("hall");
                    let b = p.play.game.buildings.iter().filter(|b| b.owner == 1 && b.kind == hall && b.complete).min_by_key(|b| b.queue.len()).unwrap();
                    let at = p.play.game.building_center(b);
                    p.click_world(at.x / SUB, at.y / SUB);
                    let job = if for_matter < 4 || for_matter < 3 * for_energy + 4 { Resource::Matter } else { Resource::Energy };
                    let a = Action::Train(worker, Some(job));
                    if affordable(&p, &a) {
                        p.click_button(a);
                        if job == Resource::Matter { for_matter += 1 } else { for_energy += 1 }
                    }
                }
            }
            let g = &p.play.game;
            println!(
                "seed {seed}: {:?} after {}:{:02}; {} depots, {extra} more buildings, {changed} changes, {} matter left; lost {} units, killed {}",
                p.play.result,
                seconds / 60,
                seconds % 60,
                depots,
                g.player(1).matter(),
                g.player(1).lost,
                g.player(2).lost
            );
        }
    }

    /// How far units move between starting an attack and its strike or launch, in drafted
    /// decks' battles, the bot against itself (Henry, 2026-12-20: "it seems that
    /// sometimes units can jiggle themselves around and do attacks/abilities at the same
    /// time"). Run with `--ignored --nocapture`; it prints the counts.
    #[test]
    #[ignore]
    fn how_far_units_move_mid_swing() {
        use crate::draft::{Draft, DraftAction};
        use autorts_sim::cards::{self, DRAFT, Deck};
        use std::collections::BTreeMap;
        // (melee, pixels moved from the swing's start to its end, whether it was walking, on an
        // order, at any tick of it).
        let mut done: Vec<(bool, i64, bool)> = Vec::new();
        let mut moving_at_start = [0usize; 2];
        for seed in 1..=4u64 {
            let mut d = Draft::trial(&std::env::temp_dir().join("autorts-deck-test").join("replays"), seed);
            d.act(DraftAction::Setup(0));
            d.act(DraftAction::Worker(0));
            for k in 0..DRAFT.len() {
                d.act(DraftAction::Pick(k % 3));
            }
            let mine = cards::faction(&d.deck()).unwrap();
            let theirs = cards::faction(&Deck::drafted(seed * 7)).unwrap();
            let mut setup = Play::on_map(Play::setup(Team::Own(mine.to_toml()), 1, Team::Own(theirs.to_toml()), BOT, seed), autorts_sim::game::MAPS[seed as usize % autorts_sim::game::MAPS.len()].0);
            setup.bots[0] = BOT.to_string();
            let mut play = Play::from_setup(Mode::Draft, setup, 1, None).unwrap();
            let mut open: BTreeMap<(u32, u64), (Pos, bool, bool)> = BTreeMap::new();
            for _ in 0..24 * 60 * 15 {
                play.step();
                if play.result.is_some() {
                    break;
                }
                let g = &play.game;
                let now: BTreeMap<(u32, u64), bool> = g
                    .fighters
                    .iter()
                    .flat_map(|(id, f)| f.swings.iter().map(move |sw| ((*id, sw.started), sw.kind)))
                    .map(|(k, kind)| (k, g.combat_kinds[kind].attacks.iter().all(|a| a.kind == autorts_sim::data::AttackType::Melee)))
                    .collect();
                for (k, melee) in &now {
                    if !open.contains_key(k)
                        && let Some(u) = g.world.unit(k.0)
                    {
                        open.insert(*k, (u.pos, *melee, false));
                        moving_at_start[*melee as usize] += u.is_moving() as usize;
                    }
                }
                for (k, o) in open.iter_mut() {
                    o.2 |= g.world.unit(k.0).is_some_and(|u| u.is_moving());
                }
                let ended: Vec<(u32, u64)> = open.keys().filter(|k| !now.contains_key(k)).copied().collect();
                for k in ended {
                    let (from, melee, walked) = open.remove(&k).unwrap();
                    if let Some(u) = g.world.unit(k.0) {
                        done.push((melee, u.pos.dist(from) / SUB as i64, walked));
                    }
                }
            }
        }
        for (melee, word) in [(true, "melee"), (false, "ranged")] {
            let mut d: Vec<i64> = done.iter().filter(|x| x.0 == melee).map(|x| x.1).collect();
            d.sort();
            let n = d.len().max(1);
            let far: Vec<&(bool, i64, bool)> = done.iter().filter(|x| x.0 == melee && x.1 > 8).collect();
            println!("{word}: of those moved more than 8 px, {}% walked on an order during it (the rest were pushed)", far.iter().filter(|x| x.2).count() * 100 / far.len().max(1));
            let over = |px: i64| d.iter().filter(|&&x| x > px).count() * 100 / n;
            println!(
                "{word}: {} swings; moved more than 1 px in {}%, more than 4 px in {}%, more than 8 px in {}%; median {} px, 90th {} px, most {} px; moving when it started: {}%",
                d.len(),
                over(1),
                over(4),
                over(8),
                d.get(d.len() / 2).copied().unwrap_or(0),
                d.get(d.len() * 9 / 10).copied().unwrap_or(0),
                d.last().copied().unwrap_or(0),
                moving_at_start[melee as usize] * 100 / n
            );
        }
    }

    #[test]
    fn a_drafted_deck_is_played_by_mouse_alone() {
        a_deck_by_mouse_alone("one_path");
    }

    #[test]
    fn a_deck_of_two_paths_is_played_by_mouse_alone() {
        a_deck_by_mouse_alone("two_paths");
    }

    #[test]
    fn a_deck_trained_at_the_hall_is_played_by_mouse_alone() {
        a_deck_by_mouse_alone("one_hall");
    }

    #[test]
    fn a_deck_of_workshops_is_played_by_mouse_alone() {
        a_deck_by_mouse_alone("workshops");
    }

    #[test]
    fn a_deck_of_changers_is_played_by_mouse_alone() {
        a_deck_by_mouse_alone("changers");
    }

    /// A deck's units turned into others by mouse: the Lair's buttons are the two cards it
    /// trains and the two it opens for the Den's to turn into, and the Sanctum's are only its
    /// two; each waits for a unit to change, costs the difference between the two cards, and
    /// says so while the pointer is on it. A unit that's selected has the button too.
    #[test]
    fn a_decks_units_change_by_mouse() {
        use crate::draft::{Draft, DraftAction};
        use autorts_sim::cards::{self, DRAFT};
        let mut d = Draft::trial(&std::env::temp_dir().join("autorts-deck-test").join("replays"), 11);
        let setup_at = cards::setups().iter().position(|s| s.id == "changers").unwrap();
        let setup = &cards::setups()[setup_at];
        d.act(DraftAction::Setup(setup_at));
        d.act(DraftAction::Worker(0));
        for _ in DRAFT {
            d.act(DraftAction::Pick(0));
        }
        let deck = d.deck();
        let whole: Vec<_> = deck.units().map(|c| cards::cards().unit(c).unwrap()).collect();
        let play = d.battle_as(5, 1).expect("the battle starts");
        let cam = play.start_camera();
        let mut p = Player { play, cam };
        let fi = p.play.game.player(1).faction;
        let kinds: Vec<usize> = deck.cards.iter().map(|c| p.play.game.unit_kind_index(fi, &c.id()).unwrap()).collect();
        p.play.game.players[0].matter_milli = 5_000_000;
        p.play.game.players[0].energy_milli = 5_000_000;
        // Up as if they'd been built: what's tried here is the changing.
        let put = |p: &mut Player, id: &str| {
            let k = p.kind(id);
            let (x, y) = p.spot(id);
            let bk = &p.play.game.building_kinds[k];
            let (w, h) = (bk.w, bk.h);
            p.play.game.add_building(k, 1, x / 32 - (w - 1) / 2, y / 32 - (h - 1) / 2, true)
        };
        let made = |p: &Player| -> Vec<Action> { p.play.card().into_iter().map(|b| b.action).filter(|a| matches!(a, Action::Train(..) | Action::Change(_))).collect() };
        let blocked = |p: &Player, k: usize| p.play.card().into_iter().find(|b| b.action == Action::Change(k)).unwrap_or_else(|| panic!("a button for {k}")).blocked;
        put(&mut p, "den");
        let lair = put(&mut p, "lair");
        p.play.selection = Selection::Buildings(vec![lair]);
        let opened = |id: &str| -> Vec<usize> { setup.groups.iter().filter(|g| !g.from.is_empty() && g.opened_by() == id).flat_map(|g| g.picks.clone()).collect() };
        let forms = opened("lair");
        assert_eq!(forms.len(), 2);
        let mut its = made(&p);
        assert_eq!(its.len(), 4);
        for t in setup.groups.iter().find(|g| g.at == "lair" && g.from.is_empty()).unwrap().picks.iter().map(|&k| Action::Train(kinds[k], None)).chain(forms.iter().map(|&k| Action::Change(kinds[k]))) {
            let i = its.iter().position(|a| *a == t).unwrap_or_else(|| panic!("the Lair has {t:?}"));
            its.remove(i);
        }
        // Nothing to change yet.
        let (form, source) = (forms[0], setup.changes_from(forms[0]).unwrap());
        assert_eq!(blocked(&p, kinds[form]), Some(format!("NEEDS {}", whole[source].name.to_uppercase())));
        let (hx, hy) = p.building_at("den").1;
        let add = |p: &mut Player, k: usize, n: i32| p.play.game.spawn_unit(1, kinds[k], Pos::new((hx + 40 * n) * SUB, (hy + 110) * SUB));
        add(&mut p, source, -1);
        add(&mut p, source, 1);
        assert_eq!(blocked(&p, kinds[form]), None);
        let mut fb = Framebuffer::new();
        let at = p.play.card().iter().position(|b| b.action == Action::Change(kinds[form])).unwrap();
        let (x, y, _, _) = button_rect(at);
        p.play.hover(Some((x + 5, y + 5)));
        p.play.draw(&mut fb, p.cam);
        let mine = p.play.game.factions[fi].clone();
        let unit = mine.units.iter().find(|u| u.id == deck.cards[form].id()).unwrap();
        let says = crate::describe::unit_lines(unit, &mine);
        let dearer = whole[form].cost.matter - whole[source].cost.matter;
        assert!(says.last().unwrap().says.starts_with(&format!("MADE FROM {} FOR {dearer} MATTER", whole[source].name.to_uppercase())), "{}", says.last().unwrap().says);
        let bank = p.play.game.spendable(1).0;
        p.click_button(Action::Change(kinds[form]));
        assert_eq!(p.play.game.spendable(1).0, bank - dearer as u64, "it costs the difference");
        let changing = |p: &Player| p.play.game.world.units.iter().filter(|u| u.owner == 1 && p.play.game.fighter(u.id).is_some_and(|f| f.morph.is_some())).count();
        assert_eq!(changing(&p), 1, "one press, one unit");
        p.wait((whole[form].build_time - whole[source].build_time) as u32 + 1);
        let count = |p: &Player, k: usize| p.play.game.world.units.iter().filter(|u| u.owner == 1 && u.kind == kinds[k]).count();
        assert_eq!((count(&p, source), count(&p, form)), (1, 1));
        // The other, from its own button.
        let other = p.play.game.world.units.iter().find(|u| u.owner == 1 && u.kind == kinds[source]).unwrap().id;
        p.play.selection = Selection::Units(vec![other]);
        p.click_button(Action::Change(kinds[form]));
        p.wait((whole[form].build_time - whole[source].build_time) as u32 + 1);
        assert_eq!((count(&p, source), count(&p, form)), (0, 2));
        // A rare waits for the Sanctum, which has only those two buttons.
        let rares = opened("sanctum");
        let from = add(&mut p, setup.changes_from(rares[0]).unwrap(), 0);
        p.play.selection = Selection::Units(vec![from]);
        assert_eq!(blocked(&p, kinds[rares[0]]).as_deref(), Some("NEEDS SANCTUM"));
        let sanctum = put(&mut p, "sanctum");
        assert_eq!(blocked(&p, kinds[rares[0]]), None);
        p.play.selection = Selection::Buildings(vec![sanctum]);
        let its = made(&p);
        assert_eq!(its.len(), 2);
        assert!(rares.iter().all(|&k| its.contains(&Action::Change(kinds[k]))), "{its:?}");
        p.click_button(Action::Change(kinds[rares[0]]));
        if let Ok(dir) = std::env::var("AUTORTS_SHOTS") {
            p.wait(2);
            add(&mut p, setup.changes_from(rares[1]).unwrap(), -2);
            add(&mut p, setup.changes_from(rares[0]).unwrap(), 2);
            let c = p.play.game.world.unit(from).unwrap().pos;
            p.cam.center_on(c.x / SUB, c.y / SUB, &p.play.game.world.map);
            let (x, y, _, _) = button_rect(0);
            p.play.hover(Some((x + 5, y + 5)));
            let Player { play, cam } = p;
            let mut scene = crate::scene::Scene::Battle(Box::new(play), Box::new(d));
            crate::screenshot::save_frame(&scene, cam, 1920, 1080, &std::path::Path::new(&dir).join("battle_change.png")).unwrap();
            let Some(play) = scene.play_mut() else { unreachable!() };
            play.selection = Selection::Buildings(vec![lair]);
            let i = play.card().iter().position(|b| matches!(b.action, Action::Change(_))).unwrap();
            let (x, y, _, _) = button_rect(i);
            play.hover(Some((x + 5, y + 5)));
            crate::screenshot::save_frame(&scene, cam, 1920, 1080, &std::path::Path::new(&dir).join("battle_change_lair.png")).unwrap();
        }
    }

    /// A deck's research cards by mouse: the Workshop's three buttons are its cards, small;
    /// what each does is said while the pointer is on it; the uncommon and the rare wait for
    /// the Lair and the Sanctum; and a common one researched makes the units it's for better,
    /// and its button says it's done.
    #[test]
    fn a_decks_research_is_done_by_mouse() {
        use crate::draft::{Draft, DraftAction};
        use crate::present::FB_W;
        use autorts_sim::cards::{self, DRAFT, Pick, Rarity};
        let mut d = Draft::trial(&std::env::temp_dir().join("autorts-deck-test").join("replays"), 11);
        d.act(DraftAction::Setup(cards::setups().iter().position(|s| s.id == "workshops").unwrap()));
        d.act(DraftAction::Worker(0));
        for _ in DRAFT {
            d.act(DraftAction::Pick(0));
        }
        let deck = d.deck();
        let research = |r: Rarity| deck.cards.iter().find_map(|c| if let Pick::Research(s) = c { (s.rarity() == r).then(|| s.clone()) } else { None }).unwrap();
        let play = d.battle_as(5, 1).expect("the battle starts");
        let cam = play.start_camera();
        let mut p = Player { play, cam };
        p.play.game.players[0].matter_milli = 5_000_000;
        // Up as if they'd been built: what's tried here is the research.
        let put = |p: &mut Player, id: &str| {
            let k = p.kind(id);
            let (x, y) = p.spot(id);
            let bk = &p.play.game.building_kinds[k];
            let (w, h) = (bk.w, bk.h);
            p.play.game.add_building(k, 1, x / 32 - (w - 1) / 2, y / 32 - (h - 1) / 2, true)
        };
        put(&mut p, "den");
        let shop = put(&mut p, "workshop");
        p.play.selection = Selection::Buildings(vec![shop]);
        let button = |p: &Player, r: Rarity| {
            let id = research(r).id();
            p.play.card().iter().enumerate().find(|(_, b)| b.action == Action::Research(id.clone())).map(|(i, b)| (i, b.blocked.clone())).unwrap()
        };
        let got = Rarity::ALL.map(|r| button(&p, r));
        assert_eq!(got.each_ref().map(|b| b.0), [0, 1, 2], "in the board's order");
        assert_eq!(got.map(|b| b.1), [None, Some("NEEDS LAIR".to_string()), Some("NEEDS SANCTUM".to_string())]);
        let mut fb = Framebuffer::new();
        let strip = |p: &mut Player, fb: &mut Framebuffer, i: usize| {
            let (x, y, _, _) = button_rect(i);
            p.play.hover(Some((x + 5, y + 5)));
            p.play.draw(fb, p.cam);
            let column = (FB_W as i32 - crate::describe::STRIP_W) / 2 + 3;
            (BAR_H..VIEW_H).filter(|y| fb.px[*y as usize * FB_W + column as usize] == palette::PANEL_DARK).count() as i32
        };
        for i in 0..3 {
            assert_eq!(strip(&mut p, &mut fb, i), crate::describe::strip_height(1) - 2, "button {i}");
        }
        let common = research(Rarity::Common);
        let helped = deck.units().find(|c| common.helps(c)).unwrap().id();
        let k = p.play.game.world.kind_index(&helped).unwrap();
        let before = unit_stats(&p.play.game, 1, k);
        p.click_button(Action::Research(common.id()));
        p.wait(common.kind().time as u32 + 1);
        assert_eq!(p.play.game.player(1).research.get(&common.id()), Some(&1));
        assert_ne!(unit_stats(&p.play.game, 1, k), before, "{} improves {helped}", common.name());
        assert_eq!(button(&p, Rarity::Common).1.as_deref(), Some("DONE"));
        put(&mut p, "lair");
        assert_eq!(button(&p, Rarity::Uncommon).1, None);
        if let Ok(dir) = std::env::var("AUTORTS_SHOTS") {
            let c = p.play.game.building_center(p.play.game.building(shop).unwrap());
            p.cam.center_on(c.x / SUB, c.y / SUB, &p.play.game.world.map);
            let (x, y, _, _) = button_rect(1);
            p.play.hover(Some((x + 5, y + 5)));
            let Player { play, cam } = p;
            let scene = crate::scene::Scene::Battle(Box::new(play), Box::new(d));
            crate::screenshot::save_frame(&scene, cam, 1920, 1080, &std::path::Path::new(&dir).join("battle_workshop.png")).unwrap();
        }
    }

    /// A drafted deck played by mouse alone, as a player would: workers from the Hall for
    /// matter and for energy, a Depot, then the buildings the setup has for a common, an
    /// uncommon and a rare, and a card of each trained. The buttons of the building that
    /// trains them are its cards, small. (Against a side that stays at home: this one makes no
    /// army, and the bot came for it before it had its rare one, 2026-12-23.)
    fn a_deck_by_mouse_alone(setup: &str) {
        use crate::draft::{Draft, DraftAction};
        use autorts_sim::cards::{self, DRAFT, Rarity};
        let mut d = Draft::trial(&std::env::temp_dir().join("autorts-deck-test").join("replays"), 11);
        let setup_at = cards::setups().iter().position(|s| s.id == setup).unwrap();
        let setup = &cards::setups()[setup_at];
        d.act(DraftAction::Setup(setup_at));
        d.act(DraftAction::Worker(0));
        for _ in DRAFT {
            d.act(DraftAction::Pick(0));
        }
        let deck = d.deck();
        let play = d.battle_against(5, 1, "idle").expect("the battle starts");
        assert_eq!(play.mode, Mode::Draft);
        let cam = play.start_camera();
        let mut p = Player { play, cam };
        let kind = |p: &Player, id: &str| p.play.game.world.kind_index(id).unwrap();
        let worker = kind(&p, &deck.worker);
        // The first card of each rarity: what opens it, what trains it (or the card that turns
        // into it), the card, and that other card, if there is one.
        let tiers: Vec<(String, String, String, Option<String>)> = Rarity::ALL
            .iter()
            .map(|&r| {
                let pick = deck.cards.iter().position(|c| c.rarity() == r).unwrap();
                let g = setup.group(pick);
                (g.opened_by().to_string(), g.at.clone(), deck.cards[pick].id(), setup.changes_from(pick).map(|k| deck.cards[k].id()))
            })
            .collect();
        let affordable = |p: &Player, a: &Action| p.play.card().iter().any(|b| b.action == *a && b.blocked.is_none());
        let (mut for_matter, mut for_energy, mut depot) = (0, 0, false);
        let mut placed = [false; 3];
        let mut trained = [false; 3];
        // When each card was first seen on the map, in seconds.
        let mut out: [Option<u64>; 3] = [None; 3];
        let mut fb = Framebuffer::new();
        for _ in 0..900 {
            p.wait(1);
            let m = p.play.game.spendable(1).0;
            // The next of the three buildings, once the one before it stands.
            let next = (0..3).find(|&i| !placed[i]).filter(|&i| i == 0 || p.count(&tiers[i - 1].0, true) > 0);
            // A card to train: the deepest building standing that hasn't trained one yet.
            let ready = (0..3).rev().find(|&i| !trained[i] && p.count(&tiers[i].0, true) > 0);
            if !depot && for_matter >= 2 && m >= 60 {
                p.right_click();
                if affordable(&p, &Action::Place(p.kind("depot"))) {
                    p.click_button(Action::Place(p.kind("depot")));
                    let (x, y) = p.spot("depot");
                    p.click_world(x, y);
                    depot = true;
                }
            } else if let Some(i) = next.filter(|_| depot) {
                p.right_click();
                let id = tiers[i].0.clone();
                if affordable(&p, &Action::Place(p.kind(&id))) {
                    p.click_button(Action::Place(p.kind(&id)));
                    let (x, y) = p.spot(&id);
                    p.click_world(x, y);
                    assert_eq!(p.play.placing, None, "{id} is placed");
                    placed[i] = true;
                    continue;
                }
            }
            if let Some(i) = ready {
                let (_, at) = p.building_at(&tiers[i].1);
                p.click_world(at.0, at.1);
                // Its buttons: one for each of the deck's cards it trains, in the board's
                // order, each a card small, all of them on the card.
                let its: Vec<usize> = setup.groups.iter().filter(|g| g.at == tiers[i].1 && g.from.is_empty()).flat_map(|g| &g.picks).map(|&k| kind(&p, &deck.cards[k].id())).collect();
                let card = p.play.card();
                let trains: Vec<usize> = card.iter().filter_map(|b| if let Action::Train(k, None) = b.action { Some(k) } else { None }).collect();
                assert_eq!(trains, its, "the {} trains its cards", tiers[i].1);
                assert!(card.iter().any(|b| matches!(b.action, Action::Automate(_))), "with room for AUTOMATE");
                p.play.draw(&mut fb, p.cam);
                match tiers[i].3.as_ref().map(|c| kind(&p, c)) {
                    None => {
                        let a = Action::Train(kind(&p, &tiers[i].2), None);
                        if affordable(&p, &a) {
                            p.click_button(a);
                            trained[i] = true;
                        }
                    }
                    // One of the other card first, and then it's changed.
                    Some(first) if p.play.game.count_units(1, first) == 0 => {
                        let a = Action::Train(first, None);
                        if affordable(&p, &a) {
                            p.click_button(a);
                        }
                    }
                    Some(_) => {
                        let (_, at) = p.building_at(&tiers[i].0);
                        p.click_world(at.0, at.1);
                        p.play.draw(&mut fb, p.cam);
                        let a = Action::Change(kind(&p, &tiers[i].2));
                        if affordable(&p, &a) {
                            p.click_button(a);
                            trained[i] = true;
                        }
                    }
                }
            } else if (for_matter < 6 || for_energy < 3) && m >= 60 {
                let (_, at) = p.building_at("hall");
                p.click_world(at.0, at.1);
                let job = if for_matter < 4 || for_energy >= 3 { Resource::Matter } else { Resource::Energy };
                let a = Action::Train(worker, Some(job));
                if affordable(&p, &a) {
                    p.click_button(a);
                    if job == Resource::Matter { for_matter += 1 } else { for_energy += 1 }
                }
            }
            for (k, (_, _, card, _)) in tiers.iter().enumerate() {
                if out[k].is_none() && p.play.game.count_units(1, kind(&p, card)) > 0 {
                    out[k] = Some(p.play.game.world.tick / 24);
                }
            }
            if out.iter().all(|o| o.is_some()) {
                break;
            }
        }
        assert_eq!(trained, [true; 3], "a card of each rarity was ordered: placed {placed:?}, at {} s", p.play.game.world.tick / 24);
        for ((_, at, card, _), out) in tiers.iter().zip(out) {
            let me = p.play.game.player(1);
            assert!(out.is_some(), "{card} came out of the {at}: at {} s, supply {} of {} halves, {} lost", p.play.game.world.tick / 24, me.supply_used2, me.supply_cap2, me.lost);
        }
        // Each wears its card's skins and the team's colour.
        let mine = &p.play.game.factions[p.play.game.player(1).faction];
        for c in deck.units() {
            let u = mine.units.iter().find(|u| u.id == c.id()).unwrap();
            let pal = cards::cards().palette(&c.palette).unwrap();
            assert_eq!((&u.skin, &u.skin2), (&pal.skin, &pal.skin2), "{}", u.name);
        }
        assert_eq!(mine.faction.team_color, deck.team_color);
        // (With AUTORTS_SHOTS set to a folder, the three buildings' buttons are saved there
        // as pictures, to look at.)
        if let Ok(dir) = std::env::var("AUTORTS_SHOTS") {
            println!("three cards out after {} s", p.play.game.world.tick / 24);
            let Player { play, mut cam } = p;
            let mut scene = crate::scene::Scene::Battle(Box::new(play), Box::new(d));
            let shown: std::collections::BTreeSet<&String> = tiers.iter().flat_map(|(opens, trains, _, _)| [opens, trains]).collect();
            for at in shown {
                let Some(play) = scene.play_mut() else { unreachable!() };
                let k = play.game.building_kind_index(play.game.player(1).faction, at).unwrap();
                let b = play.game.buildings.iter().find(|b| b.owner == 1 && b.kind == k).unwrap();
                let c = play.game.building_center(b);
                cam.center_on(c.x / SUB, c.y / SUB, &play.game.world.map);
                play.selection = Selection::Buildings(vec![b.id]);
                crate::screenshot::save_frame(&scene, cam, 1920, 1080, &std::path::Path::new(&dir).join(format!("battle_{}_{at}.png", setup.id))).unwrap();
            }
        }
    }

    /// The selection's details are clear of the minimap, however wide the map, with room for
    /// two columns of kinds before the buttons.
    #[test]
    fn the_details_are_clear_of_every_maps_minimap() {
        for (name, ..) in autorts_sim::game::MAPS {
            let play = Play::from_setup(Mode::TestMatch, Play::on_map(Play::setup(Team::Test(TestFaction::Terran), 1, Team::Test(TestFaction::Terran), BOT, 1), name), 1, None).unwrap();
            let end = MINIMAP_X + minimap_size(&play.game.world.map).0;
            assert!(play.info_x() > end + 1, "{name}");
            assert!(play.info_x() + 2 * MAKEUP_W <= CARD_X - 8, "{name}");
        }
    }

    /// The new abilities under manual control (design/cards.md, N): a paid attack is switched
    /// off and on by its button, which shows as chosen while it's on; a rally goes off at once;
    /// a blink is aimed at a spot; an aura has no button.
    #[test]
    fn the_new_abilities_have_their_buttons() {
        use autorts_sim::fights::{game_changed, place};
        let g = game_changed(40, 24, |f| {
            if let Some(u) = f.units.iter_mut().find(|u| u.id == "marine") {
                u.mana = Some(autorts_sim::data::Mana { start: 100.0, max: 100.0, regen: 0.0 });
                u.abilities = [
                    "kind = \"enhanced_attack\"\nname = \"Pierce\"\nmana_cost = 5\ndamage_percent = 40",
                    "kind = \"buff\"\nname = \"Rally\"\non = \"area\"\nradius = 3\nmana_cost = 10\nduration = 5\ncooldown = 1\nraises = { damage_percent = 25 }",
                    "kind = \"blink\"\nname = \"Leap\"\nmana_cost = 10\nrange = 4\ncooldown = 1",
                    "kind = \"buff\"\nname = \"Ward\"\non = \"aura\"\nradius = 3\nraises = { melee_defense = 10 }",
                ].iter().map(|t| toml::from_str(t).unwrap()).collect();
            }
        });
        let mut play = Play::yard(Mode::FreeDesign, g, Vec::new(), 1);
        let id = place(&mut play.game, 1, "marine", 1, (12, 12))[0];
        play.manual = true;
        play.selection = Selection::Units(vec![id]);
        let cam = play.start_camera();
        let mut p = Player { play, cam };
        let ability = |n: &str| Action::Ability(n.into());
        assert!(!p.play.card().iter().any(|b| b.action == ability("Ward")));

        assert!(p.play.chosen(&ability("Pierce")));
        p.click_button(ability("Pierce"));
        assert!(!p.play.chosen(&ability("Pierce")) && p.play.aiming.is_none());
        p.click_button(ability("Pierce"));
        assert!(p.play.chosen(&ability("Pierce")));

        p.click_button(ability("Rally"));
        assert!(p.play.aiming.is_none());
        p.wait(1);
        assert_eq!(p.play.game.fighter(id).unwrap().raised.damage_percent, 25);

        p.click_button(ability("Leap"));
        assert_eq!(p.play.aiming, Some(Aim::Ability("Leap".into())));
        let to = Pos::tile_center(15, 12);
        p.click_world(to.x / SUB, to.y / SUB);
        p.wait(1);
        assert_eq!(p.play.game.world.unit(id).unwrap().pos.tile(), (15, 12));
    }
}
