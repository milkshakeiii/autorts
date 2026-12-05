//! What the window runs and shows. Until the player's controls exist (stage 5),
//! it's one of the demos.

use autorts_sim::game::Game;
use autorts_sim::opening::{Opening, demo_openings};
use autorts_sim::rng::Rng;
use autorts_sim::scenario::{DemoGroup, demo_wander, movement_demo};
use autorts_sim::world::World;

pub enum Scene {
    /// Stage 2's demo: groups of both factions wandering the map. With no groups,
    /// just a map.
    Movement { world: Box<World>, groups: Vec<DemoGroup>, rng: Rng },
    /// Stage 3's demo: the two scripted openings building their economies.
    Economy { game: Box<Game>, openings: Vec<Opening> },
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

    pub fn economy() -> Scene {
        Scene::Economy { game: Box::new(Game::demo()), openings: demo_openings() }
    }

    pub fn world(&self) -> &World {
        match self {
            Scene::Movement { world, .. } => world,
            Scene::Economy { game, .. } => &game.world,
        }
    }

    pub fn game(&self) -> Option<&Game> {
        match self {
            Scene::Movement { .. } => None,
            Scene::Economy { game, .. } => Some(game),
        }
    }

    /// One tick.
    pub fn step(&mut self) {
        match self {
            Scene::Movement { world, groups, rng } => {
                demo_wander(world, groups, rng);
                world.step();
            }
            Scene::Economy { game, openings } => autorts_sim::opening::step(game, openings),
        }
    }
}
