//! A unit's own screen, opened from the army-building screen's OPEN UNIT. Henry, 2026-12-09:
//! "it shows the stats on the right, the visual customizations on the left, and in the middle
//! there's an area where you can see the unit in action (including a bar on the bottom with its
//! abilities like in the regular match play)"; and 2026-12-18 (design/design.md):
//!
//! - The left: its looks. The sprite it's drawn as, at twice its size in its colours, with its
//!   set and radius; CHANGE SPRITE, a picker over the yard of every form that moves as it does,
//!   read from the sprites' manifests; the team colour ("wouldn't be too weird to be able to
//!   change the army-wide color from both screens") and its two colours. Under them, greyed,
//!   what the army-building screen sets: its wires ("the left can also show the parts that are
//!   set from the team screen (but not editable)").
//! - The middle: the test yard, a real match ("the real unit with everything usable and seeing
//!   it take damage. there should be three basic enemies with small aggro radiuses, an allied
//!   building to repair and drop off resoureces, an enemy building, and a resource node"), and
//!   under it the unit's bar: a match's card for what's selected. A change to the team makes
//!   the yard again.
//! - The right: its stats, the army-building screen's rows for it but its wires and sprite.
//! - When the unit in the yard turns into another form, the screen is that form's ("the screen
//!   changes to whatever form the unit is in").
//!
//! No sentences on it: numbers, icons, and a word or two (Henry, 2026-12-18). The enemies, Henry
//! (2026-12-18): "let's use the toad, axolotl, and beetle and give them the three different
//! attacks/defenses (not too strong), and they arent' all called marine". And the unit is moved
//! by hand: "at some point in the campaign we're going to need to add traditional RTS manual
//! unit control, so we might as well add it now for this unit building screen" (`Play::manual`).
//!
//! And a cliff: "the screen should also have a cliff in it so people can test their climbing".
//!
//! Then (2026-12-18): "lay out the game objects differently so that the command center is in a
//! more natural place wrt the crystals, and make the cliff in the top left corner going up so that
//! its nice shadow shows. and use something more generic for the building names".
//!
//! *Claude's choices:* the layout, the mock-up's (`design/mockups/unit-screen.png`); the yard on
//! the demo map, at the low-ground base south-east of player 1's plateau: the plateau's corner in
//! the top left, its ramp, south face and shadow, the base's patches across the top right and a
//! main of the team's in the map's place for it, three tiles under them, named BASE; the plateau left clear to climb, but for
//! the beetle; the three enemies and the building they guard, ENEMY BASE (`YARD_ENEMY`), with no bot: each enemy stands at its post
//! firing at nothing until one of the player's units comes within 2.5 tiles of it (its aggro
//! radius, drawn dotted) or it's hit, then fights the nearest, as long as both stay within 6
//! tiles of its post, and walks back; the unit's side moved only by hand,
//! with no tactical layer; and the yard starting over three seconds after the unit or every
//! enemy is gone.
//!
//! Then (2026-12-19): "the target dummy units should be selectable", and "the AI shouldn't
//! control the player's unit in the unit design screen". *Claude's reading:* the unit goes
//! nowhere it isn't sent. With no orders it holds its ground, as if told to HOLD, firing at
//! what's in reach; a worker waits to be told to gather.

use autorts_bot::Bot;
use autorts_sim::art::{BIG_RADIUS, Form};
use autorts_sim::combat::Target;
use autorts_sim::data::Movement;
use autorts_sim::game::Game;
use autorts_sim::terrain::{Pos, SUB, TILE};

use super::*;
use crate::play::{Action, Selection};
use crate::present::FB_W;
use crate::sprites::{Frame, Table};
use crate::unit_art::{MatchArt, Skins};
use crate::view::{Camera, VIEW_H};

/// The columns: the looks on the left, the yard in the middle, the stats on the right, where
/// the army-building screen's panel is.
const LEFT_W: i32 = 208;
const MID_X: i32 = LEFT_W;
const MID_W: i32 = PANEL_X - MID_X;
/// The yard is a match's view under the top bar; the unit's bar is under it, as a match's
/// panel is.
const YARD_Y: i32 = TOP_H;
const YARD_H: i32 = VIEW_H - TOP_H;
const BAR_Y: i32 = VIEW_H;
/// The stats' points, above their rows.
pub(super) const HEAD_H: i32 = 34;
/// The sprite's picture, and the colour swatches.
const BOX: i32 = 100;
const SWATCH: i32 = 12;
const SWATCH_X: i32 = 56;
/// The sprite picker, over the yard.
const PK_X: i32 = MID_X + 10;
const PK_Y: i32 = YARD_Y + 26;
const PK_W: i32 = MID_W - 20;
const PK_H: i32 = BAR_Y - 8 - PK_Y;
/// Its grid: six across, five down showing, then it scrolls.
const COLS: i32 = 6;
const SHOWN_ROWS: i32 = 5;
const CELL_W: i32 = 74;
const CELL_H: i32 = 52;
const PITCH_X: i32 = 76;
const PITCH_Y: i32 = 56;
const GRID_X: i32 = PK_X + 6;
const GRID_Y: i32 = PK_Y + 42;
/// The bar's card: a match's, six across.
const CARD_COLS: i32 = 6;
const BUTTON_W: i32 = 64;
const BUTTON_H: i32 = 32;
/// The map the yard is on, and where it looks at first: the demo map's low-ground base south-east
/// of player 1's plateau (tiles 22.9 to 38.2 across, 17.4 to 29.6 down under the yard's top bar).
const YARD_MAP: &str = "demo";
const START_CAM: Camera = Camera { x: 183 * 4, y: 17 * 32 };
/// How near to its post one of the player's units wakes an enemy, and how far from it the
/// enemy follows.
const AGGRO: i64 = 5 * TILE as i64 / 2;
const LEASH: i64 = 6 * TILE as i64;
/// How long after the unit or every enemy is gone the yard starts over, in window ticks.
const AGAIN: u32 = 3 * 24;

pub struct UnitScreen {
    /// The unit shown: the form the yard's unit is in.
    id: String,
    /// The yard, or why it couldn't be made.
    yard: Result<Yard, String>,
    /// The team the yard was made from, as saved: a change makes it again.
    made_from: String,
    /// The sprite picker, while it's open.
    picker: Option<Picker>,
}

/// The test yard: a match, where it's looked at, and who's in it.
struct Yard {
    play: Play,
    cam: Camera,
    /// The unit.
    ours: u32,
    /// The three enemies, and where each stands.
    foes: Vec<u32>,
    posts: Vec<Pos>,
    /// Window ticks since the unit or every enemy has been gone.
    over: u32,
    /// Whether its colours have the sprite picker's in them.
    picking: bool,
}

/// What a yard's enemy is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Guard {
    /// Standing at its post, firing at nothing.
    Rest,
    /// Fighting one of the player's units.
    Chase(u32),
    /// Walking back to its post.
    Back,
}

/// The yard's enemies' minds, run before each tick of its game.
struct Guards {
    foes: Vec<u32>,
    posts: Vec<Pos>,
    state: Vec<Guard>,
    /// Each one's health a tick ago, to tell when it's hit.
    hp: Vec<i64>,
}

impl Guards {
    fn tick(&mut self, g: &mut Game) {
        for i in 0..self.foes.len() {
            let (id, post) = (self.foes[i], self.posts[i]);
            let (Some(u), Some(f)) = (g.world.unit(id), g.fighter(id)) else { continue };
            let (pos, kind, moving) = (u.pos, u.kind, u.is_moving());
            let hurt = f.hp < self.hp[i];
            self.hp[i] = f.hp;
            // The nearest of the player's units it can hit, within a reach of its post.
            let nearest = |g: &Game, reach: i64| {
                g.world
                    .units
                    .iter()
                    .filter(|t| t.owner == 1 && !t.hidden && t.pos.dist(post) <= reach)
                    .filter(|t| g.combat_kinds[kind].attacks.iter().any(|a| a.hits(g.world.kinds[t.kind].flies())))
                    .min_by_key(|t| (t.pos.dist(pos), t.id))
                    .map(|t| t.id)
            };
            self.state[i] = match self.state[i] {
                Guard::Rest => match nearest(g, if hurt { LEASH } else { AGGRO }) {
                    Some(t) => {
                        g.order_attack(&[id], Target::Unit(t));
                        Guard::Chase(t)
                    }
                    None => {
                        // An order to stand where it is fights nothing.
                        g.order_move_units(&[id], post);
                        Guard::Rest
                    }
                },
                // (It gives up on one it can't reach without going far round, by a ramp.)
                Guard::Chase(t) => match g.world.unit(t) {
                    Some(tu) if tu.pos.dist(post) <= LEASH && pos.dist(post) <= LEASH => Guard::Chase(t),
                    _ => {
                        g.order_move_units(&[id], post);
                        Guard::Back
                    }
                },
                Guard::Back if !moving || pos.dist(post) < TILE as i64 / 2 => Guard::Rest,
                Guard::Back => Guard::Back,
            };
        }
    }
}

