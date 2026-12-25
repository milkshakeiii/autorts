//! The Auto-RTS simulation. It has no graphics, so it can run headless for tests and bots.

pub mod abilities;
pub mod art;
pub mod campaign;
pub mod cards;
pub mod check;
pub mod combat;
pub mod combat_events;
#[cfg(test)]
mod combat_tests;
pub mod data;
pub mod edit;
pub mod fights;
pub mod game;
pub mod jump;
pub mod map;
pub mod opening;
pub mod points;
pub mod rng;
pub mod scenario;
pub mod teams;
pub mod templates;
pub mod terrain;
pub mod world;
