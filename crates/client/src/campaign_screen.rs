//! **The campaign** (`Mode::Campaign`): one screen after another (Henry, 2026-12-19: "Just keep it as a
//! progression from one screen to the next. The player shouldn't even need to
//! figure out they have to press build team before pressing play, it should just
//! go to the right screen").
//!
//! For each level, in order (`Stage`):
//!
//! - its **card**: where it is, its name, and the plot's lines ("Add some sort of
//!   placeholder plot"). It waits to be read;
//! - the **star map**: the marker goes from the level just won to this one, by
//!   itself ("a little star map that functions like the mario overworld, but the
//!   player doesn't have to control it, it just shows you going from one level to
//!   the next");
//! - where the army's hero opens, the **pick** of one of the three heroes for it;
//! - the place to **design**: at first one unit's own screen ("The player should
//!   design a unit in the single unit design screen, but not need to check the full
//!   team design screen at first"), and from the level the level file names on, the
//!   whole team's ("don't show the full team design screen until several levels
//!   in"). Its PLAY goes on;
//! - the **level**. Won, it's the next level's card. Lost, a card saying so and
//!   the place to design again.
//!
//! Sockets are filled in with what they start from as they open, so a level can
//! always be played without a visit to the team.
//!
//! What's won and the team as the player has made it are kept in two files in a
//! `campaign` folder beside the replays: `progress.toml` and `team.toml`.
//!
//! The cards are the one place with sentences: the plot is told in them. Everything
//! else is names and numbers (Henry: "icons and numbers", a couple of words at
//! most). *Claude's choices, all placeholders:* the plot (`story` in the level
//! file), the map's look (dots for stars, a disc a world with one of its
//! creatures on it, a dot a level, home at the top right and the worlds from the
//! far left back towards it), and the cards' layout.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use autorts_sim::campaign::{self, Genre, Level, Progress, levels};
use autorts_sim::data::{Faction, Movement};

use crate::colors;
use crate::font::{text, text_scaled, text_width};
use crate::palette::{self, Index, Palette};
use crate::play::{HUMAN_BOT, Play, Result_};
use crate::present::{FB_H, FB_W, Framebuffer};
use crate::screens::{ScreenButton, button, clock_seed, inside};
use crate::sprites::{Frame, SpriteSet, Table};
use crate::unit_art::{Colours, Shown};

const W: i32 = FB_W as i32;
const H: i32 = FB_H as i32;

/// A card's left edge, and where its lines start.
const CARD_X: i32 = 170;
const CARD_Y: i32 = 120;
/// How many letters a line of the plot holds, at twice the font's size.
const LINE_CHARS: usize = 52;
/// The card's button: NEXT, or RETRY.
const NEXT: (i32, i32, i32, i32) = (CARD_X, H - 110, 120, 28);
const MENU: (i32, i32, i32, i32) = (W - 66, 8, 56, 16);
/// The heroes to pick the army's from: a box each, with its button under it.
const PICK_Y: i32 = 200;
const PICK_W: i32 = 150;
const PICK_H: i32 = 110;

/// The map: a world's disc, the gap between its levels' dots, and how far under
/// the disc they are.
const WORLD_R: i32 = 30;
const DOT_GAP: i32 = 24;
const DOTS_UNDER: i32 = 20;
/// The marker's speed, in pixels a tick, and the ticks the map stays once it's there.
const SPEED: f64 = 6.0;
const HOLD: u32 = 24;

/// Where the campaign is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The level's card. Waits to be read.
    Story,
    /// The star map: the marker goes to the level by itself, and then it goes on.
    Map,
    /// The three heroes, one to pick for the army.
    Pick,
    /// The place to design before the level (see `Campaign::design`): the scene
    /// opens it, and its PLAY goes on to the level.
    Design,
    /// The level: the scene starts it.
    Play,
    /// The level was lost: a card, then the place to design again.
    Lost,
    /// After the last level.
    End,
}

/// Where the player designs before a level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Design {
    /// One unit's own screen, with the team's held back.
    Unit(String),
    /// The whole team's screen.
    Team,
}

/// What a button on the campaign's screens does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CampaignAction {
    /// On to the next screen. (A click anywhere on a card or the map does too.)
    Next,
    /// Back to the start screen.
    Menu,
    /// Makes the army's hero a copy of one of the heroes, by its socket.
    Pick(String),
}

pub struct Campaign {
    /// Where replays go: the start screen's folder. The campaign's own is beside it.
    pub dir: PathBuf,
    pub progress: Progress,
    pub team: Faction,
    /// The level it's at, by its place in the list.
    pub chosen: usize,
    pub stage: Stage,
    /// Ticks into the stage: how far along the map's trip is.
    t: u32,
    /// The level the marker sets out from on the map: the one just won. None: it's
    /// at the level already.
    pub from: Option<usize>,
    pointer: Option<(i32, i32)>,
    /// Set by MENU.
    pub back: bool,
    /// Something that went wrong, to say on the card.
    pub note: Option<String>,
    /// A level being tried from the command line: winning it changes nothing saved.
    pub trial: bool,
}

/// The folder the campaign's files are in: `campaign`, beside the replays folder.
pub fn campaign_dir(replays: &Path) -> PathBuf {
    replays.parent().map_or_else(|| PathBuf::from("campaign"), |p| p.join("campaign"))
}

pub fn team_file(replays: &Path) -> PathBuf {
    campaign_dir(replays).join("team.toml")
}

fn genre_word(g: Genre) -> &'static str {
    match g {
        Genre::Match => "MATCH",
        Genre::Towers => "TOWERS",
        Genre::Hero => "HERO",
        Genre::Fliers => "FLIERS",
        Genre::Lanes => "LANES",
    }
}

/// A world on the map: its name, its creature set, where its disc is, and its
/// levels by their place in the list.
struct World {
    name: &'static str,
    set: &'static str,
    at: (i32, i32),
    levels: Vec<usize>,
}