#[derive(Default)]
struct Picker {
    /// The set shown, or every set.
    set: Option<String>,
    /// The sizes shown: any, not big, big (`art::BIG_RADIUS`, the game's one size rule).
    size: usize,
    /// The first row showing.
    top: i32,
    /// The sprite pointed at, and what it would change: the radius, and the unit's points.
    foot: Option<(String, i32, i32)>,
}

const SIZES: [&str; 3] = ["ANY", "NOT BIG", "BIG"];

/// What's on the left that does something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Looks {
    ChangeSprite,
    Team(usize),
    /// A unit's color: main color 1 (0) or 2 (1), a skin by its place in `colors::SKINS`.
    Skin(usize, usize),
}

/// The yard's buttons, over its top right.
#[derive(Clone, Copy, Debug, PartialEq)]
enum YardButton {
    Reset,
    Pause,
    Slower,
    Faster,
}

/// The yard's three enemies, each with one of the three kinds of attack and good defenses
/// against it, about as strong as a Marine or a Zergling. *Claude's picks:* the hammer toad
/// melee, the 1x1 beetle (throwing stones) ranged and the staff axolotl special, each fighting
/// with its sprite's own animation for it; the ranged and special ones hit fliers too.
///
/// They're a little faction of their own, with a main building (which the game needs, out of
/// sight) and the building they're guarding: nothing of the test factions is in the yard.
const YARD_ENEMY: &str = r#"
[faction]
name = "The yard's enemy"

[[building]]
id = "yard_hall"
name = "Base"
hp = 1500
cost = { matter = 400, energy = 0 }
size = [4, 3]
sight = 8
dropoff = ["matter"]
start_count = 1

[[building]]
id = "yard_base"
name = "Enemy base"
hp = 1000
cost = { matter = 150, energy = 0 }
size = [4, 3]
sight = 8
trains = ["yard_toad", "yard_beetle", "yard_axolotl"]

[[unit]]
id = "yard_toad"
name = "Toad"
health = 50
defenses = { melee = 40, ranged = 0, special = 0 }
speed = 2.5
movement = ["walk"]
sight = 6
sprite = "toad"
supply = 1
cost = { matter = 50, energy = 0 }
build_time = 15

[[unit.attack]]
type = "melee"
damage = 6
cooldown = 1.0
range = 0.5
targets = "ground"

[[unit]]
id = "yard_beetle"
name = "Beetle"
health = 40
defenses = { melee = 0, ranged = 40, special = 0 }
speed = 2.5
movement = ["walk"]
sight = 6
sprite = "beetle1"
supply = 1
cost = { matter = 50, energy = 0 }
build_time = 15

[[unit.attack]]
type = "ranged"
damage = 5
cooldown = 1.0
range = 3.5
targets = "both"

[[unit]]
id = "yard_axolotl"
name = "Axolotl"
health = 40
defenses = { melee = 0, ranged = 0, special = 40 }
speed = 2.5
movement = ["walk"]
sight = 6
sprite = "axolotl"
supply = 1
cost = { matter = 50, energy = 0 }
build_time = 15

[[unit.attack]]
type = "special"
damage = 7
cooldown = 1.4
range = 3
targets = "both"
"#;

/// The yard for a unit: player 1 the team (its filled sockets), with nothing in play but its main
/// building, another of them in view, and the unit; player 2 the yard's own enemy, its three
/// units at their posts round it, and their building under the cliff.
fn yard(mode: Mode, team: &Faction, id: &str, cam: Camera) -> Result<Yard, String> {
    let mut ours = templates::playable(team);
    let mut theirs = Faction::parse(YARD_ENEMY).map_err(|e| e.to_string())?;
    let mine = colors::team_of(ours.faction.team_color.as_deref());
    theirs.faction.team_color = Some(colors::TEAM[if mine == 1 { 0 } else { 1 }].0.to_string());
    for u in ours.units.iter_mut().chain(theirs.units.iter_mut()) {
        u.start_count = 0;
    }
    let (_, map, resources) = autorts_sim::game::MAPS.iter().find(|m| m.0 == YARD_MAP).ok_or("NO MAP")?;
    let mut g = Game::on_map_with(map, resources, vec![ours, theirs], &[0, 1])?;
    for p in g.players.iter_mut() {
        p.supply_cap2 = 400;
    }
    // On the demo map: player 1's plateau up to tile 26 across and 24 down, its ramp 24 to 28
    // across and 18 to 22 down, its south face on row 25; the low-ground base's patches on row 22,
    // 31 to 37 across, and its main's place three tiles under them, 34 across. A main of the
    // team's there, the unit by it, the beetle on the plateau by the top of the ramp, the toad
    // under the south face, the axolotl by the foot of the ramp and the enemy's building across from it.
    // The two halls the game starts with are out of sight.
    let hall = g.buildings.iter().find(|b| b.owner == 1).map(|b| b.kind).ok_or("NO MAIN BUILDING")?;
    g.add_building(hall, 1, 34, 26, true);
    // A plain name, not the team's.
    g.building_kinds[hall].name = "Base".into();
    let at = |x: f64, y: f64| Pos::new((x * TILE as f64) as i32, (y * TILE as f64) as i32);
    let k = g.unit_kind_index(0, id).ok_or("NOT IN THE TEAM")?;
    let ours = g.spawn_unit(1, k, at(30.0, 24.5));
    // It does only what it's told, and sees everything the yard shows.
    g.players[0].idle_holds = true;
    g.players[0].sees_all = true;
    let posts: Vec<Pos> = [(25.0, 27.5), (23.5, 20.0), (30.0, 18.5)].iter().map(|&(x, y)| at(x, y)).collect();
    let mut foes = Vec::new();
    for (dummy, &p) in ["yard_toad", "yard_beetle", "yard_axolotl"].iter().zip(&posts) {
        let k = g.unit_kind_index(1, dummy).ok_or("NO DUMMY")?;
        foes.push(g.spawn_unit(2, k, p));
    }
    let base = g.building_kind_index(1, "yard_base").ok_or("NO ENEMY BASE")?;
    g.add_building(base, 2, 33, 18, true);
    let bots = vec![Bot::new("idle", &g, 1, 7)?, Bot::new("idle", &g, 2, 7)?];
    let mut play = Play::yard(mode, g, bots, 1);
    play.manual = true;
    play.selection = Selection::Units(vec![ours]);
    let hp = foes.iter().map(|&f| play.game.fighter(f).map_or(0, |f| f.hp)).collect();
    let mut guards = Guards { foes: foes.clone(), posts: posts.clone(), state: vec![Guard::Rest; foes.len()], hp };
    play.hook = Some(Box::new(move |g| guards.tick(g)));
    Ok(Yard { play, cam, ours, foes, posts, over: 0, picking: false })
}

fn back_rect() -> Rect {
    (4, 2, 64, 14)
}

fn play_rect() -> Rect {
    (W - 60, 2, 56, 14)
}

fn yard_rect() -> Rect {
    (MID_X, YARD_Y, MID_W, YARD_H)
}

fn yard_buttons() -> [(YardButton, Rect); 4] {
    let x = PANEL_X - 4 - 126;
    [
        (YardButton::Reset, (x, YARD_Y, 40, 12)),
        (YardButton::Pause, (x + 42, YARD_Y, 40, 12)),
        (YardButton::Slower, (x + 84, YARD_Y, 20, 12)),
        (YardButton::Faster, (x + 106, YARD_Y, 20, 12)),
    ]
}

fn card_rect(i: usize) -> Rect {
    let (col, row) = (i as i32 % CARD_COLS, i as i32 / CARD_COLS);
    let x0 = MID_X + (MID_W - (CARD_COLS * BUTTON_W + (CARD_COLS - 1) * 4)) / 2;
    (x0 + col * (BUTTON_W + 4), BAR_Y + 15 + row * (BUTTON_H + 3), BUTTON_W, BUTTON_H)
}

fn close_rect() -> Rect {
    (PK_X + PK_W - 14, PK_Y + 1, 12, 12)
}

/// The picker's two filters: its set, then its size.
fn filter_rects() -> [Rect; 2] {
    let y = PK_Y + 20;
    let a = PK_X + 6 + text_width("SET") + 4;
    let b = a + 78 + 10 + text_width("SIZE") + 4;
    [(a, y, 78, 13), (b, y, 78, 13)]
}

/// A sprite's place in the picker's grid, by its place among those showing.
fn cell_rect(shown: i32) -> Rect {
    (GRID_X + shown % COLS * PITCH_X, GRID_Y + shown / COLS * PITCH_Y, CELL_W, CELL_H)
}

