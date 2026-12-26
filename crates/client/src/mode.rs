//! **The ways to play.** Everything a person can start is one of these, and says which.
//!
//! The game has four, each separate from the others, with its own button on the start screen:
//!
//! | Mode | What the player has | Its rules | Its screens | Its data |
//! |---|---|---|---|---|
//! | Campaign | One team that grows level by level, each level opening more of its sockets | `autorts_sim::campaign` | `campaign_screen`, and `blueprint` to design in before a level | `data/campaign/`, and two levels' enemies from `data/teams/` |
//! | Card draft | A deck: a setup, a worker and twelve cards, for one battle | `autorts_sim::cards` | `draft`, `card` | `data/cards/` |
//! | Sockets | A template to fill in: its rectangles, wires and maximums are fixed, and what goes in each is the player's | `autorts_sim::templates` | `blueprint` | `data/templates/` |
//! | Free design | A team of any shape, weighed by its team cost | `autorts_sim::edit`, `autorts_sim::points` | `blueprint` | none: it's all the player's |
//!
//! And there's one that **isn't part of the game**:
//!
//! | Mode | What it's for | Its rules | Its screens | Its data |
//! |---|---|---|---|---|
//! | Test match | Trying the game and the bot out with the two test factions, Terran and Zerg, as they are | `autorts_sim::test_factions` | `screens::TestSetup`, `screens::Notes` | `data/test_factions/` |
//!
//! What crosses from one to another, and nothing else does:
//!
//! - A battle, a level and a match are all `play::Play`, against the one bot (`play::BOT`) or a
//!   level's script.
//! - The campaign's team is a template with sockets too, so it's designed on the same screen as
//!   the socket mode's (`blueprint::Editor`). No other team can be opened there, and it's saved
//!   with the campaign.
//! - The socket mode's teams and the free designs are saved in one folder, `factions`. Each mode
//!   lists only its own.
//! - A team from either of those two plays against a test faction, for want of anything better:
//!   the button that says which is VS TEST TERRAN or VS TEST ZERG.
//! - Two options the program can be started with, for trying maps out, hold in every mode:
//!   `--terrain`, how maps are drawn, and `--map` with a match to play, the map it's on (but the
//!   campaign's levels keep their own).
//!
//! "Socket" means one thing: a place in a template that a design fills. What a deck's cards go
//! in are its *places*, and which places there are is its *setup* (`autorts_sim::cards::DeckSetup`).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Campaign,
    Draft,
    Sockets,
    FreeDesign,
    /// **For testing only.**
    TestMatch,
}

impl Mode {
    /// The game's own four, in the order the start screen has them.
    pub const GAME: [Mode; 4] = [Mode::Campaign, Mode::Draft, Mode::Sockets, Mode::FreeDesign];

    /// Its name, wherever it's shown.
    pub fn title(self) -> &'static str {
        match self {
            Mode::Campaign => "CAMPAIGN",
            Mode::Draft => "CARD DRAFT",
            Mode::Sockets => "SOCKETS",
            Mode::FreeDesign => "FREE DESIGN",
            Mode::TestMatch => "TEST MATCH",
        }
    }
}
