//! The draft: a deck picked card by card, then a battle.
//!
//! Henry, 2026-12-19: "Let's start this with a test mode where it just presents with a series
//! of choices at the same rarity (choose a rare, choose 2 uncommons, 3 commons, repeat twice,
//! battle)." And: "Display once at the beginning an explanation screen explaining the anatomy
//! of a card." "You still pick your team color". "For now, let's keep the worker a separate
//! choice from everything else ... Just present three worker options".
//!
//! So: the screen that explains a card (the first time, and behind `?` after), the worker
//! out of three, twelve picks out of three each, and the deck laid out with BATTLE under it.
//! The battle is an ordinary match against the newest bot with a deck drafted by chance, and
//! comes back here. The team colour's swatches are along the top the whole way.
//!
//! What the card under the pointer does is said on a strip by it (`describe`).
//!
//! *Claude's draft*: the layout of every screen here.

use std::path::{Path, PathBuf};

use autorts_bot::matches::Setup;
use autorts_sim::cards::{self, Card, DRAFT, Deck, OFFERED, Rarity};
use autorts_sim::data::{Building, Unit};
use autorts_sim::game::MAPS;
use autorts_sim::rng::Rng;

use crate::card::{self, Art, CARD_H, CARD_W, Face, MINI_H, MINI_W};
use crate::colors;
use crate::describe;
use crate::font::{text, text_scaled, text_width};
use crate::palette::{self, Index, Palette};
use crate::play::{NEWEST_BOT, Play, Result_};
use crate::present::{FB_H, FB_W, Framebuffer};
use crate::screens::{button, clock_seed, inside};

const W: i32 = FB_W as i32;
const H: i32 = FB_H as i32;