/// Draws a frame at `scale` times its size, its top left at a point, its colours through a
/// table, keeping to a box.
fn blit(fb: &mut Framebuffer, f: &Frame, (x, y): (i32, i32), scale: i32, table: &Table, (cx, cy, cw, ch): Rect) {
    let set = SpriteSet::shared();
    for r in 0..f.h {
        for c in 0..f.w {
            let i = set.pixel(f, c, r);
            let (px, py) = (x + c as i32 * scale, y + r as i32 * scale);
            if i != 0 && px >= cx && py >= cy && px + scale <= cx + cw && py + scale <= cy + ch {
                fb.fill_rect(px, py, scale, scale, table[i as usize]);
            }
        }
    }
}

/// A form's icon: its own, on the ground or in the air.
fn icon(f: &Form) -> Option<&'static Frame> {
    SpriteSet::shared().icon(f.name.trim_end_matches("_air"), f.air)
}

fn dotted_circle(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, c: Index) {
    let n = (r as f64 * std::f64::consts::TAU / 3.0) as i32;
    for i in (0..n).step_by(2) {
        let a = i as f64 / n as f64 * std::f64::consts::TAU;
        let (x, y) = (cx + (a.cos() * r as f64).round() as i32, cy + (a.sin() * r as f64).round() as i32);
        if (0..MID_W).contains(&x) && (0..YARD_H).contains(&y) {
            fb.set(x, y, c);
        }
    }
}

fn header(fb: &mut Framebuffer, x: i32, y: i32, w: i32, label: &str) {
    fb.fill_rect(x, y, w, ROW_H - 1, palette::PANEL_DARK);
    text(fb, x + 5, y + 2, label, palette::WHITE);
}

impl Editor {
    /// Opens a unit's own screen.
    pub fn open_unit(&mut self, id: &str) {
        self.sel = Sel::Node(Node::Unit(id.to_string()));
        self.scroll = 0;
        self.popup = Popup::None;
        self.unit = Some(Box::new(UnitScreen { id: id.to_string(), yard: Err(String::new()), made_from: String::new(), picker: None }));
        self.make_yard();
    }

    /// Back to the army-building screen, the unit still selected. (Not while the
    /// campaign holds that screen back: there the unit's screen is all there is.)
    fn close_unit(&mut self) {
        if !self.only_units.is_empty() {
            return;
        }
        self.unit = None;
        self.scroll = 0;
    }

    /// The tabs along the top while the campaign holds the team's screen back: a unit
    /// each, by name.
    fn unit_tabs(&self) -> Vec<(String, Rect, String)> {
        let mut x = 76 + text_width(self.mode().title()) + 12;
        let mut out = Vec::new();
        for id in &self.only_units {
            let Some(u) = self.faction.unit(id) else { continue };
            let label = clip(&u.name.to_uppercase(), 14);
            let w = text_width(&label) + 12;
            out.push((id.clone(), (x, 2, w, 14), label));
            x += w + 4;
        }
        out
    }

    /// The button for what PLAY is against: a test faction, as on the team's screen. (In the
    /// campaign it's the level.)
    fn unit_enemy(&self) -> Option<(Rect, String)> {
        self.top_buttons().into_iter().find(|b| b.0 == Top::Enemy).map(|(_, r, label)| ((W - 64 - r.2, 2, r.2, r.3), label))
    }

    /// The unit screen's unit, if it's open.
    pub fn unit_open(&self) -> Option<&str> {
        self.unit.as_deref().map(|u| u.id.as_str())
    }

    /// Makes the yard from the team as it is now, looking where it looked.
    fn make_yard(&mut self) {
        let (mode, team) = (self.mode(), self.faction.clone());
        let Some(u) = self.unit.as_deref_mut() else { return };
        let cam = u.yard.as_ref().map_or(START_CAM, |y| y.cam);
        u.made_from = team.to_toml();
        u.yard = yard(mode, &team, &u.id, cam);
    }

    /// One tick: the yard goes on, made again if the team has changed.
    pub fn step(&mut self) {
        let Some(id) = self.unit.as_deref().map(|u| u.id.clone()) else { return };
        // Taken away (by an undo): back to the army-building screen.
        if self.faction.unit(&id).is_none() {
            self.close_unit();
            return;
        }
        // Once the click, drag or typing that changes it is over.
        let idle = self.gesture.is_none() && self.drag == Drag::None && self.edit.is_none();
        if idle && self.unit.as_deref().is_some_and(|u| u.made_from != self.faction.to_toml()) {
            self.make_yard();
        }
        // The picker's sprites have a share of the yard's colours while it's open.
        let mut picked = Shown::default();
        self.show_picker(&mut picked);
        let Some(u) = self.unit.as_deref_mut() else { return };
        let Ok(y) = &mut u.yard else { return };
        if y.picking != u.picker.is_some() {
            y.picking = u.picker.is_some();
            y.play.art = MatchArt::showing(&y.play.game, picked);
        }
        y.play.step();
        let g = &y.play.game;
        let done = g.world.unit(y.ours).is_none() || y.foes.iter().all(|&f| g.world.unit(f).is_none());
        y.over = if done { y.over + 1 } else { 0 };
        if y.over > AGAIN {
            self.make_yard();
            return;
        }
        let Some(u) = self.unit.as_deref_mut() else { return };
        let Ok(y) = &mut u.yard else { return };
        // The screen is the form the unit is in.
        let g = &y.play.game;
        let form = g.world.unit(y.ours).map(|w| g.world.kinds[w.kind].id.clone());
        if let Some(f) = form.filter(|f| *f != u.id && self.faction.unit(f).is_some()) {
            u.id = f.clone();
            self.sel = Sel::Node(Node::Unit(f));
            self.scroll = 0;
        }
    }

    /// The unit screen's palette: its yard's.
    pub(super) fn unit_palette(&self) -> Option<Palette> {
        self.unit.as_deref()?.yard.as_ref().ok().map(|y| y.play.art.palette())
    }

    /// The colours a sprite would be drawn in as the unit's: each of its indices to the
    /// palette's.
    fn unit_table(&self, form: &Form) -> Table {
        let yard = self.unit.as_deref().and_then(|u| u.yard.as_ref().ok());
        let colours = yard.map_or_else(|| self.colours(), |y| y.play.art.colours().clone());
        colours.form(&form.name, self.unit_skins())
    }

    fn unit_skins(&self) -> Skins {
        let u = self.unit_open().and_then(|id| self.faction.unit(id));
        u.map_or([None; 2], |u| skins_of(u.skin.as_deref(), u.skin2.as_deref()))
    }

    /// Adds the picker's sprites to what the screen shows, if it's open: every form that moves
    /// as the unit does, in the unit's colours.
    pub(super) fn show_picker(&self, shown: &mut Shown) {
        if self.unit.as_deref().is_some_and(|u| u.picker.is_some()) {
            let flies = self.unit_flies();
            for f in autorts_sim::art::forms().iter().filter(|f| f.air == flies) {
                shown.form(&f.name, self.unit_skins());
            }
        }
    }

    /// Whether the unit flies: its sprites are flying forms.
    fn unit_flies(&self) -> bool {
        let id = self.unit_open().unwrap_or("");
        self.faction.unit(id).is_some_and(|u| u.movement.contains(&Movement::Fly))
    }

