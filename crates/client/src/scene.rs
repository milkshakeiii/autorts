//! What the window runs and shows. Until the player's controls exist (stage 5),
//! it's one of the demos. Only the sprite demo takes orders.

use autorts_sim::game::Game;
use autorts_sim::opening::{Opening, demo_openings};
use autorts_sim::rng::Rng;
use autorts_sim::scenario::{DemoGroup, demo_wander, movement_demo};
use autorts_sim::world::World;

use crate::palette::Palette;
use crate::present::Framebuffer;
use crate::sprite_demo::SpriteDemo;
use crate::view::{Camera, draw_frame, draw_frame_fogged};

thread_local! {
    static FOG: std::cell::RefCell<Option<u8>> = const { std::cell::RefCell::new(None) };
}

/// Shows games as one player sees them, under fog of war, or (with `None`, the
/// default) everything, so demos show both sides.
pub fn set_fog(player: Option<u8>) {
    FOG.with(|f| *f.borrow_mut() = player);
}

pub enum Scene {
    /// Stage 2's demo: groups of both factions wandering the map. With no groups,
    /// just a map.
    Movement { world: Box<World>, groups: Vec<DemoGroup>, rng: Rng },
    /// Stage 3's demo: the two scripted openings building their economies.
    Economy { game: Box<Game>, openings: Vec<Opening> },
    /// Stage 4's fights, one at a time (see `autorts_sim::fights`).
    Fight { game: Box<Game>, number: usize },
    /// The sprite test's units on a small map, to see their animations in play.
    Sprites(Box<SpriteDemo>),
    /// Stage 5: a match the player plays (see `play`).
    Play(Box<crate::play::Play>),
    /// A match between two bots, to watch: a replay, since a setup always plays out
    /// the same way.
    Match { game: Box<Game>, bots: Vec<autorts_bot::Bot> },
}

impl Scene {
    pub fn movement() -> Scene {
        let (world, groups) = movement_demo();
        Scene::Movement { world: Box::new(world), groups, rng: Rng::new(7) }
    }

    /// A map with nothing on it.
    pub fn map_only(world: World) -> Scene {
        Scene::Movement { world: Box::new(world), groups: Vec::new(), rng: Rng::new(7) }
    }

    /// A match to play, as Terran (0) or Zerg (1).
    pub fn play(faction: usize) -> Scene {
        Scene::Play(Box::new(crate::play::Play::new(faction)))
    }

    /// The match being played, if this is one.
    pub fn play_mut(&mut self) -> Option<&mut crate::play::Play> {
        match self {
            Scene::Play(p) => Some(p),
            _ => None,
        }
    }

    /// A match between two bots.
    pub fn bot_match(setup: &autorts_bot::matches::Setup) -> Result<Scene, String> {
        let (game, bots) = setup.start()?;
        Ok(Scene::Match { game: Box::new(game), bots: bots.into() })
    }

    pub fn economy() -> Scene {
        Scene::Economy { game: Box::new(Game::demo()), openings: demo_openings() }
    }

    /// One of the stage 4 fights, numbered from 1.
    pub fn fight(number: usize) -> Option<Scene> {
        let game = autorts_sim::fights::fight_game(number.checked_sub(1)?)?;
        Some(Scene::Fight { game: Box::new(game), number })
    }

    /// The sprite demo. With `scripted`, the units follow a script, for runs without
    /// a window.
    pub fn sprites(scripted: bool) -> Scene {
        Scene::Sprites(Box::new(SpriteDemo::new(scripted)))
    }

    /// The sprite demo's walks scene: every unit walking each facing, at each pace.
    pub fn walks() -> Scene {
        Scene::Sprites(Box::new(SpriteDemo::walks()))
    }

    pub fn world(&self) -> &World {
        match self {
            Scene::Movement { world, .. } => world,
            Scene::Economy { game, .. } | Scene::Fight { game, .. } | Scene::Match { game, .. } => &game.world,
            Scene::Play(p) => &p.game.world,
            Scene::Sprites(d) => &d.world,
        }
    }

    pub fn game(&self) -> Option<&Game> {
        match self {
            Scene::Movement { .. } | Scene::Sprites(_) => None,
            Scene::Economy { game, .. } | Scene::Fight { game, .. } | Scene::Match { game, .. } => Some(game),
            Scene::Play(p) => Some(&p.game),
        }
    }

    pub fn palette(&self) -> Palette {
        match self {
            Scene::Sprites(d) => d.palette(),
            _ => Palette::debug(),
        }
    }

    /// Where the camera starts.
    pub fn start_camera(&self) -> Camera {
        match self {
            Scene::Sprites(d) => d.start_camera(),
            Scene::Play(p) => p.start_camera(),
            Scene::Fight { game, .. } => {
                let mut c = Camera { x: 0, y: 0 };
                let (x, y) = autorts_sim::fights::fight_center();
                c.center_on(x, y, &game.world.map);
                c
            }
            _ => Camera::at_start(&self.world().map, 1),
        }
    }

    /// Draws the whole frame: as player 1 sees it if fog is on (see `set_fog`).
    pub fn draw(&self, fb: &mut Framebuffer, cam: Camera) {
        match self {
            Scene::Sprites(d) => d.draw(fb, cam),
            Scene::Play(p) => p.draw(fb, cam),
            _ => match (self.game(), FOG.with(|f| *f.borrow())) {
                (Some(g), Some(p)) => draw_frame_fogged(fb, g, cam, p),
                _ => draw_frame(fb, self.world(), self.game(), cam),
            },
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

    /// One tick.
    pub fn step(&mut self) {
        match self {
            Scene::Movement { world, groups, rng } => {
                demo_wander(world, groups, rng);
                world.step();
            }
            Scene::Economy { game, openings } => autorts_sim::opening::step(game, openings),
            Scene::Match { game, bots } => {
                // The match stops when it's won.
                if game.winner().is_none() {
                    autorts_bot::matches::step(game, bots);
                }
            }
            Scene::Fight { game, .. } => game.step(),
            Scene::Sprites(d) => d.step(),
            Scene::Play(p) => p.step(),
        }
    }
}
