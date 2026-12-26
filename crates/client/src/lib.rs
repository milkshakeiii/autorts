//! The Auto-RTS client: everything that draws, listens to input, or opens a window.

/// Which version of the game this is: the commit it was built from.
pub const BUILD: &str = env!("AUTORTS_BUILD");

pub mod app;
pub mod blueprint;
pub mod campaign_screen;
pub mod card;
pub mod cards_screen;
pub mod colors;
pub mod cursor;
pub mod describe;
pub mod draft;
pub mod fields;
pub mod files;
mod flame;
mod fog;
pub mod font;
pub mod jumps;
pub mod map_art;
pub mod mode;
pub mod palette;
pub mod play;
pub mod present;
pub mod scene;
pub mod screens;
pub mod screenshot;
mod shadows;
pub mod sprite_demo;
pub mod sprites;
pub mod transform;
pub mod unit_art;
pub mod view;
