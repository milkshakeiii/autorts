//! What the window runs and shows: the start screen, one of the modes, a replay, or one of the
//! demos.
//!
//! Each mode (`mode::Mode`) goes round by itself and comes back to the start screen:
//!
//! - **Campaign**: `Campaign` → (`Editor`, to design in) → `Level` → `Campaign`.
//! - **Card draft**: `Draft` → `Battle` → `Draft`.
//! - **Sockets** and **Free design**: `Editor` → `Try` → `Editor`.
//! - **Test match**, for testing only: `TestSetup` → `TestMatch` → `Notes` → `TestSetup`.
//!
//! A match's replay is saved as it goes, in every mode but the campaign.

use std::path::PathBuf;

use autorts_bot::replay::{Replay, Runner};
use autorts_sim::game::Game;
use autorts_sim::opening::{Opening, demo_openings};
use autorts_sim::rng::Rng;
use autorts_sim::scenario::{DemoGroup, demo_wander, movement_demo};
use autorts_sim::test_factions::TestFaction;
use autorts_sim::world::World;

use crate::blueprint::Editor;
use crate::campaign_screen::{Campaign, Stage};
use crate::draft::{Draft, DraftAction};
use crate::font::{text, text_width};
use crate::map_art::{self, MapArt};
use crate::mode::Mode;
use crate::palette::{self, Palette};
use crate::play::{Key, Play, SPEEDS};
use crate::present::Framebuffer;
use crate::screens::{Menu, Next, Notes, TestAction, TestChoices, TestSetup};
use crate::shadows::Shadows;
use crate::sprite_demo::SpriteDemo;
use crate::unit_art::MatchArt;
use crate::view::{Camera, draw_frame, draw_frame_on, draw_match};

thread_local! {
    static FOG: std::cell::RefCell<Option<u8>> = const { std::cell::RefCell::new(None) };
}

/// Shows games as one player sees them, under fog of war, or (with `None`, the
/// default) everything, so demos show both sides.
pub fn set_fog(player: Option<u8>) {
    FOG.with(|f| *f.borrow_mut() = player);
}

/// A map's art, and the shadows cast on it.
pub struct Painted {
    art: std::sync::Arc<MapArt>,
    shadows: Shadows,
}

pub enum Scene {
    /// Stage 2's demo: groups of both test factions wandering the map. With no groups,
    /// just a map, drawn as its art if it has any.
    Movement { world: Box<World>, groups: Vec<DemoGroup>, rng: Rng, art: Option<Painted> },
    /// Stage 3's demo: the two scripted openings building their economies.
    Economy { game: Box<Game>, openings: Vec<Opening>, art: Box<MatchArt> },
    /// Stage 4's fights, one at a time (see `autorts_sim::fights`).
    Fight { game: Box<Game>, number: usize, art: Box<MatchArt> },
    /// The sprite test's units on a small map, to see their animations in play.
    Sprites(Box<SpriteDemo>),
    /// A replay, to watch: of a match the player played, or one between bots.
    Watch(Box<Watch>),
    /// The card table: cards to look at.
    Cards(Box<crate::cards_screen::CardTable>),
    /// The start screen, which goes on to one of the modes.
    Menu(Box<Menu>),

    /// **Campaign**: its screen, level by level.
    Campaign(Box<Campaign>),
    /// **Campaign**: a level, which comes back when it's over.
    Level(Box<Play>, Box<Campaign>),

    /// **Card draft**: a deck picked card by card.
    Draft(Box<Draft>),
    /// **Card draft**: the battle it ends in, which comes back when it's over.
    Battle(Box<Play>, Box<Draft>),

    /// **Sockets**, **Free design**, and the **Campaign**'s place to design before a level: the
    /// army-building screen. Which of them it is, it says (`Editor::mode`).
    Editor(Box<Editor>),
    /// **Sockets** and **Free design**: a match with the team designed, which comes back when
    /// it's over.
    Try(Box<Play>, Box<Editor>),

    /// **Test match**, for testing only: what to play as, against what, and where.
    TestSetup(Box<TestSetup>),
    /// **Test match**: the match (see `play`).
    TestMatch(Box<Play>, Flow),
    /// **Test match**: the notes after it.
    Notes(Box<Notes>, Flow),

    /// The player has asked to quit.
    Quit,
}