impl World {
    /// The creature shown on it, by its form's name.
    fn creature(&self) -> Option<&'static str> {
        autorts_sim::art::forms().iter().find(|f| f.set == self.set && !f.air).map(|f| f.name.as_str())
    }
}

/// The worlds, in the order they're first met. The first is home, where it
/// starts and ends: the top right. The others run from the far left back towards
/// it, up and down by turns, so the way home is the way across the map.
fn worlds() -> Vec<World> {
    let mut out: Vec<World> = Vec::new();
    for (i, l) in levels().iter().enumerate() {
        match out.iter_mut().find(|w| w.name == l.world) {
            Some(w) => w.levels.push(i),
            None => out.push(World { name: &l.world, set: &l.set, at: (0, 0), levels: vec![i] }),
        }
    }
    let far = (out.len() as i32 - 2).max(1);
    for (k, w) in out.iter_mut().enumerate() {
        let k = k as i32;
        w.at = if k == 0 { (W - 90, 150) } else { (140 + (k - 1) * 580 / far, if k % 2 == 1 { 290 } else { 210 }) };
    }
    out
}

/// Where a level's dot is: in a row under its world.
fn dot(worlds: &[World], level: usize) -> (i32, i32) {
    for w in worlds {
        if let Some(j) = w.levels.iter().position(|&i| i == level) {
            let n = w.levels.len() as i32;
            return (w.at.0 + (2 * j as i32 - (n - 1)) * DOT_GAP / 2, w.at.1 + WORLD_R + DOTS_UNDER);
        }
    }
    (0, 0)
}

/// Whether the way between two dots is a jump across the map (the teleport) and
/// not a walk: drawn as an arc under everything else.
fn jump(a: (i32, i32), b: (i32, i32)) -> bool {
    (a.0 - b.0).abs() > W / 2
}

/// A point on the way from one dot to another, `u` of the way along.
fn along(a: (i32, i32), b: (i32, i32), u: f64) -> (i32, i32) {
    let (ax, ay, bx, by) = (a.0 as f64, a.1 as f64, b.0 as f64, b.1 as f64);
    if jump(a, b) {
        let (cx, cy) = ((ax + bx) / 2.0, H as f64 + 20.0);
        let v = 1.0 - u;
        ((v * v * ax + 2.0 * u * v * cx + u * u * bx).round() as i32, (v * v * ay + 2.0 * u * v * cy + u * u * by).round() as i32)
    } else {
        ((ax + (bx - ax) * u).round() as i32, (ay + (by - ay) * u).round() as i32)
    }
}

fn disc(fb: &mut Framebuffer, (cx, cy): (i32, i32), r: i32, c: Index) {
    for dy in -r..=r {
        let half = (((r * r - dy * dy) as f64).sqrt()).round() as i32;
        fb.fill_rect(cx - half, cy + dy, 2 * half + 1, 1, c);
    }
}

/// A sprite's frame, its middle at a point, at `scale` times its size.
fn blit(fb: &mut Framebuffer, f: &Frame, table: &Table, (cx, cy): (i32, i32), scale: i32) {
    let set = SpriteSet::shared();
    let (x, y) = (cx - f.w as i32 * scale / 2, cy - f.h as i32 * scale / 2);
    for r in 0..f.h {
        for c in 0..f.w {
            let i = set.pixel(f, c, r);
            if i != 0 {
                fb.fill_rect(x + c as i32 * scale, y + r as i32 * scale, scale, scale, table[i as usize]);
            }
        }
    }
}

/// A line of the plot, broken at spaces to fit the card.
fn wrap(line: &str, chars: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in line.split_whitespace() {
        let last = out.last_mut().unwrap();
        if !last.is_empty() && last.len() + 1 + word.len() > chars {
            out.push(word.to_string());
        } else {
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(word);
        }
    }
    out
}

impl Campaign {
    /// The campaign as it was left: what's won, and the team, with the sockets of every
    /// level reached open and filled in. It opens on the card of the level it's at.
    pub fn open(replays: &Path) -> Campaign {
        let dir = campaign_dir(replays);
        let progress = std::fs::read_to_string(dir.join("progress.toml")).map(|t| Progress::parse(&t)).unwrap_or_default();
        let saved = std::fs::read_to_string(dir.join("team.toml")).ok().and_then(|t| Faction::parse(&t).ok());
        let fresh = saved.is_none();
        let mut team = saved.unwrap_or_else(campaign::base_team);
        campaign::adopt_new_sockets(&mut team);
        let opened = campaign::open_sockets(&mut team, &progress);
        let filled = campaign::fill_new(&mut team);
        let chosen = progress.next();
        let stage = if levels().iter().all(|l| progress.has_won(&l.id)) { Stage::End } else { Stage::Story };
        let c = Campaign { dir: replays.to_path_buf(), progress, team, chosen, stage, t: 0, from: None, pointer: None, back: false, note: None, trial: false };
        if fresh || !opened.is_empty() || filled {
            c.save();
        }
        c
    }

    /// A campaign nothing of which is saved, with the team someone reaching a level
    /// would have: for trying it from a level on. It opens on that level's card, as
    /// if the one before had just been won.
    pub fn trial(replays: &Path, level: &Level) -> Campaign {
        let mut progress = Progress::default();
        for l in levels().iter().take_while(|l| l.id != level.id) {
            progress.win(&l.id);
        }
        let chosen = levels().iter().position(|l| l.id == level.id).unwrap_or(0);
        let mut team = campaign::sample_team(&level.id);
        // (At the level that opens the army's hero, the pick is still to make.)
        if level.opens.iter().any(|o| o == campaign::ARMY_HERO)
            && let Some(s) = team.units.iter_mut().find(|u| u.id == campaign::ARMY_HERO).and_then(|u| u.socket.as_mut())
        {
            s.empty = true;
        }
        Campaign { dir: replays.to_path_buf(), progress, team, chosen, stage: Stage::Story, t: 0, from: chosen.checked_sub(1), pointer: None, back: false, note: None, trial: true }
    }