type Rect = (i32, i32, i32, i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The screen that explains a card.
    Anatomy,
    Worker,
    Pick,
    /// The deck, whole: ready for a battle.
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftAction {
    /// Go on: from the screen that explains a card, or into the battle.
    Next,
    Worker(usize),
    Pick(usize),
    Team(usize),
    /// The screen that explains a card, again.
    Explain,
    /// A new draft.
    Again,
    Menu,
}

pub struct Draft {
    /// Where replays go. The mark that the explaining screen has been shown is kept beside it.
    pub dir: PathBuf,
    pub stage: Stage,
    /// Where the explaining screen goes on to.
    after: Stage,
    rng: Rng,
    workers: Vec<Unit>,
    worker: Option<usize>,
    /// The cards picked so far, with their units.
    picked: Vec<(Card, Unit)>,
    /// The cards to pick from now.
    offers: Vec<(Card, Unit)>,
    /// The team colour, by its place in `colors::TEAM`.
    pub team: usize,
    pointer: Option<(i32, i32)>,
    pub back: bool,
    /// Set when the battle is asked for.
    pub go: bool,
    /// How the last battle ended.
    pub result: Option<Result_>,
    /// Why a battle wouldn't start.
    pub note: Option<String>,
    /// Nothing is saved: for screenshots and tests.
    trial: bool,
}

/// Where the cards keep what they remember, beside the replays.
pub fn cards_dir(replays: &Path) -> PathBuf {
    replays.parent().map_or_else(|| PathBuf::from("cards"), |p| p.join("cards"))
}

// ---- Where things are ----

/// One of three cards side by side.
fn of_three(i: usize) -> Rect {
    const GAP: i32 = 40;
    let left = (W - 3 * CARD_W - 2 * GAP) / 2;
    (left + i as i32 * (CARD_W + GAP), 50, CARD_W, CARD_H)
}

/// How far apart the deck's cards are when it's laid out whole, each over the one before.
const SPREAD: i32 = 62;
const SPREAD_Y: i32 = 56;

fn spread_x(i: usize) -> i32 {
    let n = 1 + DRAFT.len() as i32;
    (W - (n - 1) * SPREAD - CARD_W) / 2 + i as i32 * SPREAD
}

const SWATCH: i32 = 16;

fn swatch(i: usize) -> Rect {
    (W - 108 - (colors::TEAM.len() - i) as i32 * (SWATCH + 2), 11, SWATCH, SWATCH)
}

/// The deck's places along the bottom (Henry chose this of three looks, 2026-12-20: "The
/// board actually seems to work better, we'll need to watch how it generalizes to other
/// shapes"): a building's height, the room between places under one building and between
/// buildings.
const BUILDING_H: i32 = 18;
const BOARD_GAP: i32 = 2;
const BOARD_SPLIT: i32 = 14;

/// The deck's buildings in the order they come, each with the places it trains: the Hall the
/// worker's (place 0), and each rarity's building its cards'.
fn groups() -> Vec<(&'static Building, Vec<usize>)> {
    let base = cards::base();
    let all = cards::cards();
    let mut out = Vec::new();
    out.extend(base.buildings.iter().find(|b| !b.trains.is_empty()).map(|b| (b, vec![0])));
    for r in Rarity::ALL {
        let at = &all.tier(r).trained_at;
        if let Some(b) = base.buildings.iter().find(|b| &b.id == at) {
            out.push((b, (0..DRAFT.len()).filter(|&k| DRAFT[k] == r).map(|k| k + 1).collect()));
        }
    }
    out
}

/// Where the deck's places are (the worker's first), and the buildings over them with the
/// places each trains.
struct Layout {
    buildings: Vec<(&'static Building, Rect, Vec<usize>)>,
    places: Vec<Rect>,
}

fn board_layout() -> Layout {
    let groups = groups();
    let span = |n: usize| n as i32 * MINI_W + (n as i32 - 1) * BOARD_GAP;
    let total = groups.iter().map(|(_, p)| span(p.len())).sum::<i32>() + (groups.len() as i32 - 1) * BOARD_SPLIT;
    let mut x = (W - total) / 2;
    let py = H - MINI_H - 10;
    let by = py - 14 - BUILDING_H;
    let mut places = vec![(0, 0, 0, 0); DRAFT.len() + 1];
    let mut buildings = Vec::new();
    for (b, ps) in groups {
        let w = span(ps.len());
        for (k, &p) in ps.iter().enumerate() {
            places[p] = (x + k as i32 * (MINI_W + BOARD_GAP), py, MINI_W, MINI_H);
        }
        buildings.push((b, (x, by, w, BUILDING_H), ps));
        x += w + BOARD_SPLIT;
    }
    Layout { buildings, places }
}

/// A building, as the army-building screen's are: its name, and its price at the right; edged
/// in white where the card being picked goes.
fn draw_building(fb: &mut Framebuffer, b: &Building, (x, y, w, h): Rect, lit: bool) {
    fb.fill_rect(x, y, w, h, palette::ED_BUILDING);
    if lit {
        fb.rect_outline(x - 1, y - 1, w + 2, h + 2, palette::WHITE);
    }
    let ty = y + (h - 7) / 2;
    text(fb, x + 4, ty, &b.name.to_uppercase(), palette::WHITE);
    let mut px = x + w - 4;
    for (n, art, cs) in [(b.cost.energy, card::BOLT, card::ENERGY_COLOURS), (b.cost.matter, card::CRYSTAL, card::MATTER_COLOURS)] {
        if n > 0 {
            let s = n.to_string();
            px -= text_width(&s);
            text(fb, px, ty, &s, palette::WHITE);
            px -= 11;
            card::symbol(fb, px, y + (h - 9) / 2, art, cs);
            px -= 4;
        }
    }
}

/// A wire from a building to one that needs it first, across between them.
fn requires_wire(fb: &mut Framebuffer, a: Rect, b: Rect) {
    let c = palette::TEXT_DIM;
    let (amid, bmid) = (a.1 + a.3 / 2, b.1 + b.3 / 2);
    fb.fill_rect(a.0 + a.2, amid, b.0 - a.0 - a.2, 1, c);
    arrow_right(fb, b.0, bmid, c);
}

/// Arrowheads, as the army-building screen's: the tip one short of (x, y).
fn arrow_right(fb: &mut Framebuffer, x: i32, y: i32, c: Index) {
    for i in 0..4 {
        fb.fill_rect(x - 4 + i, y - (3 - i), 1, 2 * (3 - i) + 1, c);
    }
}

fn arrow_down(fb: &mut Framebuffer, x: i32, y: i32, c: Index) {
    for i in 0..4 {
        fb.fill_rect(x - (3 - i), y - 4 + i, 2 * (3 - i) + 1, 1, c);
    }
}

const EXPLAIN: Rect = (W - 100, 10, 20, 18);
const MENU: Rect = (W - 72, 10, 58, 18);
/// The strip that says what a card does, under the cards to choose from or the deck.
const SAYS_Y: i32 = 342;
const BATTLE: Rect = (W / 2 - 90, 404, 180, 40);
const AGAIN: Rect = (W / 2 - 60, 452, 120, 22);
const OK: Rect = (W / 2 - 50, H - 46, 100, 26);

impl Draft {
    /// A draft from its start: the explaining screen if it hasn't been shown yet, then the
    /// worker.
    pub fn open(replays: &Path) -> Draft {
        let seen = cards_dir(replays).join("seen").exists();
        let mut d = Draft::fresh(replays, clock_seed(), false);
        if !seen {
            d.stage = Stage::Anatomy;
        }
        d
    }

    /// A draft nothing of which is saved, the same every time for a seed: for screenshots
    /// and tests. It starts at the worker.
    pub fn trial(replays: &Path, seed: u64) -> Draft {
        Draft::fresh(replays, seed, true)
    }

    fn fresh(replays: &Path, seed: u64, trial: bool) -> Draft {
        Draft {
            dir: replays.to_path_buf(),
            stage: Stage::Worker,
            after: Stage::Worker,
            rng: Rng::new(seed),
            workers: cards::workers().to_vec(),
            worker: None,
            picked: Vec::new(),
            offers: Vec::new(),
            team: 1,
            pointer: None,
            back: false,
            go: false,
            result: None,
            note: None,
            trial,
        }
    }

    /// The deck as it stands.
    pub fn deck(&self) -> Deck {
        Deck {
            worker: self.worker.map_or(String::new(), |i| self.workers[i].id.clone()),
            cards: self.picked.iter().map(|(c, _)| c.clone()).collect(),
            team_color: Some(colors::TEAM[self.team].0.to_string()),
        }
    }

    /// The next pick's cards.
    fn deal(&mut self) {
        let Some(&rarity) = DRAFT.get(self.picked.len()) else {
            self.offers.clear();
            return;
        };
        let taken: Vec<Card> = self.picked.iter().map(|(c, _)| c.clone()).collect();
        let all = cards::cards();
        self.offers = all.offer(&mut self.rng, rarity, OFFERED, &taken).into_iter().filter_map(|c| all.unit(&c).ok().map(|u| (c, u))).collect();
    }

    pub fn act(&mut self, a: DraftAction) {
        match (a, self.stage) {
            (DraftAction::Next, Stage::Anatomy) => {
                if !self.trial {
                    let dir = cards_dir(&self.dir);
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::fs::write(dir.join("seen"), "");
                }
                self.stage = self.after;
            }
            (DraftAction::Next, Stage::Ready) => self.go = true,
            (DraftAction::Worker(i), Stage::Worker) if i < self.workers.len() => {
                self.worker = Some(i);
                self.stage = Stage::Pick;
                self.deal();
            }
            (DraftAction::Pick(i), Stage::Pick) if i < self.offers.len() => {
                let pick = self.offers.swap_remove(i);
                self.picked.push(pick);
                self.deal();
                if self.picked.len() >= DRAFT.len() {
                    self.stage = Stage::Ready;
                }
            }
            (DraftAction::Team(i), s) if s != Stage::Anatomy && i < colors::TEAM.len() => self.team = i,
            (DraftAction::Explain, s) if s != Stage::Anatomy => {
                self.after = s;
                self.stage = Stage::Anatomy;
            }
            (DraftAction::Again, Stage::Ready) => {
                let (dir, team) = (self.dir.clone(), self.team);
                *self = Draft::fresh(&dir, if self.trial { self.rng.next_u64() } else { clock_seed() }, self.trial);
                self.team = team;
            }
            (DraftAction::Menu, _) => self.back = true,
            _ => {}
        }
    }

    /// What can be clicked, and where.
    pub fn targets(&self) -> Vec<(DraftAction, Rect)> {
        let mut out = Vec::new();
        if self.stage == Stage::Anatomy {
            out.push((DraftAction::Next, OK));
            return out;
        }
        out.push((DraftAction::Menu, MENU));
        out.push((DraftAction::Explain, EXPLAIN));
        for i in 0..colors::TEAM.len() {
            out.push((DraftAction::Team(i), swatch(i)));
        }
        match self.stage {
            Stage::Worker => out.extend((0..self.workers.len()).map(|i| (DraftAction::Worker(i), of_three(i)))),
            Stage::Pick => out.extend((0..self.offers.len()).map(|i| (DraftAction::Pick(i), of_three(i)))),
            Stage::Ready => {
                out.push((DraftAction::Next, BATTLE));
                out.push((DraftAction::Again, AGAIN));
            }
            Stage::Anatomy => {}
        }
        out
    }

    pub fn hover(&mut self, p: Option<(i32, i32)>) {
        self.pointer = p;
    }

    pub fn left_down(&mut self, p: (i32, i32)) {
        if let Some((a, _)) = self.targets().into_iter().find(|t| inside(t.1, p)) {
            self.act(a);
        }
    }

    /// A number key: the card in that place, from 1.
    pub fn number(&mut self, n: usize) {
        if n >= 1 {
            self.act(DraftAction::Worker(n - 1));
            self.act(DraftAction::Pick(n - 1));
        }
    }

    /// The battle: an ordinary match on a map left to chance, the deck against one drafted
    /// by chance and played by the newest bot.
    pub fn battle(&mut self) -> Result<Play, String> {
        self.go = false;
        let seed = if self.trial { self.rng.next_u64() } else { clock_seed() };
        let me = 1 + Rng::new(seed ^ 0x51DE).below(2) as u8;
        self.battle_as(seed, me)
    }

    /// The battle from a start (1 top left, 2 bottom right), the rest drawn from a seed.
    pub fn battle_as(&self, seed: u64, me: u8) -> Result<Play, String> {
        self.battle_against(seed, me, NEWEST_BOT)
    }

    /// The same, against a bot by name.
    pub fn battle_against(&self, seed: u64, me: u8, bot: &str) -> Result<Play, String> {
        let mut rng = Rng::new(seed);
        let mine = cards::faction(&self.deck())?;
        let mut other = Deck::drafted(rng.next_u64());
        // (In another colour than the player's.)
        let their_color = (self.team + 1 + rng.below(colors::TEAM.len() as u64 - 1) as usize) % colors::TEAM.len();
        other.team_color = Some(colors::TEAM[their_color].0.to_string());
        let theirs = cards::faction(&other)?;
        let map = MAPS[rng.below(MAPS.len() as u64) as usize].0;
        let mut setup: Setup = Play::on_map(Play::setup(0, me, 0, bot, seed), map);
        setup.custom[me as usize - 1] = Some(mine.to_toml());
        setup.custom[2 - me as usize] = Some(theirs.to_toml());
        let path = (!self.trial).then(|| self.dir.join(format!("{}.replay", autorts_bot::replay::next_name(&self.dir))));
        let mut play = Play::from_setup(setup, me, path.as_deref())?;
        play.cards = true;
        Ok(play)
    }

    /// The battle is over: the deck again, saying how it went.
    pub fn finished(&mut self, result: Option<Result_>) {
        self.result = result;
        self.stage = Stage::Ready;
    }

    pub fn palette(&self) -> Palette {
        card::palette(self.team)
    }

    // ---- Drawing ----

    pub fn draw(&self, fb: &mut Framebuffer) {
        fb.fill_rect(0, 0, W, H, palette::ED_CANVAS);
        if self.stage == Stage::Anatomy {
            self.draw_anatomy(fb);
            return;
        }
        self.draw_top(fb);
        match self.stage {
            Stage::Worker => {
                for (i, u) in self.workers.iter().enumerate() {
                    self.draw_choice(fb, i, &card::worker_face(u));
                }
                self.draw_places(fb);
            }
            Stage::Pick => {
                for (i, (c, u)) in self.offers.iter().enumerate() {
                    if let Some(f) = card::face(c, u) {
                        self.draw_choice(fb, i, &f);
                    }
                }
                self.draw_places(fb);
            }
            Stage::Ready => self.draw_deck(fb),
            Stage::Anatomy => {}
        }
    }

    /// Whether the pointer is in a rectangle.
    fn over(&self, r: Rect) -> bool {
        self.pointer.is_some_and(|p| inside(r, p))
    }

    /// The line along the top: what's being chosen, the team colours, `?` and MENU.
    fn draw_top(&self, fb: &mut Framebuffer) {
        match self.stage {
            Stage::Worker => {
                text_scaled(fb, 24, 12, "WORKER", palette::WHITE, 2);
            }
            Stage::Pick => {
                let rarity = DRAFT[self.picked.len().min(DRAFT.len() - 1)];
                let (metal, shade) = card::rarity_colours(rarity);
                let word = rarity.word().to_uppercase();
                let mut x = 24 + text_scaled(fb, 24, 12, &word, metal, 2) + 10;
                for _ in 0..card::gems(rarity) {
                    card::symbol(fb, x, 16, card::GEM, [metal, shade, palette::WHITE]);
                    x += 9;
                }
                text(fb, x + 12, 16, &format!("{} / {}", self.picked.len() + 1, DRAFT.len()), palette::TEXT_DIM);
            }
            Stage::Ready => {
                text_scaled(fb, 24, 12, "DECK", palette::WHITE, 2);
            }
            Stage::Anatomy => {}
        }
        for (i, _) in colors::TEAM.iter().enumerate() {
            let (x, y, w, h) = swatch(i);
            fb.fill_rect(x, y, w, h, colors::team_index(i));
            let chosen = i == self.team;
            fb.rect_outline(x, y, w, h, if chosen { palette::WHITE } else { palette::BLACK });
            if chosen {
                fb.rect_outline(x - 1, y - 1, w + 2, h + 2, palette::WHITE);
            }
        }
        button(fb, EXPLAIN, "?", false, self.over(EXPLAIN));
        button(fb, MENU, "MENU", false, self.over(MENU));
    }

    /// One of the three cards to choose from, lifted and edged in white under the pointer,
    /// with its number key under it.
    fn draw_choice(&self, fb: &mut Framebuffer, i: usize, f: &Face) {
        let (x, y, w, h) = of_three(i);
        let lit = self.over((x, y, w, h));
        let y = if lit { y - 6 } else { y };
        if lit {
            edge(fb, x, y);
        }
        card::draw_face(fb, x, y, f);
        let n = (i + 1).to_string();
        text(fb, x + (w - text_width(&n)) / 2, of_three(i).1 + h + 8, &n, if lit { palette::WHITE } else { palette::TEXT_DIM });
        if lit {
            describe::draw(fb, SAYS_Y, &f.says, describe::On::Parchment);
        }
    }

    /// The deck so far: the worker's place and the twelve cards', each filled or showing the
    /// rarity still to pick, the one being picked edged in white, with the card under the
    /// pointer among those offered shown in it. The places hang under the buildings that
    /// train them, wired as the army-building screen wires them: green, trains; grey, needed
    /// first. A filled place under the pointer shows its card whole, and over it what it does.
    fn draw_places(&self, fb: &mut Framebuffer) {
        let l = board_layout();
        let next = match self.stage {
            Stage::Worker => Some(0),
            Stage::Pick => Some(self.picked.len() + 1),
            _ => None,
        };
        let pointed = (0..OFFERED).find(|&i| self.over(of_three(i)));
        let ghost = match self.stage {
            Stage::Worker => pointed.and_then(|i| self.workers.get(i)).map(card::worker_face),
            Stage::Pick => pointed.and_then(|i| self.offers.get(i)).and_then(|(c, u)| card::face(c, u)),
            _ => None,
        };
        // The wires, under the buildings and places.
        for (b, r, ps) in &l.buildings {
            for &p in ps {
                let (sx, sy, sw, _) = l.places[p];
                let cx = sx + sw / 2;
                fb.fill_rect(cx, r.1 + r.3, 1, sy - r.1 - r.3, palette::BAR_WORK);
                arrow_down(fb, cx, sy, palette::BAR_WORK);
            }
            for need in &b.requires {
                if let Some((_, a, _)) = l.buildings.iter().find(|(o, _, _)| &o.id == need) {
                    requires_wire(fb, *a, *r);
                }
            }
        }
        for (b, r, ps) in &l.buildings {
            draw_building(fb, b, *r, next.is_some_and(|n| ps.contains(&n)));
        }
        let mut shown: Option<(Rect, Face)> = None;
        for (i, &(x, y, w, h)) in l.places.iter().enumerate() {
            let face = match i {
                0 => self.worker.map(|k| card::worker_face(&self.workers[k])),
                _ => self.picked.get(i - 1).and_then(|(c, u)| card::face(c, u)),
            };
            let is_next = next == Some(i);
            let rarity = (i > 0).then(|| DRAFT[i - 1]);
            let f = face.as_ref().or(if is_next { ghost.as_ref() } else { None });
            let edged = (is_next && f.is_some()) || (face.is_some() && self.over((x, y, w, h)));
            match f {
                Some(f) => card::draw_mini(fb, x, y, f),
                None => card::draw_slot(fb, x, y, rarity, is_next),
            }
            if edged {
                fb.rect_outline(x - 1, y - 1, w + 2, h + 2, palette::WHITE);
            }
            if let Some(f) = face.filter(|_| self.over((x, y, w, h))) {
                shown = Some(((x, y, w, h), f));
            }
        }
        if let Some(((x, _, w, _), f)) = shown {
            // (Over the places and their buildings.)
            let top = l.buildings.iter().map(|b| b.1.1).min().unwrap_or(H - MINI_H);
            let (x, y) = ((x + w / 2 - CARD_W / 2).clamp(4, W - CARD_W - 4), top - CARD_H - 8);
            edge(fb, x, y);
            card::draw_face(fb, x, y, &f);
            describe::draw(fb, y - 8 - describe::strip_height(f.says.len()), &f.says, describe::On::Parchment);
        }
    }

    /// The deck whole: its thirteen cards laid out, each over the one before, the one under
    /// the pointer lifted out on top and what it does said under them; BATTLE, and how the
    /// last battle went.
    fn draw_deck(&self, fb: &mut Framebuffer) {
        let mut faces: Vec<Face> = Vec::new();
        faces.extend(self.worker.map(|k| card::worker_face(&self.workers[k])));
        faces.extend(self.picked.iter().filter_map(|(c, u)| card::face(c, u)));
        let n = faces.len();
        // The one under the pointer: the last whose left edge is left of it.
        let lifted = self.pointer.filter(|p| p.1 >= SPREAD_Y && p.1 < SPREAD_Y + CARD_H).and_then(|p| (0..n).rev().find(|&i| p.0 >= spread_x(i) && p.0 < spread_x(i) + CARD_W));
        for (i, f) in faces.iter().enumerate() {
            if Some(i) != lifted {
                card::draw_face(fb, spread_x(i), SPREAD_Y, f);
            }
        }
        if let Some(i) = lifted {
            edge(fb, spread_x(i), SPREAD_Y - 10);
            card::draw_face(fb, spread_x(i), SPREAD_Y - 10, &faces[i]);
            describe::draw(fb, SAYS_Y, &faces[i].says, describe::On::Parchment);
        }
        // BATTLE, big.
        let (x, y, w, h) = BATTLE;
        let lit = self.over(BATTLE);
        fb.fill_rect(x, y, w, h, if lit { palette::BAR_WORK } else { palette::PANEL_LIGHT });
        fb.rect_outline(x, y, w, h, palette::WHITE);
        let label = "BATTLE";
        text_scaled(fb, x + (w - 3 * text_width(label)) / 2, y + (h - 21) / 2, label, if lit { palette::BLACK } else { palette::WHITE }, 3);
        button(fb, AGAIN, "NEW DRAFT", false, self.over(AGAIN));
        let said = match self.result {
            Some(Result_::Won) => Some(("WON", palette::HP_GOOD)),
            Some(Result_::Lost) => Some(("LOST", palette::HP_LOW)),
            _ => None,
        };
        if let Some((word, c)) = said {
            text_scaled(fb, (W - 4 * text_width(word)) / 2, 482, word, c, 4);
        }
        if let Some(note) = &self.note {
            text(fb, (W - text_width(note)) / 2, 520, note, palette::HP_LOW);
        }
    }

    /// The screen that explains a card: one card with its parts named, and what the numbers'
    /// symbols stand for.
    fn draw_anatomy(&self, fb: &mut Framebuffer) {
        let all = cards::cards();
        let card = Card::new("treefrog_air", "venomous", Rarity::Rare);
        let Ok(unit) = all.unit(&card) else { return };
        let (cx, cy) = ((W - CARD_W) / 2, 64);
        card::draw(fb, cx, cy, &card, &unit);
        let (white, dim) = (palette::WHITE, palette::TEXT_DIM);
        // Where the labels on the left end, and the ones on the right start.
        let (lx, rx) = (cx - 34, cx + CARD_W + 34);
        // A line from a label on the left to a point on the card, and one from the right.
        let from_left = |fb: &mut Framebuffer, y: i32, to: i32| {
            fb.fill_rect(lx + 5, y, to - lx - 5, 1, dim);
            fb.fill_rect(to - 1, y - 1, 3, 3, white);
        };
        let from_right = |fb: &mut Framebuffer, y: i32, to: i32| {
            fb.fill_rect(to, y, rx - 5 - to, 1, dim);
            fb.fill_rect(to - 1, y - 1, 3, 3, white);
        };
        let left_word = |fb: &mut Framebuffer, y: i32, s: &str| {
            text(fb, lx - text_width(s), y, s, white);
        };

        // Left: the palette, the creature, the line under the picture, the trait.
        left_word(fb, cy + 13, "PALETTE");
        from_left(fb, cy + 16, cx + 11);
        left_word(fb, cy + 26, "CREATURE");
        from_left(fb, cy + 30, cx + 11);
        {
            // KIND, a pip for each tile of SIZE, wings for FLIES or a ledge for CLIMBS: in the
            // line's own order.
            let y = cy + 152;
            let w = text_width("KIND") + 12 + 10 + 4 + text_width("SIZE") + 12 + 9 + 4 + text_width("FLIES") + 8 + 9 + 4 + text_width("CLIMBS");
            let mut x = lx - w;
            x += text(fb, x, y, "KIND", white) + 12;
            fb.fill_rect(x, y + 1, 4, 5, dim);
            fb.fill_rect(x + 6, y + 1, 4, 5, dim);
            x += 10 + 4;
            x += text(fb, x, y, "SIZE", white) + 12;
            card::symbol(fb, x, y - 1, card::WING, [white; 3]);
            x += 9 + 4;
            x += text(fb, x, y, "FLIES", white) + 8;
            card::symbol(fb, x, y - 1, card::CLIMB, [white; 3]);
            x += 9 + 4;
            text(fb, x, y, "CLIMBS", white);
            from_left(fb, cy + 155, cx + 11);
        }
        left_word(fb, cy + 172, "TRAIT");
        from_left(fb, cy + 175, cx + 13);

        // Right: the price, the rarity, the abilities.
        let pair = |fb: &mut Framebuffer, x: i32, y: i32, art: Art, cs: [Index; 3], s: &str| -> i32 {
            card::symbol(fb, x, y - 1, art, cs);
            let w = art[0].len() as i32 + 4;
            w + text(fb, x + w, y, s, white)
        };
        pair(fb, rx, cy + 14, card::CRYSTAL, card::MATTER_COLOURS, "MATTER");
        from_right(fb, cy + 17, cx + CARD_W - 11);
        pair(fb, rx, cy + 27, card::BOLT, card::ENERGY_COLOURS, "ENERGY");
        from_right(fb, cy + 30, cx + CARD_W - 11);
        {
            let mut x = rx;
            for r in Rarity::ALL {
                let (metal, shade) = card::rarity_colours(r);
                for _ in 0..card::gems(r) {
                    card::symbol(fb, x, cy + 153, card::GEM, [metal, shade, white]);
                    x += 8;
                }
                x += 3 + text(fb, x + 3, cy + 152, &r.word().to_uppercase(), white) + 12;
            }
            from_right(fb, cy + 155, cx + CARD_W - 11);
        }
        // (The card's second and third rows.)
        from_right(fb, cy + 189, cx + 100);
        from_right(fb, cy + 204, cx + 100);
        fb.fill_rect(rx - 5, cy + 189, 1, 16, dim);
        text(fb, rx, cy + 193, "ABILITIES", white);

        // Under the card: its numbers' symbols, laid out as the numbers are.
        fb.fill_rect(cx + CARD_W / 2, cy + CARD_H + 3, 1, 14, dim);
        let (y0, col) = (cy + CARD_H + 26, 150);
        let x0 = (W - 3 * col) / 2 + 14;
        let attack = [white, dim, white];
        // Damage a second, behind the kind of attack; whether it reaches fliers; health.
        let mut x = x0;
        for art in [card::SWORD, card::ARROW, card::STAR] {
            card::symbol(fb, x, y0 - 1, art, attack);
            x += 11;
        }
        text(fb, x + 2, y0, "DAMAGE / S", white);
        pair(fb, x0 + col, y0, card::WING, [dim; 3], "HITS FLIERS");
        pair(fb, x0 + 2 * col, y0, card::HEART, card::HEART_COLOURS, "HEALTH");
        pair(fb, x0, y0 + 16, card::TARGET, card::DIM, "RANGE");
        pair(fb, x0 + col, y0 + 16, card::BOOT, card::DIM, "SPEED");
        pair(fb, x0 + 2 * col, y0 + 16, card::HELM, card::DIM, "SUPPLY");
        // The three defenses, each marked with the kind of attack it's against.
        for (k, (inner, word)) in [(card::IN_SWORD, "VS MELEE"), (card::IN_ARROW, "VS RANGED"), (card::IN_STAR, "VS SPECIAL")].into_iter().enumerate() {
            let x = x0 + k as i32 * col;
            card::shield(fb, x, y0 + 31, inner, true);
            text(fb, x + 13, y0 + 32, word, white);
        }
        button(fb, OK, "OK", false, self.over(OK));
    }
}

/// A white edge around a card, for the one under the pointer.
fn edge(fb: &mut Framebuffer, x: i32, y: i32) {
    fb.fill_rect(x - 2, y + 2, CARD_W + 4, CARD_H - 4, palette::WHITE);
    fb.fill_rect(x + 2, y - 2, CARD_W - 4, CARD_H + 4, palette::WHITE);
    fb.fill_rect(x - 1, y - 1, CARD_W + 2, CARD_H + 2, palette::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> PathBuf {
        std::env::temp_dir().join("autorts-draft-test").join("replays")
    }

    #[test]
    fn a_draft_is_a_worker_then_twelve_cards_of_the_drafts_rarities_then_a_battle() {
        let mut d = Draft::trial(&dir(), 7);
        assert_eq!(d.stage, Stage::Worker);
        // Nothing but a worker can be chosen first.
        d.act(DraftAction::Pick(0));
        d.act(DraftAction::Next);
        assert_eq!(d.stage, Stage::Worker);
        assert!(!d.go);
        d.act(DraftAction::Worker(1));
        assert_eq!(d.stage, Stage::Pick);
        for (k, rarity) in DRAFT.into_iter().enumerate() {
            assert_eq!(d.stage, Stage::Pick, "pick {k}");
            assert_eq!(d.offers.len(), OFFERED);
            assert!(d.offers.iter().all(|(c, _)| c.rarity == rarity), "pick {k} is of one rarity");
            d.act(DraftAction::Pick(k % OFFERED));
        }
        assert_eq!(d.stage, Stage::Ready);
        let deck = d.deck();
        assert_eq!(deck.worker, cards::workers()[1].id);
        assert_eq!(deck.cards.len(), DRAFT.len());
        assert_eq!(deck.cards.iter().map(|c| c.rarity).collect::<Vec<_>>(), DRAFT);
        // The deck is a team, and the battle starts with it on the player's side.
        d.act(DraftAction::Team(4));
        d.act(DraftAction::Next);
        assert!(d.go);
        let play = d.battle().expect("the battle starts");
        assert!(!d.go);
        let mine = &play.game.factions[play.game.players[play.me as usize - 1].faction];
        assert_eq!(mine.faction.team_color.as_deref(), Some(colors::TEAM[4].0));
        assert_eq!(mine.units.len(), 1 + DRAFT.len());
        let theirs = &play.game.factions[play.game.players[2 - play.me as usize].faction];
        assert_eq!(theirs.units.len(), 1 + DRAFT.len());
        assert_ne!(theirs.faction.team_color, mine.faction.team_color);
        // Over, it's the deck again, saying how it went; a new draft starts from the worker.
        d.finished(Some(Result_::Won));
        assert_eq!((d.stage, d.result), (Stage::Ready, Some(Result_::Won)));
        d.act(DraftAction::Again);
        assert_eq!((d.stage, d.result, d.team), (Stage::Worker, None, 4));
        assert!(d.deck().cards.is_empty());
    }

    #[test]
    fn the_same_seed_deals_the_same_cards() {
        let run = |seed| {
            let mut d = Draft::trial(&dir(), seed);
            d.act(DraftAction::Worker(0));
            for _ in DRAFT {
                d.act(DraftAction::Pick(0));
            }
            d.deck()
        };
        assert_eq!(run(3), run(3));
        assert_ne!(run(3), run(4));
    }

    #[test]
    fn the_explaining_screen_goes_back_to_where_it_was_asked_for() {
        let mut d = Draft::trial(&dir(), 1);
        d.act(DraftAction::Worker(2));
        d.act(DraftAction::Pick(0));
        d.act(DraftAction::Explain);
        assert_eq!(d.stage, Stage::Anatomy);
        // (Nothing is picked from behind it.)
        d.act(DraftAction::Pick(0));
        assert_eq!(d.deck().cards.len(), 1);
        d.act(DraftAction::Next);
        assert_eq!(d.stage, Stage::Pick);
        assert_eq!(d.deck().cards.len(), 1);
    }

    #[test]
    fn everything_clickable_is_on_the_screen_and_nothing_overlaps() {
        let mut d = Draft::trial(&dir(), 5);
        let check = |d: &Draft| {
            let t = d.targets();
            for (a, (x, y, w, h)) in &t {
                assert!(*x >= 0 && *y >= 0 && x + w <= W && y + h <= H, "{a:?} is on the screen");
            }
            for (i, (a, r)) in t.iter().enumerate() {
                for (b, s) in &t[i + 1..] {
                    let apart = r.0 + r.2 <= s.0 || s.0 + s.2 <= r.0 || r.1 + r.3 <= s.1 || s.1 + s.3 <= r.1;
                    assert!(apart, "{a:?} and {b:?} overlap");
                }
            }
        };
        check(&d);
        d.act(DraftAction::Worker(0));
        check(&d);
        for _ in DRAFT {
            d.act(DraftAction::Pick(0));
        }
        check(&d);
        d.act(DraftAction::Explain);
        check(&d);
        assert!(spread_x(0) >= 0 && spread_x(DRAFT.len()) + CARD_W <= W);
    }

    /// The deck's places fit: every place and building on the screen, none over another or
    /// over the cards offered (lifted, with their numbers), and every place under a building.
    #[test]
    fn the_places_and_their_buildings_fit_on_the_screen() {
        let l = board_layout();
        assert_eq!(l.places.len(), DRAFT.len() + 1);
        let mut under: Vec<usize> = l.buildings.iter().flat_map(|b| b.2.clone()).collect();
        under.sort();
        assert_eq!(under, (0..=DRAFT.len()).collect::<Vec<_>>());
        let mut rects: Vec<Rect> = l.places.clone();
        rects.extend(l.buildings.iter().map(|b| b.1));
        rects.extend((0..OFFERED).map(|i| {
            let r = of_three(i);
            (r.0, r.1 - 6, r.2, r.3 + 6 + 15)
        }));
        for &(x, y, w, h) in &rects {
            assert!(x >= 0 && y >= 0 && x + w <= W && y + h <= H, "{:?} is on the screen", (x, y, w, h));
        }
        for (i, r) in rects.iter().enumerate() {
            for s in &rects[i + 1..] {
                let apart = r.0 + r.2 <= s.0 || s.0 + s.2 <= r.0 || r.1 + r.3 <= s.1 || s.1 + s.3 <= r.1;
                assert!(apart, "{r:?} and {s:?} overlap");
            }
        }
    }

    /// What a card does is said wherever the pointer is on one: under the cards offered and
    /// the deck, over a filled place's card, and in the battle over the panel; on the screen,
    /// with room for the most a card says, and over nothing it's there to be read with.
    #[test]
    fn what_a_card_does_is_said_by_it() {
        let most = describe::strip_height(1 + cards::cards().tier(Rarity::Rare).abilities);
        let cards_end = of_three(0).1 + CARD_H + 15;
        assert!(cards_end.max(SPREAD_Y + CARD_H) <= SAYS_Y);
        let board = board_layout().buildings.iter().map(|b| b.1.1).min().unwrap();
        assert!(SAYS_Y + most < board.min(BATTLE.1));
        assert!(board - CARD_H - 8 - 8 - most > 0);

        // The parchment a strip is on, down a column of the screen left of every card there.
        let strip = |d: &Draft, x: i32, (from, to): (i32, i32)| {
            let mut fb = Framebuffer::new();
            d.draw(&mut fb);
            (from..to).filter(|y| fb.px[*y as usize * FB_W + x as usize] == card::PARCHMENT).count() as i32
        };
        let x = (W - describe::STRIP_W) / 2 + 3;
        let mut d = Draft::trial(&dir(), 3);
        let under = (SAYS_Y, SAYS_Y + most);
        assert_eq!(strip(&d, x, under), 0);
        d.hover(Some((of_three(1).0 + 20, 100)));
        assert_eq!(strip(&d, x, under), describe::strip_height(1) - 2, "a worker's");
        d.act(DraftAction::Worker(0));
        for i in 0..OFFERED {
            d.hover(Some((of_three(i).0 + 20, 100)));
            assert_eq!(strip(&d, x, under), most - 2, "a rare's, {i}");
        }
        d.act(DraftAction::Pick(0));
        // Its place, at the far right: the card over it, and the strip over that.
        let place = board_layout().places[1 + (0..DRAFT.len()).find(|&k| DRAFT[k] == Rarity::Rare).unwrap()];
        d.hover(Some((place.0 + 5, place.1 + 5)));
        assert_eq!(strip(&d, x, (0, board - CARD_H - 8)), most - 2);
        while d.stage == Stage::Pick {
            d.act(DraftAction::Pick(0));
        }
        d.hover(None);
        assert_eq!(strip(&d, x, under), 0);
        for i in 0..=DRAFT.len() {
            d.hover(Some((spread_x(i) + 5, SPREAD_Y + 40)));
            assert!(strip(&d, x, under) > 0, "card {i} of the deck");
        }

        // In the battle, on the button that trains it.
        use crate::play::{BAR_H, Selection, button_rect};
        use crate::view::VIEW_H;
        d.act(DraftAction::Next);
        let mut play = d.battle().unwrap();
        let me = play.me;
        let kind = play.game.building_kinds.iter().position(|b| b.id == cards::cards().tier(Rarity::Rare).trained_at).unwrap();
        let hall = play.game.buildings.iter().find(|b| b.owner == me).map(|b| (b.x, b.y)).unwrap();
        let away = if hall.0 > play.game.world.map.width() as i32 / 2 { -8 } else { 8 };
        let id = play.game.add_building(kind, me, hall.0 + away, hall.1, true);
        play.selection = Selection::Buildings(vec![id]);
        let dark = |play: &Play| {
            let mut fb = Framebuffer::new();
            play.draw(&mut fb, play.start_camera());
            (BAR_H..VIEW_H).filter(|y| fb.px[*y as usize * FB_W + x as usize] == palette::PANEL_DARK).count() as i32
        };
        assert_eq!(dark(&play), 0);
        for i in 0..2 {
            let (bx, by, _, _) = button_rect(i);
            play.hover(Some((bx + 5, by + 5)));
            assert_eq!(dark(&play), most - 2, "button {i}");
        }
    }
}