/// What carries from one screen of the test match to the next.
#[derive(Clone, Debug)]
pub struct Flow {
    /// Where replays and notes go.
    pub dir: PathBuf,
    /// The choices made, kept for the next match.
    pub choices: TestChoices,
}

/// A replay being watched, with both sides in view unless fog is on.
pub struct Watch {
    pub run: Runner,
    /// Its units as drawn.
    pub art: MatchArt,
    pub paused: bool,
    pub speed: usize,
    acc: u32,
    /// What it is, for the line along the top.
    title: String,
}

impl Watch {
    pub fn new(replay: Replay, title: &str) -> Result<Watch, String> {
        let run = Runner::new(replay)?;
        let art = MatchArt::new(&run.game);
        Ok(Watch { run, art, paused: false, speed: 1, acc: 0, title: title.to_uppercase() })
    }

    fn step(&mut self) {
        if self.paused {
            return;
        }
        self.acc += SPEEDS[self.speed];
        while self.acc >= 100 {
            self.acc -= 100;
            if self.run.over() {
                // Orders given at the very end.
                self.run.apply_due();
                break;
            }
            self.run.step();
        }
        self.art.update(&self.run.game);
    }

    fn key(&mut self, k: Key) -> bool {
        match k {
            Key::Pause => self.paused = !self.paused,
            Key::Slower => self.speed = self.speed.saturating_sub(1),
            Key::Faster => self.speed = (self.speed + 1).min(SPEEDS.len() - 1),
            _ => return false,
        }
        true
    }

    fn draw_bar(&self, fb: &mut Framebuffer) {
        let g = &self.run.game;
        let secs = g.world.tick / 24;
        let state = if self.run.over() {
            match g.winner() {
                Some(w) => format!("OVER, PLAYER {w} WON"),
                None => "OVER".into(),
            }
        } else if self.paused {
            "PAUSED".into()
        } else {
            format!("SPEED {}%", SPEEDS[self.speed])
        };
        let humans: Vec<String> = self.run.replay.humans.iter().map(|h| format!("PLAYER {h} WAS A PERSON")).collect();
        let line = format!(
            "REPLAY {}{}   {}:{:02}   {}   SPACE PAUSES, - AND + CHANGE SPEED",
            self.title,
            if humans.is_empty() { String::new() } else { format!(" ({})", humans.join(", ")) },
            secs / 60,
            secs % 60,
            state
        );
        fb.fill_rect(0, 0, crate::view::VIEW_W, 12, palette::PANEL_DARK);
        text(fb, 6, 3, &line, palette::WHITE);
        let _ = text_width;
    }
}

impl Scene {
    pub fn movement() -> Scene {
        let (world, groups) = movement_demo();
        Scene::Movement { world: Box::new(world), groups, rng: Rng::new(7), art: None }
    }

    /// A map with nothing on it.
    pub fn map_only(world: World) -> Scene {
        let art = MapArt::of(&world.map).map(|art| Painted { art, shadows: Shadows::on(true) });
        Scene::Movement { world: Box::new(world), groups: Vec::new(), rng: Rng::new(7), art }
    }

    /// The start screen, saving matches in `dir`.
    pub fn menu(dir: PathBuf) -> Scene {
        Scene::Menu(Box::new(Menu::new(&dir)))
    }

    /// The first screen of a mode, saving in `dir` and beside it.
    pub fn enter(mode: Mode, dir: &std::path::Path) -> Scene {
        match mode {
            Mode::Campaign => Scene::Campaign(Box::new(Campaign::open(dir))),
            Mode::Draft => Scene::Draft(Box::new(Draft::open(dir))),
            // On the team last saved in that mode.
            Mode::Sockets | Mode::FreeDesign => Scene::Editor(Box::new(Editor::open_last(dir, mode))),
            Mode::TestMatch => Scene::TestSetup(Box::new(TestSetup::new(dir, TestChoices::default()))),
        }
    }

    /// The mode it's part of. (The start screen, a replay being watched and the demos are part
    /// of none.)
    pub fn mode(&self) -> Option<Mode> {
        match self {
            Scene::Campaign(_) | Scene::Level(..) => Some(Mode::Campaign),
            Scene::Draft(_) | Scene::Battle(..) => Some(Mode::Draft),
            Scene::Editor(e) | Scene::Try(_, e) => Some(e.mode()),
            Scene::TestSetup(_) | Scene::TestMatch(..) | Scene::Notes(..) => Some(Mode::TestMatch),
            Scene::Movement { .. } | Scene::Economy { .. } | Scene::Fight { .. } | Scene::Sprites(_) | Scene::Watch(_) | Scene::Cards(_) | Scene::Menu(_) | Scene::Quit => None,
        }
    }

