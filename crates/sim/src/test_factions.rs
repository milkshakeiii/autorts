//! **For testing only**: Terran and Zerg.
//!
//! Two whole factions with roughly Brood War's numbers. They were the first there were, to
//! build the game and its bot on something known to work, and they're still what most tests,
//! the demos and the client's test match are played with. They aren't part of the game. Henry,
//! 2026-12-24: "I don't care about Zerg itself of course because that's just for testing, it
//! isn't a final game feature. But the bot should be able to play it well because generality is
//! our goal".
//!
//! In the game itself every team is somebody's own: the campaign's (`campaign`), a drafted deck's
//! (`cards`), one made by filling in a template's sockets (`templates`), or one designed freely.
//! So a side in a match is either one of these or a team of its own, and has to say which
//! (`autorts_bot::matches::Team`).

use crate::data::Faction;

pub const TERRAN_TOML: &str = include_str!("../../../data/test_factions/terran.toml");
pub const ZERG_TOML: &str = include_str!("../../../data/test_factions/zerg.toml");

/// One of the two factions kept for testing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TestFaction {
    Terran,
    Zerg,
}

impl TestFaction {
    pub const ALL: [TestFaction; 2] = [TestFaction::Terran, TestFaction::Zerg];

    /// Its name on a command line and in a match's setup line.
    pub fn name(self) -> &'static str {
        match self {
            TestFaction::Terran => "terran",
            TestFaction::Zerg => "zerg",
        }
    }

    pub fn from_name(name: &str) -> Option<TestFaction> {
        TestFaction::ALL.into_iter().find(|f| f.name() == name)
    }

    /// The other one.
    pub fn other(self) -> TestFaction {
        match self {
            TestFaction::Terran => TestFaction::Zerg,
            TestFaction::Zerg => TestFaction::Terran,
        }
    }

    /// Its data file.
    pub fn toml(self) -> &'static str {
        match self {
            TestFaction::Terran => TERRAN_TOML,
            TestFaction::Zerg => ZERG_TOML,
        }
    }

    pub fn load(self) -> Faction {
        Faction::parse(self.toml()).unwrap_or_else(|e| panic!("data/test_factions/{}.toml: {e}", self.name()))
    }
}

/// Both, in the order of `TestFaction::ALL`: a game made with these has Terran as its faction 0
/// and Zerg as 1.
pub fn both() -> Vec<Faction> {
    TestFaction::ALL.map(TestFaction::load).to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// They say what they are where someone would open them.
    #[test]
    fn their_files_say_theyre_for_testing() {
        for f in TestFaction::ALL {
            assert!(f.toml().starts_with("# FOR TESTING ONLY."), "{}", f.name());
            assert_eq!(TestFaction::from_name(f.name()), Some(f));
            assert_eq!(f.load().faction.name.to_lowercase(), f.name());
        }
    }
}