    /// Saves what's won and the team. (Nothing is said if it can't: the next save tries
    /// again.)
    pub fn save(&self) {
        if self.trial {
            return;
        }
        let dir = campaign_dir(&self.dir);
        if std::fs::create_dir_all(&dir).is_ok() {
            let _ = std::fs::write(dir.join("progress.toml"), self.progress.text());
            let _ = std::fs::write(dir.join("team.toml"), self.team.to_toml());
        }
    }

    pub fn level(&self) -> &'static Level {
        &levels()[self.chosen.min(levels().len() - 1)]
    }

    /// The sockets the level needs filled in that aren't, by name.
    pub fn missing(&self) -> Vec<String> {
        let l = self.level();
        if l.team.is_some() { Vec::new() } else { campaign::missing(l, &self.team) }
    }

    /// Where the player designs before the level: nowhere where the level brings its
    /// own team or names no unit; a unit's own screen at first; the whole team's from
    /// the level the level file names on.
    pub fn design(&self) -> Option<Design> {
        let l = self.level();
        if l.team.is_some() {
            None
        } else if campaign::team_screen_at(self.chosen) {
            Some(Design::Team)
        } else {
            l.design.clone().filter(|id| self.team.units.iter().any(|u| u.id == *id)).map(Design::Unit)
        }
    }

    /// The units with a screen of their own before the level, while the team's is
    /// held back: those that play in it, in the team's order.
    pub fn design_units(&self) -> Vec<String> {
        campaign::team_for(self.level(), &self.team).map(|f| f.units.iter().map(|u| u.id.clone()).collect()).unwrap_or_default()
    }

    /// The heroes the army's hero can be made a copy of, while its socket is open
    /// and still empty (Henry, 2026-12-19: "then at the end, you pick one to add to
    /// your army"): each one's socket and name.
    pub fn picks(&self) -> Vec<(String, String)> {
        let empty = self.team.units.iter().find(|u| u.id == campaign::ARMY_HERO).and_then(|u| u.socket.as_ref()).is_some_and(|s| s.empty);
        if !empty {
            return Vec::new();
        }
        campaign::heroes_to_pick(&self.team).into_iter().map(|id| (campaign::socket_name(&self.team, &id), id)).map(|(name, id)| (id, name)).collect()
    }

    fn go(&mut self, stage: Stage) {
        self.stage = stage;
        self.t = 0;
        self.note = None;
    }

    /// What comes after the map, or a loss: the pick if it's still to make, then the
    /// place to design if there is one, then the level.
    fn before_the_level(&self) -> Stage {
        if !self.picks().is_empty() {
            Stage::Pick
        } else if self.design().is_some() {
            Stage::Design
        } else {
            Stage::Play
        }
    }

    /// The ticks the marker takes to get to the level on the map.
    fn trip(&self) -> u32 {
        let Some(from) = self.from else { return 0 };
        let w = worlds();
        let (a, b) = (dot(&w, from), dot(&w, self.chosen));
        let far = (((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)) as f64).sqrt();
        ((far / SPEED) as u32).clamp(20, 60)
    }

    /// The buttons: what each does, where it is, and its label.
    pub fn buttons(&self) -> Vec<ScreenButton<CampaignAction>> {
        let mut out = vec![(CampaignAction::Menu, MENU, "MENU".to_string(), false)];
        match self.stage {
            Stage::Story => out.push((CampaignAction::Next, NEXT, "NEXT".into(), false)),
            Stage::Lost => out.push((CampaignAction::Next, NEXT, "RETRY".into(), false)),
            Stage::Pick => {
                for (i, (id, name)) in self.picks().into_iter().enumerate() {
                    out.push((CampaignAction::Pick(id), (CARD_X + i as i32 * (PICK_W + 20), PICK_Y + PICK_H + 6, PICK_W, 24), name.to_uppercase(), false));
                }
            }
            _ => {}
        }
        out
    }

    pub fn act(&mut self, a: &CampaignAction) {
        match a {
            CampaignAction::Next => match self.stage {
                Stage::Story => self.go(Stage::Map),
                Stage::Map | Stage::Lost => self.go(self.before_the_level()),
                _ => {}
            },
            CampaignAction::Menu => self.back = true,
            CampaignAction::Pick(id) => match campaign::pick_hero(&mut self.team, id) {
                Ok(()) => {
                    self.save();
                    self.go(self.before_the_level());
                }
                Err(e) => self.note = Some(e),
            },
        }
    }

    /// One tick: the marker moves, and once it's been there a moment the map goes on.
    pub fn step(&mut self) {
        self.t += 1;
        if self.stage == Stage::Map && self.t >= self.trip() + HOLD {
            self.act(&CampaignAction::Next);
        }
    }

    pub fn hover(&mut self, p: Option<(i32, i32)>) {
        self.pointer = p;
    }

    /// A button, or anywhere on a card or the map to go on.
    pub fn left_down(&mut self, p: (i32, i32)) {
        match self.buttons().into_iter().find(|b| inside(b.1, p)) {
            Some((a, ..)) => self.act(&a),
            None if matches!(self.stage, Stage::Story | Stage::Map | Stage::Lost) => self.act(&CampaignAction::Next),
            None => {}
        }
    }

    /// The level, set up to play.
    pub fn start(&mut self) -> Result<Play, String> {
        let level = self.level();
        let seed = clock_seed();
        let run = campaign::start(level, &self.team, seed)?;
        let bots = autorts_bot::campaign::bots(level, &run.game, HUMAN_BOT, seed)?;
        Ok(Play::level(run, bots.into()))
    }

    /// The level is over. Won: it's counted, the next level's sockets open and are
    /// filled in, and it's the next level's card (after the last, the end). Lost:
    /// the card that says so. Left: its card again.
    pub fn finished(&mut self, result: Option<Result_>) {
        let id = self.level().id.clone();
        match result {
            Some(Result_::Won) => {
                self.progress.win(&id);
                campaign::open_sockets(&mut self.team, &self.progress);
                campaign::fill_new(&mut self.team);
                self.save();
                if self.chosen + 1 >= levels().len() {
                    self.go(Stage::End);
                } else {
                    self.from = Some(self.chosen);
                    self.chosen += 1;
                    self.go(Stage::Story);
                }
            }
            Some(Result_::Lost) => self.go(Stage::Lost),
            _ => {
                self.from = None;
                self.go(Stage::Story);
            }
        }
    }

    pub fn draw(&self, fb: &mut Framebuffer) {
        match self.stage {
            Stage::Map => self.draw_map(fb),
            Stage::Pick => self.draw_pick(fb),
            Stage::End => self.draw_card(fb, "", "BATTLEGRAM", None, campaign::ending()),
            Stage::Lost => self.draw_card(fb, &self.level().world, &self.level().name, Some(("LOST", palette::HP_LOW)), &[]),
            Stage::Story | Stage::Design | Stage::Play => {
                let l = self.level();
                self.draw_card(fb, &l.world, &l.name, Some((genre_word(l.genre), palette::TEXT_DIM)), &l.story);
                // What the level opens, by name.
                let news: Vec<String> = l.opens.iter().map(|id| campaign::socket_name(&self.team, id).to_uppercase()).collect();
                if !news.is_empty() {
                    let y = NEXT.1 - 24;
                    text(fb, CARD_X, y, "NEW", palette::TEXT_DIM);
                    text(fb, CARD_X + text_width("NEW") + 10, y, &news.join(", "), palette::BAR_BUILD);
                }
            }
        }
        for (_, r, label, _) in self.buttons() {
            button(fb, r, &label, false, self.pointer.is_some_and(|p| inside(r, p)));
        }
        if let Some(n) = &self.note {
            text(fb, CARD_X + NEXT.2 + 16, NEXT.1 + 10, n, palette::HP_LOW);
        }
    }

    /// A card: where it is, a name in big letters, a word under it, and the plot's lines.
    fn draw_card(&self, fb: &mut Framebuffer, world: &str, name: &str, word: Option<(&str, Index)>, lines: &[String]) {
        fb.fill_rect(0, 0, W, H, palette::BLACK);
        text(fb, CARD_X, CARD_Y, &world.to_uppercase(), palette::TEXT_DIM);
        text_scaled(fb, CARD_X, CARD_Y + 14, &name.to_uppercase(), palette::WHITE, 3);
        if let Some((w, c)) = word {
            text_scaled(fb, CARD_X, CARD_Y + 44, w, c, 2);
        }
        let mut y = CARD_Y + 84;
        for line in lines {
            for part in wrap(line, LINE_CHARS) {
                text_scaled(fb, CARD_X, y, &part.to_uppercase(), palette::WHITE, 2);
                y += 20;
            }
            y += 8;
        }
    }

    pub fn palette(&self) -> Palette {
        self.colours().screen(colors::team_of(None))
    }

    /// The colours for the creatures shown, all as they're drawn: the map's worlds have one
    /// each on them, and the pick its heroes.
    fn colours(&self) -> Arc<Colours> {
        let mut shown = Shown::default();
        for c in worlds().iter().filter_map(World::creature) {
            shown.form(c, [None; 2]);
        }
        for (a, ..) in self.buttons() {
            if let CampaignAction::Pick(id) = a && let Some(u) = self.team.units.iter().find(|u| u.id == id) {
                shown.form(&u.sprite, [None; 2]);
            }
        }
        Colours::of(&shown)
    }

    /// The three heroes, each as it's drawn, over its name.
    fn draw_pick(&self, fb: &mut Framebuffer) {
        self.draw_card(fb, &self.level().world, &campaign::socket_name(&self.team, campaign::ARMY_HERO), None, &[]);
        for (a, (x, _, w, _), ..) in self.buttons() {
            let CampaignAction::Pick(id) = a else { continue };
            fb.fill_rect(x, PICK_Y, w, PICK_H, palette::PANEL_DARK);
            fb.rect_outline(x, PICK_Y, w, PICK_H, palette::PANEL_LIGHT);
            let Some(u) = self.team.units.iter().find(|u| u.id == id) else { continue };
            let form = autorts_sim::art::form(&u.sprite, u.movement.contains(&Movement::Fly));
            if let Some(f) = SpriteSet::shared().icon(form.name.trim_end_matches("_air"), form.air) {
                let scale = if f.w.max(f.h) as i32 * 2 <= PICK_H - 8 { 2 } else { 1 };
                blit(fb, f, &self.colours().form(&form.name, [None; 2]), (x + w / 2, PICK_Y + PICK_H / 2), scale);
            }
        }
    }

    /// The star map: the worlds, the levels under them, the way between, and the
    /// marker, on its way from the level just won or at the level it's at.
    fn draw_map(&self, fb: &mut Framebuffer) {
        fb.fill_rect(0, 0, W, H, palette::BLACK);
        // Stars: the same ones each time.
        let mut seed = 0x2545_f491u32;
        for k in 0..170 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let x = (seed >> 8) as i32 % W;
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let y = (seed >> 8) as i32 % H;
            fb.set(x, y, if k % 6 == 0 { palette::WHITE } else if k % 2 == 0 { palette::TEXT_DIM } else { palette::PANEL_LIGHT });
        }
        text_scaled(fb, 24, 16, "BATTLEGRAM", palette::WHITE, 2);
        let worlds = worlds();
        let trip = self.trip();
        let arrived = self.from.is_none() || self.t >= trip;
        // The way: a dot every few pixels, brighter where it's been travelled.
        for i in 1..levels().len() {
            let (a, b) = (dot(&worlds, i - 1), dot(&worlds, i));
            let leap = jump(a, b);
            let been = i < self.chosen || (i == self.chosen && arrived);
            let steps = if leap { 90 } else { (((a.0 - b.0).abs() + (a.1 - b.1).abs()) / 4).max(1) };
            let c = if leap { palette::MANA } else if been { palette::WHITE } else { palette::PANEL_LIGHT };
            for s in 0..=steps {
                let (x, y) = along(a, b, s as f64 / steps as f64);
                fb.set(x, y, c);
            }
        }
        // The worlds: a disc each, one of its creatures on it, its name over it.
        let colours = self.colours();
        const FILL: [Index; 5] = [palette::BASE, palette::WATER, palette::HIGH, palette::DRY, palette::ROCK];
        for (k, w) in worlds.iter().enumerate() {
            disc(fb, w.at, WORLD_R, palette::TEXT_DIM);
            disc(fb, w.at, WORLD_R - 1, FILL[k % FILL.len()]);
            let creature = w.creature().and_then(|c| Some((c, SpriteSet::shared().icon(c, false)?)));
            if let Some((name, f)) = creature.filter(|(_, f)| (f.w.max(f.h) as i32) < 2 * WORLD_R) {
                blit(fb, f, &colours.form(name, [None; 2]), w.at, 1);
            }
            let name = w.name.to_uppercase();
            text(fb, w.at.0 - text_width(&name) / 2, w.at.1 - WORLD_R - 14, &name, palette::TEXT_DIM);
        }
        // The levels: won, the one it's at, and those to come.
        for i in 0..levels().len() {
            let (x, y) = dot(&worlds, i);
            if self.progress.has_won(&levels()[i].id) {
                disc(fb, (x, y), 4, palette::BAR_WORK);
            } else if i == self.chosen {
                disc(fb, (x, y), 5, palette::WHITE);
                disc(fb, (x, y), 3, palette::BLACK);
            } else {
                disc(fb, (x, y), 3, palette::TEXT_DIM);
                disc(fb, (x, y), 2, palette::BLACK);
            }
        }
        // The level it's at, by name, under its dot.
        let l = self.level();
        let (x, y) = dot(&worlds, self.chosen);
        let label = format!("{} {}", l.id, l.name).to_uppercase();
        text(fb, (x - text_width(&label) / 2).clamp(4, W - 4 - text_width(&label)), y + 12, &label, palette::WHITE);
        // The marker.
        let at = match self.from {
            Some(from) if !arrived => along(dot(&worlds, from), (x, y), self.t as f64 / trip.max(1) as f64),
            _ => (x, y),
        };
        disc(fb, at, 6, palette::BAR_BUILD);
        disc(fb, at, 4, palette::BLACK);
        disc(fb, at, 2, palette::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("autorts-campaign-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d.join("replays")
    }

    fn click(c: &mut Campaign, a: CampaignAction) {
        let (_, (x, y, w, h), ..) = c.buttons().into_iter().find(|b| b.0 == a).unwrap_or_else(|| panic!("no button for {a:?}"));
        c.left_down((x + w / 2, y + h / 2));
    }

    /// Clicks through the cards and lets the map run, to the place to design or the
    /// level: whichever the campaign stops at next.
    fn on(c: &mut Campaign) -> Stage {
        for _ in 0..400 {
            match c.stage {
                Stage::Story | Stage::Lost => click(c, CampaignAction::Next),
                Stage::Map => c.step(),
                _ => break,
            }
        }
        c.stage
    }

    #[test]
    fn a_new_campaign_starts_at_the_openings_card_with_every_socket_locked() {
        let d = dir("new");
        let mut c = Campaign::open(&d);
        assert_eq!((c.chosen, c.level().id.as_str(), c.stage), (0, "p", Stage::Story));
        assert!(team_file(&d).exists(), "the team is saved from the start");
        assert!(autorts_sim::templates::sockets(&c.team).values().all(|s| s.locked && s.empty));
        // The opening brings its own team: its card, the map, and straight in.
        assert_eq!(c.design(), None);
        click(&mut c, CampaignAction::Next);
        assert_eq!(c.stage, Stage::Map);
        assert_eq!(on(&mut c), Stage::Play);
        c.start().unwrap();
    }

    /// Henry, 2026-12-19: "Just keep it as a progression from one screen to the next.
    /// The player shouldn't even need to figure out they have to press build team
    /// before pressing play, it should just go to the right screen."
    #[test]
    fn winning_a_level_goes_on_to_the_next_ones_card_map_and_unit_and_is_remembered() {
        let d = dir("win");
        let mut c = Campaign::open(&d);
        c.finished(Some(Result_::Won));
        assert_eq!((c.level().id.as_str(), c.stage, c.from), ("1", Stage::Story, Some(0)));
        // Its sockets are open and filled in with what they start from: nothing's
        // missing, with no visit to the team.
        assert!(c.missing().is_empty());
        // Its card is read; the map shows the trip there and goes on by itself; then
        // it's the new fighter's own screen.
        click(&mut c, CampaignAction::Next);
        assert_eq!(c.stage, Stage::Map);
        let trip = c.trip();
        assert!(trip >= 20);
        for _ in 0..trip {
            c.step();
        }
        assert_eq!(c.stage, Stage::Map, "it stays a moment once it's there");
        assert_eq!(on(&mut c), Stage::Design);
        assert_eq!(c.design(), Some(Design::Unit("fighter_1".into())));
        assert_eq!(c.design_units(), ["worker", "fighter_1"]);
        c.start().unwrap();
        // Opened again, it's where it was left, at the level's card.
        let again = Campaign::open(&d);
        assert!(again.progress.has_won("p"));
        assert_eq!((again.chosen, again.stage, again.from), (1, Stage::Story, None));
        assert!(again.missing().is_empty());
    }

    /// A click on the map skips the wait, and MENU leaves from any of the campaign's
    /// own screens.
    #[test]
    fn the_map_can_be_skipped_and_menu_leaves() {
        let mut c = Campaign::trial(&dir("skip"), campaign::level("3").unwrap());
        click(&mut c, CampaignAction::Next);
        assert_eq!(c.stage, Stage::Map);
        c.left_down((400, 400));
        assert_eq!(c.stage, Stage::Design);
        for stage in [Stage::Story, Stage::Map, Stage::Lost, Stage::End] {
            let mut c = Campaign::trial(&dir("menu"), campaign::level("3").unwrap());
            c.stage = stage;
            click(&mut c, CampaignAction::Menu);
            assert!(c.back, "{stage:?}");
        }
    }

    #[test]
    fn a_lost_level_says_so_and_goes_back_to_the_place_to_design() {
        let d = dir("lost");
        let mut c = Campaign::trial(&d, campaign::level("1").unwrap());
        c.finished(Some(Result_::Lost));
        assert_eq!((c.chosen, c.stage), (1, Stage::Lost));
        assert!(!c.progress.has_won("1"));
        let retry: Vec<String> = c.buttons().into_iter().filter(|b| b.0 == CampaignAction::Next).map(|b| b.2).collect();
        assert_eq!(retry, ["RETRY"]);
        assert_eq!(on(&mut c), Stage::Design);
        // Where there's nothing to design, it's the level again.
        let mut c = Campaign::open(&d);
        c.finished(Some(Result_::Lost));
        assert_eq!(on(&mut c), Stage::Play);
        // A level left is its card again.
        c.finished(None);
        assert_eq!((c.stage, c.from), (Stage::Story, None));
    }

    /// Henry, 2026-12-19: "don't show the full team design screen until several
    /// levels in", and "The player should design a unit in the single unit design
    /// screen, but not need to check the full team design screen at first".
    #[test]
    fn the_place_to_design_is_one_units_screen_at_first_and_the_teams_later() {
        let design = |id: &str| Campaign::trial(&dir("design"), campaign::level(id).unwrap()).design();
        let unit = |u: &str| Some(Design::Unit(u.into()));
        assert_eq!(design("p"), None);
        assert_eq!(design("1"), unit("fighter_1"));
        assert_eq!(design("2"), None, "the tower is lent as it is");
        assert_eq!(design("3"), unit("fighter_2"));
        assert_eq!(design("4.1"), unit("hero_1"));
        assert_eq!(design("4.2"), unit("hero_2"));
        assert_eq!(design("4.3"), unit("hero_3"));
        for id in ["5", "6", "7", "8", "9", "10", "11", "12", "r"] {
            assert_eq!(design(id), Some(Design::Team), "level {id}");
        }
        // The units with a tab each, while the team's screen is held back: those that
        // play in the level.
        let tabs = |id: &str| Campaign::trial(&dir("tabs"), campaign::level(id).unwrap()).design_units();
        assert_eq!(tabs("3"), ["worker", "fighter_1", "fighter_2"]);
        assert_eq!(tabs("4.2"), ["hero_1", "hero_2"]);
    }

    /// "Add some sort of placeholder plot": every level has lines for its card, short
    /// enough to fit, and there are lines for after the last.
    #[test]
    fn every_level_has_a_card_that_fits() {
        for l in levels() {
            assert!(!l.story.is_empty(), "level {} has no lines", l.id);
            let rows: usize = l.story.iter().map(|s| wrap(s, LINE_CHARS).len()).sum();
            assert!(rows <= 7 && l.story.len() <= 3, "level {}: {rows} rows", l.id);
            for row in l.story.iter().flat_map(|s| wrap(s, LINE_CHARS)) {
                assert!(row.len() <= LINE_CHARS, "{row}");
            }
        }
        assert!(!campaign::ending().is_empty());
        // After the last level: the end, which stays.
        let mut c = Campaign::trial(&dir("end"), campaign::level("r").unwrap());
        c.finished(Some(Result_::Won));
        assert_eq!(c.stage, Stage::End);
        c.act(&CampaignAction::Next);
        c.left_down((400, 300));
        assert_eq!(c.stage, Stage::End);
    }

    /// From the level the level file names on, the place to design is the whole
    /// team's screen: MENU and PLAY along its top, and PLAY wants what the level
    /// needs filled in.
    #[test]
    fn from_the_fifth_level_the_place_to_design_is_the_whole_teams_screen() {
        use crate::blueprint::{Editor, Top};
        let mut c = Campaign::trial(&dir("team"), campaign::level("5").unwrap());
        assert_eq!(on(&mut c), Stage::Pick);
        click(&mut c, CampaignAction::Pick("hero_1".into()));
        let mut e = Editor::campaign(Box::new(c));
        assert_eq!(e.unit_open(), None);
        assert!(e.only_units.is_empty());
        let labels: Vec<String> = e.top_buttons().into_iter().filter(|b| !matches!(b.0, Top::Team(_))).map(|b| b.2).collect();
        assert_eq!(labels, ["SAVE", "MENU", "PLAY"]);
        e.top(&Top::Play);
        assert!(e.go);
        e.go = false;
        e.faction.units.iter_mut().find(|u| u.id == "worker").unwrap().socket.as_mut().unwrap().empty = true;
        e.top(&Top::Play);
        assert!(!e.go, "the level needs a worker");
    }

    /// The whole run, as the window makes it: a card, the map by itself, the unit's
    /// own screen, PLAY, the level; lost, the card that says so and the unit's screen
    /// again; won, the next level's card.
    #[test]
    fn the_screens_follow_each_other_by_themselves() {
        use crate::scene::Scene;
        let mut s = Scene::Campaign(Box::new(Campaign::trial(&dir("scene"), campaign::level("1").unwrap())));
        let until_it_changes = |s: &mut Scene| assert!((0..300).any(|_| s.step()), "it never went on");
        assert!(s.screen_click((400, 300)), "the card is read");
        until_it_changes(&mut s);
        let e = s.editor_mut().expect("the fighter's own screen");
        assert_eq!(e.unit_open(), Some("fighter_1"));
        e.play();
        until_it_changes(&mut s);
        assert!(matches!(s, Scene::Level(..)));
        let lose = |s: &mut Scene, how: Result_| {
            let p = s.play_mut().unwrap();
            p.result = Some(how);
            p.done = true;
        };
        lose(&mut s, Result_::Lost);
        until_it_changes(&mut s);
        let Scene::Campaign(c) = &s else { panic!("the card that says it's lost") };
        assert_eq!(c.stage, Stage::Lost);
        assert!(s.screen_click((NEXT.0 + 5, NEXT.1 + 5)));
        until_it_changes(&mut s);
        let e = s.editor_mut().expect("the fighter's own screen again");
        // MENU there keeps the team and leaves; PLAY goes on.
        e.play();
        until_it_changes(&mut s);
        lose(&mut s, Result_::Won);
        until_it_changes(&mut s);
        let Scene::Campaign(c) = &s else { panic!("the next level's card") };
        assert_eq!((c.level().id.as_str(), c.stage), ("2", Stage::Story));
        // Level 2 has nothing to design: its card, the map, and straight in.
        assert!(s.screen_click((400, 300)));
        until_it_changes(&mut s);
        assert!(matches!(s, Scene::Level(..)));
    }

    /// The map: every level has a dot of its own on the screen, home (where it starts
    /// and ends) is one world, and the marker gets from each level to the next.
    #[test]
    fn the_map_has_a_dot_for_every_level_and_the_marker_gets_there() {
        let w = worlds();
        assert_eq!(w.iter().map(|w| w.name).collect::<Vec<_>>(), ["Grand Arena", "World 1", "World 2", "World 3", "World 4"]);
        assert_eq!(w[0].levels, [0, levels().len() - 1]);
        let dots: Vec<(i32, i32)> = (0..levels().len()).map(|i| dot(&w, i)).collect();
        for (i, d) in dots.iter().enumerate() {
            assert!(d.0 > 20 && d.0 < W - 20 && d.1 > 40 && d.1 < H - 40, "level {i} at {d:?}");
            assert!(dots.iter().filter(|o| *o == d).count() == 1, "two levels at {d:?}");
        }
        for i in 1..dots.len() {
            let (a, b) = (dots[i - 1], dots[i]);
            assert_eq!((along(a, b, 0.0), along(a, b, 1.0)), (a, b));
            // (Only the teleport is a jump, and it stays on the screen.)
            assert_eq!(jump(a, b), i == 1);
            let mid = along(a, b, 0.5);
            assert!(mid.1 < H - 20, "{mid:?}");
        }
    }

    #[test]
    fn every_level_starts_from_its_card_with_the_team_someone_reaching_it_would_have() {
        for l in levels() {
            let mut c = Campaign::trial(&dir("trial"), l);
            assert!(c.missing().is_empty(), "level {}: {:?}", l.id, c.missing());
            // Its card, the map, the pick where it's still to make, and the place to
            // design or the level.
            let mut at = on(&mut c);
            if at == Stage::Pick {
                let pick = c.picks()[0].0.clone();
                click(&mut c, CampaignAction::Pick(pick));
                at = c.stage;
            }
            assert_eq!(at, if c.design().is_some() { Stage::Design } else { Stage::Play }, "level {}", l.id);
            let mut p = c.start().unwrap_or_else(|e| panic!("level {}: {e}", l.id));
            assert_eq!(p.manual, l.manual(), "level {}", l.id);
            for _ in 0..48 {
                p.step();
            }
            assert_eq!(p.hud_text().is_some(), l.scripted(), "level {}: {:?}", l.id, p.hud_text());
            // A trial saves nothing.
            c.finished(Some(Result_::Won));
            assert!(!campaign_dir(&c.dir).exists());
        }
    }

    fn level_play(id: &str) -> Play {
        Campaign::trial(&dir("play"), campaign::level(id).unwrap()).start().unwrap()
    }

    /// Tower defense is played with the card: a tower chosen and placed is paid for and
    /// put up by a worker, with nobody playing the player's side.
    #[test]
    fn a_tower_placed_from_the_card_gets_built() {
        use crate::play::Action;
        let mut p = level_play("2");
        let button = p.card().into_iter().find(|b| b.label.starts_with("TOWER")).expect("a tower button");
        assert_eq!(button.blocked, None, "it can be afforded at the start");
        assert!(matches!(button.action, Action::Place(_)));
        p.act(&button.action);
        // Beside the hall, on the plateau.
        let cam = p.start_camera();
        let hall = autorts_sim::campaign::core(&p.game, 1);
        let at = (hall.x / autorts_sim::terrain::SUB - cam.x - 5 * 32, hall.y / autorts_sim::terrain::SUB - cam.y);
        p.left_down(at, cam);
        p.left_up(at, cam);
        assert_eq!((p.placing, p.message_text()), (None, None));
        for _ in 0..40 * 24 {
            p.step();
        }
        let towers = p.game.buildings.iter().filter(|b| b.owner == 1 && b.complete && p.game.building_kinds[b.kind].id == "tower").count();
        assert_eq!(towers, 1);
        assert_eq!(p.game.player(1).matter_milli / 1000, 400 - 135);
    }

    /// The heroes are ordered by hand: a right click on the ground sends them there,
    /// all three at the start, when all are selected.
    #[test]
    fn the_heroes_go_where_theyre_sent() {
        for (id, heroes) in [("4.1", 1), ("4.3", 3)] {
            let mut p = level_play(id);
            let ids = p.script.as_ref().unwrap().heroes.clone();
            assert_eq!(ids.len(), heroes);
            let was: Vec<_> = ids.iter().map(|&h| p.game.world.unit(h).unwrap().pos).collect();
            let cam = p.start_camera();
            p.order_at((crate::view::VIEW_W / 2 + 200, crate::view::VIEW_H / 2), cam);
            for _ in 0..48 {
                p.step();
            }
            for (h, was) in ids.iter().zip(&was) {
                let now = p.game.world.unit(*h).unwrap().pos;
                assert!(now.x > was.x + autorts_sim::terrain::TILE, "level {id}: {was:?} to {now:?}");
            }
        }
    }

    /// A hero's ability is its own from the start: on its card, ready to use.
    #[test]
    fn a_heros_ability_is_on_its_card_from_the_start() {
        let p = level_play("4.1");
        let frenzy = p.card().into_iter().find(|b| b.label.starts_with("FRENZY")).expect("the ability's button");
        assert_eq!(frenzy.blocked, None);
    }

    /// Henry, 2026-12-19: "then at the end, you pick one to add to your army, but it
    /// saves them and you get your original 3 back for level 11".
    #[test]
    fn after_the_last_part_one_hero_is_picked_for_the_army() {
        let d = dir("pick");
        let mut c = Campaign::open(&d);
        for id in ["p", "1", "2", "3", "4.1", "4.2"] {
            assert_eq!(c.level().id, id);
            c.finished(Some(Result_::Won));
            assert!(c.picks().is_empty(), "after {id}");
            assert_ne!(on(&mut c), Stage::Pick);
        }
        // The three heroes designed (here, as they start out), the last part is won:
        // after the next level's card and the map comes the pick, and then the team's
        // screen, shown for the first time.
        assert_eq!(c.level().id, "4.3");
        c.finished(Some(Result_::Won));
        assert_eq!(on(&mut c), Stage::Pick);
        let picks: Vec<String> = c.buttons().into_iter().filter(|b| matches!(b.0, CampaignAction::Pick(_))).map(|b| b.2).collect();
        assert_eq!(picks, ["FIRST HERO", "SECOND HERO", "THIRD HERO"]);
        click(&mut c, CampaignAction::Pick("hero_3".into()));
        assert_eq!((c.stage, c.design()), (Stage::Design, Some(Design::Team)));
        assert!(c.picks().is_empty(), "it's picked");
        let sprite = |c: &Campaign, id: &str| c.team.units.iter().find(|u| u.id == id).unwrap().sprite.clone();
        assert_eq!(sprite(&c, "hero"), sprite(&c, "hero_3"));
        // It's saved, and the three are still there for the second hero level.
        let again = Campaign::open(&d);
        assert_eq!(sprite(&again, "hero"), "salamander");
        assert!(campaign::missing(campaign::level("11").unwrap(), &again.team).is_empty());
    }

    /// Tried from the first part (`--campaign-at 4.1`), the parts follow each other
    /// as they would in the campaign: each won opens the next hero, with its own
    /// screen to design it on.
    #[test]
    fn the_three_parts_follow_each_other_when_tried_from_the_first() {
        let mut c = Campaign::trial(&dir("parts"), campaign::level("4.1").unwrap());
        for (next, hero) in [("4.2", "hero_2"), ("4.3", "hero_3")] {
            c.finished(Some(Result_::Won));
            assert_eq!(c.level().id, next);
            // The next hero is there to design, as it starts out.
            assert!(c.missing().is_empty());
            assert_eq!((on(&mut c), c.design()), (Stage::Design, Some(Design::Unit(hero.into()))));
            let p = c.start().unwrap_or_else(|e| panic!("level {next}: {e}"));
            assert_eq!(p.script.as_ref().unwrap().heroes.len(), if next == "4.2" { 2 } else { 3 });
        }
        c.finished(Some(Result_::Won));
        assert_eq!((c.level().id.as_str(), c.picks().len()), ("5", 3));
        assert!(!campaign_dir(&c.dir).exists(), "a trial saves nothing");
    }

    /// In the opening the projector trains what its buttons say, and the units walk at
    /// the other projector by themselves. However it goes, it's cut off as won.
    #[test]
    fn the_openings_units_are_trained_from_the_card_and_walk_off() {
        use crate::play::Action;
        let mut p = level_play("p");
        let train: Vec<Action> = p.card().into_iter().map(|b| b.action).filter(|a| matches!(a, Action::Train(..))).collect();
        assert_eq!(train.len(), 9, "the nine champions");
        assert!(!p.card().iter().any(|b| matches!(b.action, Action::Automate(_))), "there's no bot to hand the projector to");
        let home = autorts_sim::campaign::core(&p.game, 1);
        let (mut most, mut furthest) = (0, 0);
        for tick in 0..160 * 24 {
            // Everything it can make, again and again.
            if tick % 48 == 0 {
                for a in &train {
                    p.act(a);
                }
            }
            p.step();
            let mine: Vec<_> = p.game.world.units.iter().filter(|u| u.owner == 1).collect();
            most = most.max(mine.len());
            furthest = furthest.max(mine.iter().map(|u| u.pos.x - home.x).max().unwrap_or(0) / autorts_sim::terrain::TILE);
            if p.result.is_some() {
                break;
            }
        }
        assert!(most >= 12, "{most} units at once");
        assert!(furthest >= 20, "none got {furthest} tiles from home");
        assert_eq!(p.result, Some(Result_::Won));
    }

    #[test]
    fn the_levels_show_their_numbers_along_the_top() {
        let hud = |id: &str| {
            let mut c = Campaign::trial(&dir("hud"), campaign::level(id).unwrap());
            let mut p = c.start().unwrap();
            p.step();
            p.hud_text().unwrap()
        };
        assert_eq!(hud("2"), "WAVE 0/8   NEXT 0:15   LIVES 20");
        assert_eq!(hud("4.1"), "WAVE 0/7   NEXT 0:05   LEVEL 1   XP 0/50");
        assert_eq!(hud("4.3"), "WAVE 0/8   NEXT 0:05   LEVEL 1   XP 0/45");
        assert_eq!(hud("7"), "WAVE 0/2   NEXT 0:45   GATE 0/5");
        assert_eq!(hud("p"), "WAVE 0   2:29");
        assert_eq!(hud("6"), "WAVE 0   NEXT 0:10");
    }
}