    /// Straight into a test match as one of the test factions, against the bot with the other,
    /// from a start left to chance.
    pub fn test_match(faction: TestFaction, dir: PathBuf) -> Scene {
        let choices = TestChoices { faction: Some(faction), enemy_faction: Some(faction.other()), map: Some(autorts_sim::game::MAPS[0].0), ..TestChoices::default() };
        let (setup, me) = choices.setup(crate::screens::clock_seed());
        Scene::start_test_match(setup, me, Flow { dir, choices })
    }

    /// A test match, with its replay saved in the flow's folder as it goes.
    fn start_test_match(setup: autorts_bot::matches::Setup, me: u8, flow: Flow) -> Scene {
        let path = flow.dir.join(format!("{}.replay", autorts_bot::replay::next_name(&flow.dir)));
        // (A match takes its map's art as it's made. The look chosen is this match's alone.)
        let look = map_art::look();
        map_art::set_look(flow.choices.look);
        let play = Play::from_setup(Mode::TestMatch, setup, me, Some(&path));
        map_art::set_look(look);
        match play {
            Ok(p) => Scene::TestMatch(Box::new(p), flow),
            Err(_) => Scene::TestSetup(Box::new(TestSetup::new(&flow.dir, flow.choices))),
        }
    }

    /// The match being played, if this is one.
    pub fn play_mut(&mut self) -> Option<&mut Play> {
        match self {
            Scene::TestMatch(p, _) | Scene::Try(p, _) | Scene::Level(p, _) | Scene::Battle(p, _) => Some(p),
            _ => None,
        }
    }

    /// The army-building screen, if it's showing.
    pub fn editor_mut(&mut self) -> Option<&mut Editor> {
        match self {
            Scene::Editor(e) => Some(e),
            _ => None,
        }
    }

    /// A replay to watch.
    pub fn watch(replay: Replay, title: &str) -> Result<Scene, String> {
        Ok(Scene::Watch(Box::new(Watch::new(replay, title)?)))
    }

    /// Whether the player has asked to quit.
    pub fn wants_quit(&self) -> bool {
        matches!(self, Scene::Quit)
    }

    /// The pointer moved, in logical pixels.
    pub fn hover(&mut self, p: Option<(i32, i32)>) {
        match self {
            Scene::TestMatch(play, _) | Scene::Try(play, _) | Scene::Level(play, _) | Scene::Battle(play, _) => play.hover(p),
            Scene::Editor(e) => e.hover(p),
            Scene::Menu(m) => m.hover(p),
            Scene::TestSetup(t) => t.hover(p),
            Scene::Campaign(c) => c.hover(p),
            Scene::Draft(d) => d.hover(p),
            Scene::Notes(n, _) => n.hover(p),
            _ => {}
        }
    }

    /// A left click on one of the screens around a match (not the match itself,
    /// which takes its clicks through `play_mut`). Returns whether it was used.
    pub fn screen_click(&mut self, p: (i32, i32)) -> bool {
        match self {
            Scene::Menu(m) => m.left_down(p),
            Scene::TestSetup(t) => t.left_down(p),
            Scene::Campaign(c) => c.left_down(p),
            Scene::Draft(d) => d.left_down(p),
            Scene::Notes(n, _) => n.left_down(p),
            _ => return false,
        }
        true
    }

    /// Whether this is a screen around a match, with no map.
    pub fn is_screen(&self) -> bool {
        matches!(self, Scene::Menu(_) | Scene::TestSetup(_) | Scene::Campaign(_) | Scene::Cards(_) | Scene::Draft(_) | Scene::Notes(..) | Scene::Quit)
    }

