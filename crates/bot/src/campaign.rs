//! A campaign level's two minds, and playing one without a window.
//!
//! The level itself, its team and its rules are the game's
//! (`autorts_sim::campaign`); here are the bots for it. In a match the player's
//! units are run by the tactical layer, as in any match, and the other side by the
//! bot the level names. In the other levels a script sends the enemy in, so nobody
//! plays it, and the player's units do what they're told (the hero, the fliers) or
//! walk by themselves (lanes).

use autorts_sim::campaign::{Level, ME, Run};
use autorts_sim::data::Faction;
use autorts_sim::game::Game;
use autorts_sim::world::TICKS_PER_SECOND;

use crate::Bot;

/// The level's bots: the player's side played by `player` in a match (the
/// tactical layer for a person, a whole bot to try the level without one), and by
/// nobody otherwise.
pub fn bots(level: &Level, g: &Game, player: &str, seed: u64) -> Result<[Bot; 2], String> {
    let mine = if level.scripted() { "idle" } else { player };
    Ok([Bot::new(mine, g, 1, seed)?, Bot::new(level.enemy_bot(), g, 2, seed)?])
}

/// One tick of a level: its script, both bots, then the game.
pub fn step(run: &mut Run, bots: &mut [Bot]) {
    run.script.tick(&mut run.game);
    crate::matches::step(&mut run.game, bots);
}

/// Plays a level with a bot on the player's side, to its end or for so many
/// minutes. Returns whether it was won, if it ended, and the ticks it took.
pub fn play(level: &Level, team: &Faction, player: &str, seed: u64, max_minutes: u32) -> Result<(Option<bool>, u64), String> {
    let mut run = autorts_sim::campaign::start(level, team, seed)?;
    let mut bots = bots(level, &run.game, player, seed)?;
    let limit = max_minutes as u64 * 60 * TICKS_PER_SECOND as u64;
    while run.game.world.tick < limit && run.script.outcome().is_none() {
        step(&mut run, &mut bots);
    }
    let _ = ME;
    Ok((run.script.outcome(), run.game.world.tick))
}

#[cfg(test)]
mod tests {
    use super::*;
    use autorts_sim::campaign::{Genre, level, levels, sample_team};

    #[test]
    fn every_level_has_its_bots() {
        for l in levels() {
            let run = autorts_sim::campaign::start(l, &sample_team(&l.id), 3).unwrap();
            let b = bots(l, &run.game, "tactics4", 3).unwrap_or_else(|e| panic!("level {}: {e}", l.id));
            assert_eq!(b[0].name, if l.genre == Genre::Match { "tactics4" } else { "idle" }, "{}", l.id);
        }
    }

    #[test]
    fn the_first_match_is_won_by_a_bot_with_the_first_three_sockets() {
        let l = level("1").unwrap();
        let (won, ticks) = play(l, &sample_team("1"), "v4", 5, 20).unwrap();
        assert_eq!(won, Some(true), "after {} s", ticks / 24);
    }

    /// Every match, with bot v4 playing the team someone reaching it would have: each
    /// can be won. Slow without `--release`, so it's run by hand: `cargo test --release
    /// -p autorts-bot the_matches -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn the_matches_can_all_be_won() {
        for l in levels().iter().filter(|l| l.genre == Genre::Match) {
            let (won, ticks) = play(l, &sample_team(&l.id), "v4", 5, 25).unwrap();
            println!("level {} ({} against {} played by {}): {won:?} after {}:{:02}", l.id, l.map, l.enemy, l.enemy_bot(), ticks / 24 / 60, ticks / 24 % 60);
            assert_eq!(won, Some(true), "level {}", l.id);
        }
    }
}