    /// The forms the picker shows: those that move as the unit does, its filters', by set.
    fn picker_list(&self, pk: &Picker) -> Vec<&'static Form> {
        let flies = self.unit_flies();
        let mut list: Vec<&Form> = autorts_sim::art::forms()
            .iter()
            .filter(|f| f.air == flies && pk.set.as_ref().is_none_or(|s| *s == f.set))
            .filter(|f| match pk.size {
                1 => (f.radius as i32) < BIG_RADIUS,
                2 => f.radius as i32 >= BIG_RADIUS,
                _ => true,
            })
            .collect();
        list.sort_by(|a, b| a.set.cmp(&b.set));
        list
    }

    /// The sets there are sprites in, for the unit.
    fn picker_sets(&self) -> Vec<String> {
        let flies = self.unit_flies();
        let mut sets: Vec<String> = autorts_sim::art::forms().iter().filter(|f| f.air == flies).map(|f| f.set.clone()).collect();
        sets.sort();
        sets.dedup();
        sets
    }

    /// The unit's points with another sprite, as the army-building screen counts them.
    fn points_as(&self, id: &str, sprite: &str) -> f64 {
        let mut f = self.faction.clone();
        if let Some(u) = f.units.iter_mut().find(|u| u.id == id) {
            u.sprite = sprite.to_string();
        }
        let socket = self.socket(&Node::Unit(id.to_string())).and_then(|s| s.max).is_some();
        report(&self.levers, &f, &self.rules).item(Kind::Unit, id).map_or(0.0, |i| if socket { i.socket_points() } else { i.points })
    }

    /// What's on the left that does something, and where.
    pub(super) fn looks_rects(&self) -> Vec<(Looks, Rect)> {
        let y = TOP_H + 4 + 14 + BOX + 4;
        let mut out = vec![(Looks::ChangeSprite, (4, y, LEFT_W - 8, 14))];
        let y = y + 22;
        for i in 0..colors::TEAM.len() {
            out.push((Looks::Team(i), (4 + SWATCH_X + i as i32 * (SWATCH + 2), y, SWATCH, SWATCH)));
        }
        for part in 0..2 {
            for i in 0..colors::SKINS.len() {
                out.push((Looks::Skin(part, i), (4 + SWATCH_X + i as i32 * (SWATCH + 2), y + 16 + part as i32 * 16, SWATCH, SWATCH)));
            }
        }
        out
    }

    // ---- Input ----

    pub(super) fn unit_hover(&mut self, p: Option<(i32, i32)>) {
        let in_yard = p.is_some_and(|p| inside(yard_rect(), p));
        // The sprite pointed at in the picker: what it would change.
        let pointed = p.zip(self.unit.as_deref().and_then(|u| u.picker.as_ref())).and_then(|(p, pk)| {
            let list = self.picker_list(pk);
            let i = (0..SHOWN_ROWS * COLS).find(|&s| inside(cell_rect(s), p))? + pk.top * COLS;
            list.get(i as usize).copied()
        });
        let foot = pointed.map(|f| {
            let u = self.unit.as_deref().unwrap();
            match u.picker.as_ref().and_then(|pk| pk.foot.clone()).filter(|(n, ..)| *n == f.name) {
                Some(same) => same,
                None => {
                    let unit = self.faction.unit(&u.id);
                    let now = autorts_sim::art::form(unit.map_or("", |u| u.sprite.as_str()), f.air);
                    let points = |s: &str| self.points_as(&u.id, s).round() as i32;
                    let dp = points(&f.name) - points(unit.map_or("", |u| u.sprite.as_str()));
                    (f.name.clone(), f.radius as i32 - now.radius as i32, dp)
                }
            }
        });
        let Some(u) = self.unit.as_deref_mut() else { return };
        if let Some(pk) = &mut u.picker {
            pk.foot = foot;
        }
        if let Ok(y) = &mut u.yard {
            let at = p.map(|(x, py)| ((x - MID_X).clamp(0, MID_W - 1), (py - YARD_Y).clamp(0, YARD_H - 1)));
            y.play.hover(if in_yard || y.play.dragging() { at } else { None });
        }
    }

    pub(super) fn unit_left_down(&mut self, p: (i32, i32)) {
        if inside(back_rect(), p) {
            // (The way out: the team's screen, or with that held back, the start screen.)
            if self.only_units.is_empty() {
                self.close_unit();
            } else {
                self.top(&Top::Back);
            }
            return;
        }
        if inside(play_rect(), p) {
            self.play();
            return;
        }
        if self.unit_enemy().is_some_and(|b| inside(b.0, p)) {
            self.top(&Top::Enemy);
            return;
        }
        if let Some((id, ..)) = self.unit_tabs().into_iter().find(|t| inside(t.1, p)) {
            if self.unit_open() != Some(id.as_str()) {
                self.open_unit(&id);
            }
            return;
        }
        let Some(u) = self.unit.as_deref() else { return };
        // The picker takes the clicks over the yard, and a click on the yard round it closes it.
        if u.picker.is_some() && p.1 < BAR_Y && p.0 >= MID_X && p.0 < PANEL_X {
            if inside((PK_X, PK_Y, PK_W, PK_H), p) {
                self.picker_down(p);
            } else if let Some(u) = self.unit.as_deref_mut() {
                u.picker = None;
            }
            return;
        }
        if p.0 < LEFT_W {
            let id = u.id.clone();
            match self.looks_rects().into_iter().find(|(_, r)| inside(*r, p)).map(|(l, _)| l) {
                Some(Looks::ChangeSprite) => {
                    if let Some(u) = self.unit.as_deref_mut() {
                        u.picker = if u.picker.is_some() { None } else { Some(Picker::default()) };
                    }
                }
                Some(Looks::Team(i)) => self.top(&Top::Team(i)),
                Some(Looks::Skin(part, i)) => self.set_skin(&id, part, i),
                None => {}
            }
            return;
        }
        if p.0 >= PANEL_X {
            self.panel_down(p);
            return;
        }
        let Some(u) = self.unit.as_deref_mut() else { return };
        if let Some((b, _)) = yard_buttons().into_iter().find(|(_, r)| inside(*r, p)) {
            if b == YardButton::Reset {
                self.make_yard();
                return;
            }
            if let Ok(y) = &mut u.yard {
                y.play.act(match b {
                    YardButton::Pause => &Action::Pause,
                    YardButton::Slower => &Action::Slower,
                    _ => &Action::Faster,
                });
            }
            return;
        }
        let Ok(y) = &mut u.yard else { return };
        if inside(yard_rect(), p) {
            y.play.left_down((p.0 - MID_X, p.1 - YARD_Y), y.cam);
            return;
        }
        let card = y.play.card();
        if let Some(b) = card.iter().enumerate().find(|(i, _)| inside(card_rect(*i), p)).map(|(_, b)| b) {
            y.play.press(b);
        }
    }

    fn picker_down(&mut self, p: (i32, i32)) {
        let sets = self.picker_sets();
        let Some(pk) = self.unit.as_deref().and_then(|u| u.picker.as_ref()) else { return };
        let list = self.picker_list(pk);
        let top = pk.top;
        if inside(close_rect(), p) {
            if let Some(u) = self.unit.as_deref_mut() {
                u.picker = None;
            }
            return;
        }
        let [set_r, size_r] = filter_rects();
        if inside(set_r, p) || inside(size_r, p) {
            let Some(pk) = self.unit.as_deref_mut().and_then(|u| u.picker.as_mut()) else { return };
            if inside(set_r, p) {
                // Every set, then each in turn.
                let at = pk.set.as_ref().and_then(|s| sets.iter().position(|x| x == s));
                pk.set = match at {
                    None => sets.first().cloned(),
                    Some(i) => sets.get(i + 1).cloned(),
                };
            } else {
                pk.size = (pk.size + 1) % SIZES.len();
            }
            pk.top = 0;
            return;
        }
        let Some(s) = (0..SHOWN_ROWS * COLS).find(|&s| inside(cell_rect(s), p)) else { return };
        let Some(f) = list.get((s + top * COLS) as usize) else { return };
        let n = self.sel.clone();
        if let Sel::Node(n) = n {
            let name = f.name.clone();
            self.change(&n, |v| fields::set(v, &[fields::key("sprite")], Value::String(name)));
        }
        if let Some(u) = self.unit.as_deref_mut() {
            u.picker = None;
        }
    }

    pub(super) fn unit_left_up(&mut self, p: (i32, i32)) {
        let Some(Ok(y)) = self.unit.as_deref_mut().map(|u| &mut u.yard) else { return };
        let at = ((p.0 - MID_X).clamp(0, MID_W - 1), (p.1 - YARD_Y).clamp(0, YARD_H - 1));
        y.play.left_up(at, y.cam);
    }

    pub(super) fn unit_right_down(&mut self, p: (i32, i32)) {
        let Some(Ok(y)) = self.unit.as_deref_mut().map(|u| &mut u.yard) else { return };
        if inside(yard_rect(), p) {
            y.play.order_at((p.0 - MID_X, p.1 - YARD_Y), y.cam);
        }
    }

    /// A key on the unit screen (Ctrl and a key are the army-building screen's). Esc closes
    /// the picker, cancels placing, or goes back; the rest are the yard's, as in a match.
    pub(super) fn unit_key(&mut self, k: Key) -> bool {
        let Some(u) = self.unit.as_deref_mut() else { return false };
        if k == Key::Cancel {
            if u.picker.take().is_some() {
                return true;
            }
            if let Ok(y) = &mut u.yard
                && y.play.cancel()
            {
                return true;
            }
            self.close_unit();
            return true;
        }
        let Ok(y) = &mut u.yard else { return false };
        match k {
            Key::Pause | Key::Slower | Key::Faster | Key::Letter(_) | Key::Group(_) => y.play.key(k),
            _ => false,
        }
    }

    /// The wheel scrolls the picker over it, or the stats (as the panel does: false).
    pub(super) fn unit_wheel(&mut self, lines: f64) -> bool {
        let p = self.pointer.unwrap_or((0, 0));
        if p.0 >= PANEL_X {
            return false;
        }
        let rows = self.unit.as_deref().and_then(|u| u.picker.as_ref()).map(|pk| self.picker_list(pk).len() as i32);
        if let (Some(n), true) = (rows, inside((PK_X, PK_Y, PK_W, PK_H), p)) {
            let most = ((n + COLS - 1) / COLS - SHOWN_ROWS).max(0);
            if let Some(pk) = self.unit.as_deref_mut().and_then(|u| u.picker.as_mut()) {
                pk.top = (pk.top - lines.signum() as i32).clamp(0, most);
            }
        }
        true
    }

    /// The arrow keys (or W A S D) move the yard.
    pub(super) fn unit_pan(&mut self, dx: i32, dy: i32) {
        if let Some(Ok(y)) = self.unit.as_deref_mut().map(|u| &mut u.yard) {
            y.cam.scroll(dx, dy, &y.play.game.world.map);
        }
    }

    // ---- Drawing ----

    pub(super) fn unit_draw(&self, fb: &mut Framebuffer) {
        let Some(u) = self.unit.as_deref() else { return };
        fb.fill_rect(0, 0, W, H, palette::PANEL);
        match &u.yard {
            Ok(y) => {
                self.draw_yard(fb, y);
                self.draw_unit_bar(fb, y);
            }
            Err(e) => {
                text(fb, MID_X + 8, YARD_Y + 8, &e.to_uppercase(), palette::HP_LOW);
            }
        }
        fb.fill_rect(MID_X, TOP_H, 1, H - TOP_H, palette::BLACK);
        self.draw_unit_top(fb, u);
        self.draw_looks(fb, u);
        self.draw_stats(fb);
        if let Some(pk) = &u.picker {
            self.draw_picker(fb, u, pk);
        }
        self.draw_popup(fb);
    }

    fn small_button(&self, fb: &mut Framebuffer, (x, y, w, h): Rect, label: &str, edge: Index) {
        let hover = self.pointer.is_some_and(|p| inside((x, y, w, h), p));
        fb.fill_rect(x, y, w, h, if hover { palette::PANEL_LIGHT } else { palette::PANEL_DARK });
        fb.rect_outline(x, y, w, h, edge);
        text(fb, x + (w - text_width(label)) / 2, y + (h - 7) / 2, label, palette::WHITE);
    }

    fn draw_unit_top(&self, fb: &mut Framebuffer, u: &UnitScreen) {
        fb.fill_rect(0, 0, W, TOP_H, palette::PANEL);
        fb.fill_rect(0, TOP_H - 1, W, 1, palette::BLACK);
        self.small_button(fb, back_rect(), if self.only_units.is_empty() { "< TEAM" } else { "MENU" }, palette::TEXT_DIM);
        self.small_button(fb, play_rect(), "PLAY", palette::BAR_WORK);
        // The mode it's part of, then the team and the unit, or the units' tabs.
        let mode = self.mode().title();
        text(fb, 76, 6, mode, palette::BAR_BUILD);
        let x = 76 + text_width(mode) + 12;
        if self.only_units.is_empty() {
            let name = self.faction.unit(&u.id).map_or(String::new(), |x| x.name.to_uppercase());
            // (The team's name is what gives way when there isn't room for both.)
            let unit = format!("  >  {name}");
            let room = (MID_X + 120 - x) / ADVANCE;
            let team = clip(&self.faction.faction.name.to_uppercase(), (room - unit.chars().count() as i32).max(4));
            text(fb, x, 6, &clip(&(team + &unit), room), palette::WHITE);
        }
        for (id, r, label) in self.unit_tabs() {
            self.small_button(fb, r, &label, if id == u.id { palette::WHITE } else { palette::TEXT_DIM });
        }
        let mut right = W - 60;
        if let Some((r, label)) = self.unit_enemy() {
            self.small_button(fb, r, &label, palette::TEXT_DIM);
            right = r.0;
        }
        let saved = if self.dirty { "NOT SAVED" } else { "SAVED" };
        let sx = right - 8 - text_width(saved);
        text(fb, sx, 6, saved, palette::TEXT_DIM);
        if let Some((m, _)) = &self.message {
            let x = self.unit_tabs().iter().map(|t| t.1.0 + t.1.2 + 8).fold(MID_X + 128, i32::max);
            text(fb, x, 6, &clip(m, (sx - 8 - x) / ADVANCE), palette::BAR_BUILD);
        }
    }

    fn draw_yard(&self, fb: &mut Framebuffer, y: &Yard) {
        // The match, drawn on its own; its view's left part shows in the middle.
        let mut v = Framebuffer::new();
        y.play.draw(&mut v, y.cam);
        // Each enemy's aggro radius, round its post, while it's there.
        for (&e, post) in y.foes.iter().zip(&y.posts) {
            if y.play.game.world.unit(e).is_some() {
                dotted_circle(&mut v, post.x / SUB - y.cam.x, post.y / SUB - y.cam.y, (AGGRO / SUB as i64) as i32, palette::WHITE);
            }
        }
        for row in 0..YARD_H as usize {
            let s = row * FB_W;
            let d = (row + YARD_Y as usize) * FB_W + MID_X as usize;
            fb.px[d..d + MID_W as usize].copy_from_slice(&v.px[s..s + MID_W as usize]);
            fb.ground[d..d + MID_W as usize].copy_from_slice(&v.ground[s..s + MID_W as usize]);
            fb.light[d..d + MID_W as usize].copy_from_slice(&v.light[s..s + MID_W as usize]);
        }
        // Its buttons, over the right of its top line.
        let speed = if y.play.paused { "PAUSED".to_string() } else { format!("{}%", crate::play::SPEEDS[y.play.speed]) };
        let bx = yard_buttons()[0].1.0;
        text(fb, bx - 6 - text_width(&speed), YARD_Y + 3, &speed, if y.play.paused { palette::BAR_BUILD } else { palette::TEXT_DIM });
        for (b, (x, by, w, h)) in yard_buttons() {
            let hover = self.pointer.is_some_and(|p| inside((x, by, w, h), p));
            fb.fill_rect(x, by, w, h, if hover { palette::PANEL_LIGHT } else { palette::PANEL });
            let t = match b {
                YardButton::Reset => "RESET",
                YardButton::Pause if y.play.paused => "PLAY",
                YardButton::Pause => "PAUSE",
                YardButton::Slower => "-",
                YardButton::Faster => "+",
            };
            text(fb, x + (w - text_width(t)) / 2, by + 3, t, palette::WHITE);
        }
        // The tip for the card's button under the pointer, or the yard's message, at its foot.
        let card = y.play.card();
        let tip = self.pointer.and_then(|p| card.iter().enumerate().find(|(i, _)| inside(card_rect(*i), p))).map(|(_, b)| match &b.blocked {
            Some(why) => (format!("{} - {why}", b.tip), palette::BAR_BUILD),
            None => (b.tip.clone(), palette::WHITE),
        });
        if let Some((m, c)) = tip.or(y.play.message().map(|m| (m.to_string(), palette::WHITE))) {
            let m = clip(&m, (MID_W - 16) / ADVANCE);
            let w = text_width(&m) + 8;
            let (x, ty) = (MID_X + (MID_W - w) / 2, BAR_Y - 17);
            fb.fill_rect(x, ty, w, 13, palette::PANEL_DARK);
            text(fb, x + 4, ty + 3, &m, c);
        }
    }

    /// Under the yard: what's selected (its name, health and mana) and a match's card for it.
    fn draw_unit_bar(&self, fb: &mut Framebuffer, y: &Yard) {
        fb.fill_rect(MID_X, BAR_Y, MID_W, H - BAR_Y, palette::PANEL);
        fb.fill_rect(MID_X, BAR_Y, MID_W, 1, palette::PANEL_LIGHT);
        let g = &y.play.game;
        let picked = match &y.play.selection {
            Selection::Units(ids) => ids.first().and_then(|&id| {
                let w = g.world.unit(id)?;
                let f = g.fighter(id)?;
                let mana = (g.max_mana(w.owner, w.kind) > 0).then(|| (f.mana / 1000, g.max_mana(w.owner, w.kind) / 1000));
                Some((g.world.kinds[w.kind].name.to_uppercase(), f.hp.max(0) / 1000, g.max_hp(w.kind) / 1000, mana, ids.len()))
            }),
            Selection::Buildings(ids) => ids.first().and_then(|&id| {
                let b = g.building(id)?;
                let k = &g.building_kinds[b.kind];
                Some((k.name.to_uppercase(), b.hp.max(0) / 1000, k.hp / 1000, None, ids.len()))
            }),
            Selection::None => None,
        };
        if let Some((name, hp, max, mana, n)) = picked {
            let (x, ty) = (MID_X + 8, BAR_Y + 4);
            let name = if n > 1 { format!("{name} +{}", n - 1) } else { name };
            text(fb, x, ty, &name, palette::WHITE);
            let mut bx = x + text_width(&name) + 10;
            for (now, most, c) in [(hp, max, palette::HP_GOOD)].into_iter().chain(mana.map(|(m, mm)| (m, mm, palette::MATTER))) {
                fb.fill_rect(bx, ty + 1, 60, 5, palette::BAR_BACK);
                fb.fill_rect(bx, ty + 1, (60 * now / most.max(1)) as i32, 5, c);
                let s = format!("{now}/{most}");
                text(fb, bx + 64, ty, &s, palette::TEXT_DIM);
                bx += 64 + text_width(&s) + 12;
            }
        }
        for (i, b) in y.play.card().iter().enumerate() {
            let (x, by, w, h) = card_rect(i);
            let hover = self.pointer.is_some_and(|p| inside((x, by, w, h), p));
            let chosen = y.play.chosen(&b.action);
            fb.fill_rect(x, by, w, h, if chosen { palette::BAR_WORK } else if hover { palette::PANEL_LIGHT } else { palette::PANEL_DARK });
            fb.rect_outline(x, by, w, h, if b.blocked.is_some() { palette::PANEL } else { palette::TEXT_DIM });
            let c = if b.blocked.is_some() { palette::TEXT_DIM } else { palette::WHITE };
            for (n, l) in b.label.lines().enumerate() {
                text(fb, x + 3, by + 4 + 11 * n as i32, l, c);
            }
            let k = b.key.to_string();
            text(fb, x + w - 3 - text_width(&k), by + h - 10, &k, palette::BAR_BUILD);
        }
    }

    /// The left: the unit's looks, then what the army-building screen sets, greyed.
    fn draw_looks(&self, fb: &mut Framebuffer, u: &UnitScreen) {
        let Some(unit) = self.faction.unit(&u.id) else { return };
        let x = 4;
        let mut y = TOP_H + 4;
        header(fb, 0, y, LEFT_W, "LOOKS");
        y += 14;
        // The sprite it's drawn as, at twice its size if it fits, in its colours. No name: what it
        // portrays is the player's to decide (Henry, 2026-12-18).
        let form = autorts_sim::art::form(&unit.sprite, unit.movement.contains(&Movement::Fly));
        fb.fill_rect(x, y, BOX, BOX, palette::PANEL_DARK);
        fb.rect_outline(x, y, BOX, BOX, palette::PANEL_LIGHT);
        if let Some(f) = icon(form) {
            let s = if f.w.max(f.h) as i32 * 2 <= BOX - 4 { 2 } else { 1 };
            let (fw, fh) = (f.w as i32 * s, f.h as i32 * s);
            blit(fb, f, (x + (BOX - fw) / 2, y + (BOX - fh) / 2), s, &self.unit_table(form), (x + 1, y + 1, BOX - 2, BOX - 2));
        }
        let tx = x + BOX + 6;
        text(fb, tx, y + 4, &form.set.to_uppercase(), palette::TEXT_DIM);
        text(fb, tx, y + 18, &format!("RADIUS {}", form.radius), palette::MATTER);
        if form.radius as i32 >= BIG_RADIUS {
            text(fb, tx, y + 32, "BIG", palette::MATTER);
        }
        let open = u.picker.is_some();
        let team = self.faction.faction.team_color.as_deref().map(|_| colors::team_of(self.faction.faction.team_color.as_deref()));
        let chosen = |name: Option<&str>| name.and_then(|n| colors::SKINS.iter().position(|s| s.0 == n));
        let skins = [chosen(unit.skin.as_deref()), chosen(unit.skin2.as_deref())];
        let mut bottom = y;
        for (l, r) in self.looks_rects() {
            let hover = self.pointer.is_some_and(|p| inside(r, p));
            let (sx, sy, sw, sh) = r;
            bottom = bottom.max(sy + sh);
            let on = match l {
                Looks::ChangeSprite => {
                    self.small_button(fb, r, "CHANGE SPRITE", if open { palette::BAR_WORK } else { palette::TEXT_DIM });
                    continue;
                }
                Looks::Team(i) => {
                    if i == 0 {
                        text(fb, x + 2, sy + 3, "TEAM", palette::TEXT_DIM);
                    }
                    fb.fill_rect(sx, sy, sw, sh, colors::team_index(i));
                    team == Some(i)
                }
                Looks::Skin(part, i) => {
                    if i == 0 {
                        text(fb, x + 2, sy + 3, &format!("COLOR {}", part + 1), palette::TEXT_DIM);
                    }
                    let (main, shade) = colors::skin_index(i);
                    fb.fill_rect(sx, sy, sw, sh, main);
                    fb.fill_rect(sx, sy + sh / 2, sw, sh - sh / 2, shade);
                    skins[part] == Some(i)
                }
            };
            fb.rect_outline(sx - 1, sy - 1, sw + 2, sh + 2, if on { palette::WHITE } else if hover { palette::TEXT_DIM } else { palette::BLACK });
        }
        // Its wires, set on the army-building screen. (Not while the campaign holds that
        // screen back: there's nothing there to name yet.)
        if !self.only_units.is_empty() {
            return;
        }
        y = bottom + 8;
        header(fb, 0, y, LEFT_W, "TEAM SCREEN");
        y += 14;
        for row in self.link_rows(&Node::Unit(u.id.clone())) {
            let Field::Link { node, .. } = &row.field else { continue };
            if y > H - 10 {
                break;
            }
            text(fb, x + 2, y, &clip(&row.label, 12), palette::TEXT_DIM);
            text(fb, x + 80, y, &clip(&self.name(node), (LEFT_W - 84) / ADVANCE), palette::TEXT_DIM);
            y += 10;
        }
    }

    /// The right: the unit's points, what breaks a rule, and its rows.
    fn draw_stats(&self, fb: &mut Framebuffer) {
        fb.fill_rect(PANEL_X, TOP_H, PANEL_W, H - TOP_H, palette::PANEL);
        fb.fill_rect(PANEL_X, TOP_H, 1, H - TOP_H, palette::BLACK);
        let Sel::Node(n) = &self.sel else { return };
        let (x, mut y) = (PANEL_X + 6, TOP_H + 6);
        match self.item(n) {
            Some(it) => {
                let max = self.socket(n).and_then(|s| s.max);
                let pts = format!("{:.0}", if max.is_some() { it.socket_points() } else { it.points });
                text_scaled(fb, x, y, &pts, if it.breaks_rules() { palette::HP_LOW } else { palette::BAR_BUILD }, 2);
                let after = x + text_width(&pts) * 2 + 8;
                match max {
                    Some(max) => {
                        text(fb, after, y + 4, &format!("OF {max:.0} POINTS"), palette::TEXT_DIM);
                        socket_bar(fb, x, y + 18, 160, 4, it.socket_points(), max);
                    }
                    None => {
                        text(fb, after, y + 4, "POINTS", palette::TEXT_DIM);
                    }
                }
            }
            None => {
                text(fb, x, y + 4, "NO POINTS", palette::TEXT_DIM);
            }
        }
        y = TOP_H + 4 + HEAD_H - 6;
        for (l, c) in self.item_lines(n) {
            text(fb, x, y, &l, c);
            y += 10;
        }
        self.draw_rows(fb, n);
    }

    /// The sprite picker, over the yard: every form that moves as the unit does, by set, without
    /// names; two filters narrow it, and it scrolls. The one pointed at shows what it changes at
    /// its foot: "RADIUS 29 (+17), PTS -1" (Henry's wording, 2026-12-18), uncoloured: fewer
    /// points is good, so red would mislead.
    fn draw_picker(&self, fb: &mut Framebuffer, u: &UnitScreen, pk: &Picker) {
        let (x0, y0, w, h) = (PK_X, PK_Y, PK_W, PK_H);
        fb.fill_rect(x0, y0, w, h, palette::PANEL);
        fb.rect_outline(x0 - 1, y0 - 1, w + 2, h + 2, palette::BLACK);
        fb.rect_outline(x0, y0, w, h, palette::PANEL_LIGHT);
        fb.fill_rect(x0 + 1, y0 + 1, w - 2, 13, palette::PANEL_DARK);
        let flies = self.unit_flies();
        text(fb, x0 + 6, y0 + 4, if flies { "CHOOSE A SPRITE: AIR FORMS" } else { "CHOOSE A SPRITE: GROUND FORMS" }, palette::WHITE);
        let (cx, cy, ..) = close_rect();
        text(fb, cx + 3, cy + 3, "X", palette::WHITE);
        let list = self.picker_list(pk);
        let set = pk.set.as_deref().map_or("ALL".to_string(), str::to_uppercase);
        for ((label, value), (bx, by, bw, bh)) in [("SET", set.as_str()), ("SIZE", SIZES[pk.size])].into_iter().zip(filter_rects()) {
            text(fb, bx - 4 - text_width(label), by + 3, label, palette::TEXT_DIM);
            let hover = self.pointer.is_some_and(|p| inside((bx, by, bw, bh), p));
            fb.fill_rect(bx, by, bw, bh, if hover { palette::PANEL_LIGHT } else { palette::PANEL_DARK });
            fb.rect_outline(bx, by, bw, bh, palette::TEXT_DIM);
            text(fb, bx + 4, by + 3, &clip(value, (bw - 16) / ADVANCE), palette::WHITE);
            text(fb, bx + bw - 9, by + 3, "V", palette::TEXT_DIM);
        }
        let count = format!("{} SPRITES", list.len());
        text(fb, x0 + w - 8 - text_width(&count), y0 + 23, &count, palette::TEXT_DIM);
        let unit = self.faction.unit(&u.id);
        let cur = autorts_sim::art::form(unit.map_or("", |u| u.sprite.as_str()), flies);
        for s in 0..SHOWN_ROWS * COLS {
            let Some(form) = list.get((s + pk.top * COLS) as usize) else { break };
            let (cx, cy, cw, ch) = cell_rect(s);
            fb.fill_rect(cx, cy, cw, ch, palette::PANEL_DARK);
            if let Some(f) = icon(form) {
                blit(fb, f, (cx + (cw - f.w as i32) / 2, cy + (ch - f.h as i32) / 2), 1, &self.unit_table(form), (cx, cy, cw, ch));
            }
            let on = form.name == cur.name;
            let pointed = self.pointer.is_some_and(|p| inside((cx, cy, cw, ch), p));
            let edge = if on { palette::WHITE } else if pointed { palette::BAR_BUILD } else { palette::PANEL_LIGHT };
            fb.rect_outline(cx, cy, cw, ch, edge);
            if on || pointed {
                fb.rect_outline(cx + 1, cy + 1, cw - 2, ch - 2, edge);
            }
        }
        // The scroll bar.
        let rows = (list.len() as i32 + COLS - 1) / COLS;
        let (sx, sh) = (x0 + w - 10, SHOWN_ROWS * PITCH_Y - 4);
        fb.fill_rect(sx, GRID_Y, 5, sh, palette::BAR_BACK);
        if rows > 0 {
            let (a, b) = (pk.top.min(rows), (pk.top + SHOWN_ROWS).min(rows));
            fb.fill_rect(sx, GRID_Y + sh * a / rows, 5, (sh * (b - a) / rows).max(4), palette::PANEL_LIGHT);
        }
        let fy = y0 + h - 22;
        fb.fill_rect(x0 + 1, fy, w - 2, 1, palette::PANEL_DARK);
        if let Some((name, dr, dp)) = &pk.foot {
            let r = list.iter().find(|f| f.name == *name).map_or(0, |f| f.radius);
            text(fb, x0 + 8, fy + 8, &format!("RADIUS {r} ({dr:+}), PTS {dp:+}"), palette::WHITE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use autorts_sim::data::Resource;

    /// A screen on the second example team, saved in a folder of its own.
    fn editor(name: &str) -> Editor {
        let d = std::env::temp_dir().join(format!("autorts-unit-screen-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("replays")).unwrap();
        let mut e = Editor::open_last(&d.join("replays"), Mode::Sockets);
        e.open(&Source::Example(1));
        e
    }

    fn click(e: &mut Editor, p: (i32, i32)) {
        e.hover(Some(p));
        e.left_down(p);
        e.left_up(p);
    }

    fn center(r: Rect) -> (i32, i32) {
        (r.0 + r.2 / 2, r.1 + r.3 / 2)
    }

    fn labels(e: &Editor) -> Vec<String> {
        e.rows().into_iter().map(|r| r.label).collect()
    }

    fn yard_of(e: &Editor) -> &Yard {
        e.unit.as_deref().unwrap().yard.as_ref().unwrap()
    }

    /// Henry, 2026-12-18: unit stats behind "open unit", with a "show all stats" checkbox.
    /// Henry, 2026-12-19: "The player should design a unit in the single unit design
    /// screen, but not need to check the full team design screen at first."
    #[test]
    fn in_the_campaign_the_units_screen_is_all_there_is_at_first() {
        use crate::campaign_screen::Campaign;
        let replays = std::env::temp_dir().join(format!("autorts-unit-only-{}", std::process::id())).join("replays");
        let c = Campaign::trial(&replays, autorts_sim::campaign::level("3").unwrap());
        let mut e = Editor::campaign(Box::new(c));
        // The level's new unit, and a tab for each unit that plays in it.
        assert_eq!(e.unit_open(), Some("fighter_2"));
        assert_eq!((e.mode(), yard_of(&e).play.mode), (Mode::Campaign, Mode::Campaign));
        let tabs: Vec<String> = e.unit_tabs().into_iter().map(|t| t.2).collect();
        assert_eq!(tabs, ["WORKER", "FIGHTER", "SECOND FIGHTER"]);
        let tab = e.unit_tabs()[1].1;
        click(&mut e, center(tab));
        assert_eq!(e.unit_open(), Some("fighter_1"));
        // There's no way to the team's screen: Esc stays.
        for _ in 0..3 {
            e.key(Key::Cancel);
        }
        assert_eq!(e.unit_open(), Some("fighter_1"));
        // It's still the unit's screen in full: its stats change.
        e.all_stats = true;
        assert!(labels(&e).iter().any(|l| l == "HEALTH"));
        // PLAY goes on to the level, and where < TEAM was, MENU leaves.
        click(&mut e, center(play_rect()));
        assert!(e.go && !e.back);
        e.go = false;
        click(&mut e, center(back_rect()));
        assert!(e.back && e.unit_open().is_some());
    }

    #[test]
    fn open_unit_has_its_stats_and_the_army_screen_its_name_and_wires() {
        let mut e = editor("open");
        e.select("hydralisk");
        let l = labels(&e);
        assert!(l.contains(&"NAME".into()) && l.contains(&"WIRED TO".into()) && !l.contains(&"HEALTH".into()), "{l:?}");
        // SHOW ALL STATS splays them here, and again hides them.
        let at = center(e.stats_rect());
        click(&mut e, at);
        assert!(labels(&e).contains(&"HEALTH".into()));
        click(&mut e, at);
        assert!(!labels(&e).contains(&"HEALTH".into()));
        // OPEN UNIT: its stats, without its wires (read-only on the left) or its sprite (LOOKS).
        let at = center(e.open_rect());
        click(&mut e, at);
        assert_eq!(e.unit_open(), Some("hydralisk"));
        let l = labels(&e);
        assert!(l.contains(&"HEALTH".into()) && !l.contains(&"WIRED TO".into()) && !l.contains(&"SPRITE".into()), "{l:?}");
        // < TEAM goes back, the unit still selected.
        click(&mut e, center(back_rect()));
        assert_eq!(e.unit_open(), None);
        assert_eq!(e.sel, Sel::Node(Node::Unit("hydralisk".into())));
    }

    /// The yard: the unit fights an enemy, and it all starts over once one side is gone (here the
    /// unit, given 10 health).
    #[test]
    fn the_yard_fights_and_starts_over() {
        let mut e = editor("yard");
        e.select("hydralisk");
        e.faction.units.iter_mut().find(|u| u.id == "hydralisk").unwrap().health = 10.0;
        e.open_unit("hydralisk");
        let foes_hp = |e: &Editor| {
            let y = yard_of(e);
            y.foes.iter().map(|&f| y.play.game.fighter(f).map_or(0, |f| f.hp)).sum::<i64>()
        };
        let full = foes_hp(&e);
        // A right click on the toad.
        let y = yard_of(&e);
        let at = on_screen(&e, y.play.game.world.unit(y.foes[0]).unwrap().pos);
        e.right_down(at);
        let mut ended = false;
        for _ in 0..24 * 60 {
            e.step();
            let y = yard_of(&e);
            let g = &y.play.game;
            if g.world.unit(y.ours).is_none() || y.foes.iter().all(|&f| g.world.unit(f).is_none()) {
                ended = true;
                break;
            }
        }
        assert!(ended, "a minute and both sides still stand");
        for _ in 0..AGAIN + 2 {
            e.step();
        }
        assert_eq!(foes_hp(&e), full);
        assert_eq!(yard_of(&e).play.game.world.units.len(), 4);
    }

    /// Where a world pixel is on the screen, with the yard looking where it does.
    fn on_screen(e: &Editor, p: Pos) -> (i32, i32) {
        let cam = yard_of(e).cam;
        (p.x / SUB - cam.x + MID_X, p.y / SUB - cam.y + YARD_Y)
    }

    /// Manual control (Henry, 2026-12-18: "traditional RTS manual unit control"): MOVE and a
    /// click walks the unit there, a right click on an enemy sets it on, STOP stops it.
    #[test]
    fn the_unit_is_moved_and_set_on_by_hand() {
        use autorts_sim::combat::Order;
        let mut e = editor("manual");
        e.select("hydralisk");
        e.open_unit("hydralisk");
        let labels: Vec<String> = yard_of(&e).play.card().iter().map(|b| b.label.clone()).collect();
        assert_eq!(labels[..4], ["MOVE", "ATTACK", "STOP", "HOLD"]);
        // South, between the cliff and the base.
        let to = Pos::new(29 * TILE, 27 * TILE + TILE / 2);
        click(&mut e, center(card_rect(0)));
        let at = on_screen(&e, to);
        click(&mut e, at);
        // (Once there, with no orders, it holds its ground.)
        let mut there = false;
        for _ in 0..24 * 4 {
            e.step();
            let y = yard_of(&e);
            there |= y.play.game.world.unit(y.ours).unwrap().pos.dist(to) < TILE as i64;
        }
        assert!(there);
        let y = yard_of(&e);
        // A right click on the toad.
        let toad = y.foes[0];
        let at = on_screen(&e, y.play.game.world.unit(toad).unwrap().pos);
        e.right_down(at);
        let y = yard_of(&e);
        assert_eq!(y.play.game.fighter(y.ours).unwrap().order, Order::Attack(Target::Unit(toad)));
        click(&mut e, center(card_rect(2)));
        let y = yard_of(&e);
        assert_eq!(y.play.game.fighter(y.ours).unwrap().order, Order::Idle);
    }

    /// Henry, 2026-12-19: "the target dummy units should be selectable". A click on each enemy,
    /// wherever it stands, picks it, and so does a click on the enemy base.
    #[test]
    fn the_dummies_and_the_enemy_base_can_be_selected() {
        let mut e = editor("dummies");
        e.select("hydralisk");
        e.open_unit("hydralisk");
        for i in 0..3 {
            let y = yard_of(&e);
            let foe = y.foes[i];
            let at = on_screen(&e, y.play.game.world.unit(foe).unwrap().pos);
            click(&mut e, at);
            assert_eq!(yard_of(&e).play.selection, Selection::Units(vec![foe]), "dummy {i}");
        }
        let y = yard_of(&e);
        let base = y.play.game.buildings.iter().find(|b| b.owner == 2 && y.play.game.building_kinds[b.kind].name == "Enemy base").unwrap();
        let (id, p) = (base.id, Pos::new(base.x * TILE + TILE, base.y * TILE + TILE));
        let at = on_screen(&e, p);
        click(&mut e, at);
        assert_eq!(yard_of(&e).play.selection, Selection::Buildings(vec![id]));
        // And a right click sets the unit on the Beetle, up on the plateau out of its sight.
        let y = yard_of(&e);
        let (ours, beetle) = (y.ours, y.foes[1]);
        let at = on_screen(&e, y.play.game.world.unit(ours).unwrap().pos);
        click(&mut e, at);
        assert_eq!(yard_of(&e).play.selection, Selection::Units(vec![ours]));
        let at = on_screen(&e, yard_of(&e).play.game.world.unit(beetle).unwrap().pos);
        e.right_down(at);
        for _ in 0..24 {
            e.step();
        }
        let y = yard_of(&e);
        assert_eq!(y.play.game.fighter(ours).unwrap().order, autorts_sim::combat::Order::Attack(Target::Unit(beetle)));
    }

    /// Henry, 2026-12-19: "the AI shouldn't control the player's unit in the unit design
    /// screen". Sent within sight of the Toad, the unit stays where it was sent; and a worker
    /// waits to be told to gather.
    #[test]
    fn the_players_unit_goes_nowhere_it_isnt_sent() {
        let mut e = editor("told");
        e.select("hydralisk");
        e.open_unit("hydralisk");
        let to = Pos::new(29 * TILE, 27 * TILE + TILE / 2);
        click(&mut e, center(card_rect(0)));
        let at = on_screen(&e, to);
        click(&mut e, at);
        for _ in 0..24 * 8 {
            e.step();
        }
        let y = yard_of(&e);
        let pos = y.play.game.world.unit(y.ours).unwrap().pos;
        assert!(pos.dist(to) < TILE as i64, "{pos:?}");
        let mut e = editor("told-worker");
        e.select("drone");
        e.open_unit("drone");
        let start = { let y = yard_of(&e); y.play.game.world.unit(y.ours).unwrap().pos };
        for _ in 0..24 * 3 {
            e.step();
        }
        let y = yard_of(&e);
        assert!(!y.play.game.jobs.contains_key(&y.ours) && y.play.game.tasks.get(&y.ours).is_none());
        assert_eq!(y.play.game.world.unit(y.ours).unwrap().pos, start);
    }

    /// The cliff (Henry, 2026-12-18: "so people can test their climbing"): from the plateau, a
    /// unit that climbs goes straight down its south face; one that only walks goes round by the
    /// ramp.
    #[test]
    fn a_climber_goes_down_the_cliff_and_a_walker_goes_round() {
        let top = Pos::new(23 * TILE + TILE / 2, 23 * TILE + TILE / 2);
        let below = Pos::new(23 * TILE + TILE / 2, 27 * TILE);
        let arrives = |climbs: bool| {
            let mut e = editor(if climbs { "climber" } else { "walker" });
            e.select("hydralisk");
            if climbs {
                e.faction.units.iter_mut().find(|u| u.id == "hydralisk").unwrap().movement.push(Movement::Climb);
            }
            e.open_unit("hydralisk");
            let go = |e: &mut Editor, to: Pos| {
                let at = on_screen(e, to);
                e.right_down(at);
                (0..24 * 10).position(|_| {
                    e.step();
                    let y = yard_of(e);
                    y.play.game.world.unit(y.ours).is_some_and(|u| u.pos.dist(to) < TILE as i64)
                })
            };
            go(&mut e, top).expect("up on the plateau");
            go(&mut e, below)
        };
        let climber = arrives(true).expect("the climber gets down");
        let walker = arrives(false);
        assert!(walker.is_none_or(|w| w > climber * 2), "the climber in {climber} ticks, the walker in {walker:?}");
    }

    /// A worker in the yard: a right click on a patch sets it gathering there.
    #[test]
    fn a_worker_gathers_by_hand() {
        use autorts_sim::game::Task;
        let mut e = editor("worker");
        e.select("drone");
        e.open_unit("drone");
        let y = yard_of(&e);
        let ours = y.play.game.world.unit(y.ours).unwrap().pos;
        let patch = y
            .play
            .game
            .nodes
            .iter()
            .filter(|n| n.resource == Resource::Matter)
            .map(|n| Pos::new((n.rect.0 * 2 + n.rect.2) * TILE / 2, (n.rect.1 * 2 + n.rect.3) * TILE / 2))
            .filter(|&p| inside(yard_rect(), on_screen(&e, p)))
            .min_by_key(|p| (p.dist(ours), p.x, p.y))
            .unwrap();
        let at = on_screen(&e, patch);
        e.right_down(at);
        for _ in 0..24 * 3 {
            e.step();
        }
        let y = yard_of(&e);
        assert!(matches!(y.play.game.tasks.get(&y.ours), Some(Task::Gather { resource: Resource::Matter, .. })), "{:?}", y.play.game.tasks.get(&y.ours));
    }

    /// An ability on the card, used by hand: the Siege Tank's Siege Mode, and the screen turns
    /// into the sieged form's ("the screen changes to whatever form the unit is in").
    #[test]
    fn an_ability_is_used_by_hand_and_the_screen_follows_the_form() {
        let mut e = editor("ability");
        e.open(&Source::Example(2));
        e.select("siege_tank");
        e.open_unit("siege_tank");
        let card = yard_of(&e).play.card();
        let i = card.iter().position(|b| b.label == "SIEGE\nMODE").expect("a Siege Mode button");
        assert!(card[i].blocked.is_none());
        click(&mut e, center(card_rect(i)));
        for _ in 0..24 * 20 {
            e.step();
        }
        assert_eq!(e.unit_open(), Some("siege_tank_sieged"));
        assert_eq!(e.sel, Sel::Node(Node::Unit("siege_tank_sieged".into())));
    }

    /// CHANGE SPRITE's picker sets the sprite, and the yard is made again with it; the team's
    /// colour and the unit's are set from the left.
    #[test]
    fn the_looks_change_the_team_and_the_yard() {
        let mut e = editor("looks");
        e.select("hydralisk");
        e.open_unit("hydralisk");
        let at = |e: &Editor, l: Looks| center(e.looks_rects().into_iter().find(|(x, _)| *x == l).unwrap().1);
        let p = at(&e, Looks::ChangeSprite);
        click(&mut e, p);
        let first = e.picker_list(&Picker::default())[0];
        assert!(first.name != e.faction.unit("hydralisk").unwrap().sprite);
        click(&mut e, center(cell_rect(0)));
        assert!(e.unit.as_deref().unwrap().picker.is_none());
        assert_eq!(e.faction.unit("hydralisk").unwrap().sprite, first.name);
        e.step();
        let y = yard_of(&e);
        let w = y.play.game.world.unit(y.ours).unwrap();
        assert_eq!(y.play.game.world.kinds[w.kind].radius, first.radius as i32 * SUB);
        // The team's colour, and the unit's first.
        let p = at(&e, Looks::Team(3));
        click(&mut e, p);
        assert_eq!(e.faction.faction.team_color.as_deref(), Some(colors::TEAM[3].0));
        let p = at(&e, Looks::Skin(0, 2));
        click(&mut e, p);
        assert_eq!(e.faction.unit("hydralisk").unwrap().skin.as_deref(), Some(colors::SKINS[2].0));
    }
}
