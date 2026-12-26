//! The Auto-RTS simulation. It has no graphics, so it can run headless for tests and bots.
//!
//! Most of it is the match itself, the same in every mode. Each of the game's four modes has
//! its rules in modules of its own (the client's `mode.rs` says more):
//!
//! - Campaign: `campaign`.
//! - Card draft: `cards`.
//! - Sockets: `templates`.
//! - Free design: `edit` and `points` (every mode's teams are priced by `points`).
//!
//! **For testing only, and no part of the game:** `test_factions` (Terran and Zerg), and what's
//! played with them, `opening` and `scenario`, and the scripted fights in `fights` (whose
//! helpers for setting a fight up are the bot's too).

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
pub mod test_factions;
pub mod world;