    /// A key, for the scenes that take keys. Returns whether it was used.
    pub fn key(&mut self, k: Key) -> bool {
        match self {
            Scene::TestMatch(p, _) | Scene::Try(p, _) | Scene::Level(p, _) | Scene::Battle(p, _) => p.key(k),
            Scene::Editor(e) => e.key(k),
            Scene::Watch(w) => w.key(k),
            Scene::TestSetup(t) => match k {
                Key::Enter => {
                    t.act(&TestAction::Start);
                    true
                }
                Key::Cancel => {
                    t.act(&TestAction::Back);
                    true
                }
                _ => false,
            },
            Scene::Campaign(c) => match k {
                Key::Enter => {
                    c.act(&crate::campaign_screen::CampaignAction::Next);
                    true
                }
                Key::Cancel => {
                    c.act(&crate::campaign_screen::CampaignAction::Menu);
                    true
                }
                _ => false,
            },
            // Enter goes on, a number picks the card in that place, Esc is MENU.
            Scene::Draft(d) => match k {
                Key::Enter => {
                    d.act(DraftAction::Next);
                    true
                }
                Key::Group(n) => {
                    d.number(n as usize);
                    true
                }
                Key::Cancel => {
                    d.act(DraftAction::Menu);
                    true
                }
                _ => false,
            },
            Scene::Notes(n, _) => match k {
                Key::Backspace => {
                    n.backspace();
                    true
                }
                Key::Enter => {
                    n.type_text("\n");
                    true
                }
                // Esc doesn't quit from here: the notes would be lost.
                Key::Cancel => true,
                _ => false,
            },
            Scene::Sprites(d) => match k {
                Key::Letter('F') => {
                    d.fire_selected();
                    true
                }
                Key::Letter('D') => {
                    d.gore_selected();
                    true
                }
                Key::Letter('S') => {
                    d.special_selected();
                    true
                }
                Key::Letter('G') => {
                    d.work_selected();
                    true
                }
                Key::Letter('T') => {
                    d.fly_selected();
                    true
                }
                // The blue side's colors: main color 1, then 2.
                Key::Letter('C') => {
                    d.cycle_skin(0);
                    true
                }
                Key::Letter('X') => {
                    d.cycle_skin(1);
                    true
                }
                // In the battle, the Megabeast for the 2x2 beetle, then the 1x1, then the pair, and back.
                Key::EnemyUnits => {
                    d.switch_hero();
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// Shift and Ctrl, as they are now.
    pub fn set_modifiers(&mut self, shift: bool, ctrl: bool) {
        match self {
            Scene::TestMatch(p, _) | Scene::Try(p, _) | Scene::Level(p, _) | Scene::Battle(p, _) => p.set_modifiers(shift, ctrl),
            Scene::Editor(e) => e.set_modifiers(shift, ctrl),
            _ => {}
        }
    }

    /// Typed text, for the scenes that take it. Returns whether it was used.
    pub fn type_text(&mut self, s: &str) -> bool {
        match self {
            Scene::Notes(n, _) => {
                n.type_text(s);
                true
            }
            Scene::Editor(e) if e.typing() => {
                e.type_text(s);
                true
            }
            _ => false,
        }
    }

    /// Whether typed letters go to text rather than to buttons.
    pub fn takes_text(&self) -> bool {
        match self {
            Scene::Notes(..) => true,
            Scene::Editor(e) => e.typing(),
            _ => false,
        }
    }

    /// The window is closing: the match, if one is going, is recorded as left, and
    /// notes being written are saved.
    pub fn close(&mut self) {
        match self {
            Scene::TestMatch(p, _) | Scene::Level(p, _) | Scene::Battle(p, _) => p.close(),
            Scene::Try(p, e) => {
                p.close();
                e.save();
            }
            Scene::Editor(e) => {
                e.save();
            }
            Scene::Notes(n, _) => {
                let _ = n.save();
            }
            _ => {}
        }
    }

    pub fn economy() -> Scene {
        let game = Game::demo();
        let art = Box::new(MatchArt::new(&game));
        Scene::Economy { game: Box::new(game), openings: demo_openings(), art }
    }

    /// One of the stage 4 fights, numbered from 1.
    pub fn fight(number: usize) -> Option<Scene> {
        let game = autorts_sim::fights::fight_game(number.checked_sub(1)?)?;
        let art = Box::new(MatchArt::new(&game));
        Some(Scene::Fight { game: Box::new(game), number, art })
    }

    /// Stage 4's first fight drawn as the dinosaurs: ostriches against raptors and pterosaurs
    /// (`fights::dinosaur_game`), to watch their bursts, beams and bolt pairs.
    pub fn dinosaurs() -> Scene {
        let game = autorts_sim::fights::dinosaur_game();
        let art = Box::new(MatchArt::new(&game));
        Scene::Fight { game: Box::new(game), number: 0, art }
    }

    /// The sprite demo's sandbox: the units on one side, to move, jump and act. With
    /// `scripted`, they follow a script, for runs without a window.
    pub fn sprites(scripted: bool) -> Scene {
        Scene::Sprites(Box::new(if scripted { SpriteDemo::new(true) } else { SpriteDemo::sandbox() }))
    }

    /// The sprite demo's battle: the units on two sides, mining and fighting, with the
    /// Megabeast for the blue side's hero ("megabeast"), the 2x2 beetle ("beetle2") or the 1x1
    /// ("beetle1"); or the Megabeast and the 2x2 side by side against frogs ("pair").
    pub fn battle(hero: &str) -> Scene {
        Scene::Sprites(Box::new(SpriteDemo::battle_of(hero, 0)))
    }

    /// The sprite demo's showcase: the Megabeast walking, firing and working, for a GIF; or
    /// the 2x2 beetle (`beetle`), jumping cliffs by flying, raking and firing.
    pub fn showcase(beetle: bool) -> Scene {
        Scene::Sprites(Box::new(SpriteDemo::showcase(beetle)))
    }

    /// The sprite demo's walks scene: every unit walking each facing, at each pace.
    pub fn walks() -> Scene {
        Scene::Sprites(Box::new(SpriteDemo::walks()))
    }

    /// The world on show, if there's a map.
    pub fn world(&self) -> Option<&World> {
        match self {
            Scene::Movement { world, .. } => Some(world),
            Scene::Economy { game, .. } | Scene::Fight { game, .. } => Some(&game.world),
            Scene::Watch(w) => Some(&w.run.game.world),
            Scene::TestMatch(p, _) | Scene::Try(p, _) | Scene::Level(p, _) | Scene::Battle(p, _) => Some(&p.game.world),
            Scene::Sprites(d) => Some(&d.world),
            Scene::Menu(_) | Scene::TestSetup(_) | Scene::Campaign(_) | Scene::Cards(_) | Scene::Draft(_) | Scene::Notes(..) | Scene::Editor(_) | Scene::Quit => None,
        }
    }

    pub fn game(&self) -> Option<&Game> {
        match self {
            Scene::Movement { .. } | Scene::Sprites(_) | Scene::Menu(_) | Scene::TestSetup(_) | Scene::Campaign(_) | Scene::Cards(_) | Scene::Draft(_) | Scene::Notes(..) | Scene::Editor(_) | Scene::Quit => None,
            Scene::Economy { game, .. } | Scene::Fight { game, .. } => Some(game),
            Scene::Watch(w) => Some(&w.run.game),
            Scene::TestMatch(p, _) | Scene::Try(p, _) | Scene::Level(p, _) | Scene::Battle(p, _) => Some(&p.game),
        }
    }

    /// The palette, as it is now: the screens that show sprites color them as chosen.
    pub fn palette(&self) -> Palette {
        match self {
            Scene::Sprites(d) => d.palette(),
            Scene::Editor(e) => e.palette(),
            Scene::TestMatch(p, _) | Scene::Try(p, _) | Scene::Level(p, _) | Scene::Battle(p, _) => p.art.palette(),
            Scene::Watch(w) => w.art.palette(),
            Scene::Economy { art, .. } | Scene::Fight { art, .. } => art.palette(),
            // A map by itself, on its art: the art's colours, and its patches'.
            Scene::Movement { art: Some(Painted { art: a, .. }), .. } => {
                let mut pal = crate::view::patch_colours().screen(1);
                a.set_palette(&mut pal);
                pal
            }
            Scene::Campaign(c) => c.palette(),
            Scene::Cards(t) => t.palette(),
            Scene::Draft(d) => d.palette(),
            _ => Palette::debug(),
        }
    }

    /// Where the camera starts.
    pub fn start_camera(&self) -> Camera {
        match self {
            Scene::Sprites(d) => d.start_camera(),
            Scene::TestMatch(p, _) | Scene::Try(p, _) | Scene::Level(p, _) | Scene::Battle(p, _) => p.start_camera(),
            Scene::Fight { game, .. } => {
                let mut c = Camera { x: 0, y: 0 };
                let (x, y) = autorts_sim::fights::fight_center();
                c.center_on(x, y, &game.world.map);
                c
            }
            _ => match self.world() {
                Some(w) => Camera::at_start(&w.map, 1),
                None => Camera { x: 0, y: 0 },
            },
        }
    }

    /// Draws the whole frame: as player 1 sees it if fog is on (see `set_fog`).
    pub fn draw(&self, fb: &mut Framebuffer, cam: Camera) {
        match self {
            Scene::Sprites(d) => d.draw(fb, cam),
            Scene::TestMatch(p, _) | Scene::Try(p, _) | Scene::Level(p, _) | Scene::Battle(p, _) => p.draw(fb, cam),
            Scene::Editor(e) => e.draw(fb),
            Scene::Menu(m) => m.draw(fb),
            Scene::TestSetup(t) => t.draw(fb),
            Scene::Campaign(c) => c.draw(fb),
            Scene::Cards(t) => t.draw(fb),
            Scene::Draft(d) => d.draw(fb),
            Scene::Notes(n, _) => n.draw(fb),
            Scene::Quit => fb.fill_rect(0, 0, crate::present::FB_W as i32, crate::present::FB_H as i32, palette::BLACK),
            Scene::Economy { game, art, .. } | Scene::Fight { game, art, .. } => draw_match(fb, game, cam, FOG.with(|f| *f.borrow()), art, &[]),
            Scene::Watch(w) => {
                draw_match(fb, &w.run.game, cam, FOG.with(|f| *f.borrow()), &w.art, &[]);
                w.draw_bar(fb);
            }
            Scene::Movement { world, art: Some(p), .. } => draw_frame_on(fb, world, None, cam, &p.art, &p.shadows),
            Scene::Movement { world, art: None, .. } => draw_frame(fb, world, None, cam),
        }
    }

    /// A left-click on the map at a world pixel. Only the sprite demo takes orders.
    pub fn click(&mut self, wx: i32, wy: i32) {
        if let Scene::Sprites(d) = self {
            d.click(wx, wy);
        }
    }

    /// A box dragged on the map, in world pixels.
    pub fn select_box(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        if let Scene::Sprites(d) = self {
            d.select_box(x0, y0, x1, y1);
        }
    }

    /// A right-click on the map at a world pixel.
    pub fn command(&mut self, wx: i32, wy: i32) {
        if let Scene::Sprites(d) = self {
            d.command(wx, wy);
        }
    }

    /// Whether the scene takes the player's clicks on the map.
    pub fn takes_orders(&self) -> bool {
        matches!(self, Scene::Sprites(_))
    }

    /// One tick. Returns whether the scene changed to another (start screen to
    /// match, match to notes, and so on), so the window can move its camera.
    pub fn step(&mut self) -> bool {
        match self {
            Scene::Movement { world, groups, rng, .. } => {
                demo_wander(world, groups, rng);
                world.step();
            }
            Scene::Economy { game, openings, art } => {
                autorts_sim::opening::step(game, openings);
                art.update(game);
            }
            Scene::Watch(w) => w.step(),
            Scene::Fight { game, art, .. } => {
                game.step();
                art.update(game);
            }
            Scene::Sprites(d) => d.step(),
            Scene::TestMatch(p, _) | Scene::Try(p, _) | Scene::Level(p, _) | Scene::Battle(p, _) => p.step(),
            Scene::Notes(n, _) => n.step(),
            // (Its unit screen's yard, if that's open.)
            Scene::Editor(e) => e.step(),
            // (The marker on its map.)
            Scene::Campaign(c) => c.step(),
            Scene::Menu(_) | Scene::TestSetup(_) | Scene::Cards(_) | Scene::Draft(_) | Scene::Quit => {}
        }
        // Moving on.
        let next = match self {
            Scene::Menu(m) if m.quit => Some(Scene::Quit),
            Scene::Menu(m) => m.go.map(|mode| Scene::enter(mode, &m.dir)),
            // Each mode's way back.
            Scene::Campaign(c) if c.back => Some(Scene::menu(c.dir.clone())),
            Scene::Draft(d) if d.back => Some(Scene::menu(d.dir.clone())),
            Scene::TestSetup(t) if t.back => Some(Scene::menu(t.dir.clone())),
            // BATTLE under a drafted deck: a match with it, which comes back to the deck.
            Scene::Draft(d) if d.go => match d.battle() {
                Ok(p) => {
                    let Scene::Draft(d) = std::mem::replace(self, Scene::Quit) else { unreachable!() };
                    Some(Scene::Battle(Box::new(p), d))
                }
                Err(e) => {
                    d.note = Some(e.to_uppercase());
                    None
                }
            },
            Scene::Battle(p, _) if p.done => {
                let result = p.result;
                let Scene::Battle(_, mut d) = std::mem::replace(self, Scene::Quit) else { unreachable!() };
                d.finished(result);
                Some(Scene::Draft(d))
            }
            // The campaign goes from one screen to the next by itself. The place to
            // design before the level: a unit's own screen, or the team's.
            Scene::Campaign(c) if c.stage == Stage::Design => {
                let Scene::Campaign(c) = std::mem::replace(self, Scene::Quit) else { unreachable!() };
                Some(Scene::Editor(Box::new(Editor::campaign(c))))
            }
            // The level, where there's nothing to design first.
            Scene::Campaign(c) if c.stage == Stage::Play => match c.start() {
                Ok(p) => {
                    let Scene::Campaign(c) = std::mem::replace(self, Scene::Quit) else { unreachable!() };
                    Some(Scene::Level(Box::new(p), c))
                }
                Err(e) => {
                    // (Its card again, saying why.)
                    c.stage = Stage::Story;
                    c.note = Some(e.to_uppercase());
                    None
                }
            },
            Scene::Level(p, _) if p.done => {
                let result = p.result;
                let Scene::Level(_, mut c) = std::mem::replace(self, Scene::Quit) else { unreachable!() };
                c.finished(result);
                Some(Scene::Campaign(c))
            }
            // PLAY on the place to design: the level, with the team as it is now.
            Scene::Editor(e) if e.go && e.campaign.is_some() => {
                e.go = false;
                let mut c = e.campaign.take().unwrap();
                c.team = e.faction.clone();
                c.save();
                match c.start() {
                    Ok(p) => Some(Scene::Level(Box::new(p), c)),
                    Err(err) => {
                        e.say(err.to_uppercase());
                        e.campaign = Some(c);
                        None
                    }
                }
            }
            // MENU there: the team is kept, and the campaign opens again where it was.
            Scene::Editor(e) if e.back && e.campaign.is_some() => {
                let mut c = e.campaign.take().unwrap();
                c.team = e.faction.clone();
                c.save();
                Some(Scene::menu(c.dir.clone()))
            }
            Scene::Editor(e) if e.back => Some(Scene::menu(e.replays.clone())),
            Scene::Editor(e) if e.start.is_some() => {
                let (setup, me) = e.start.take().unwrap();
                let path = e.replays.join(format!("{}.replay", autorts_bot::replay::next_name(&e.replays)));
                match Play::from_setup(e.mode(), setup, me, Some(&path)) {
                    Ok(p) => {
                        let Scene::Editor(e) = std::mem::replace(self, Scene::Quit) else { unreachable!() };
                        Some(Scene::Try(Box::new(p), e))
                    }
                    Err(err) => {
                        e.say(format!("THE MATCH WOULDN'T START: {err}"));
                        None
                    }
                }
            }
            Scene::Try(p, _) if p.done => {
                let result = p.result;
                let Scene::Try(_, mut e) = std::mem::replace(self, Scene::Quit) else { unreachable!() };
                e.say(match result {
                    Some(crate::play::Result_::Won) => "YOU WON. THE REPLAY IS SAVED.",
                    Some(crate::play::Result_::Lost) => "YOU LOST. THE REPLAY IS SAVED.",
                    _ => "YOU LEFT THE MATCH. THE REPLAY IS SAVED.",
                });
                Some(Scene::Editor(e))
            }
            Scene::TestSetup(t) if t.start.is_some() => {
                let (setup, me) = t.start.take().unwrap();
                Some(Scene::start_test_match(setup, me, Flow { dir: t.dir.clone(), choices: t.choices.clone() }))
            }
            Scene::TestMatch(p, flow) if p.done => Some(Scene::Notes(Box::new(Notes::new(p.summary(), &flow.dir)), flow.clone())),
            Scene::Notes(n, flow) => match n.next {
                Some(Next::Again) => Some(Scene::TestSetup(Box::new(TestSetup::new(&flow.dir, flow.choices.clone())))),
                Some(Next::Quit) => Some(Scene::Quit),
                None => None,
            },
            _ => None,
        };
        match next {
            Some(s) => {
                *self = s;
                true
            }
            None => false,
        }
    }
}
