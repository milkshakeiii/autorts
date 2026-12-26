//! A campaign level's two minds, and playing one without a window.
//!
//! The level itself, its team and its rules are the game's
//! (`autorts_sim::campaign`); here are the bots for it. In a match the player's
//! units are run by the tactical layer, as in any match, and the other side by the
//! bot the level names. In the other levels a script sends the enemy in, so nobody
//! plays it, and the player's units do what they're told (the hero, the fliers) or
//! walk by themselves (lanes). There's one bot, and it always plays as well as it can: a level's
//! made easier by its own numbers (`enemy_train_speed`), not by a worse bot.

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
    use autorts_sim::data::Faction;

    #[test]
    fn every_level_has_its_bots() {
        for l in levels() {
            let run = autorts_sim::campaign::start(l, &sample_team(&l.id), 3).unwrap();
            let b = bots(l, &run.game, "tactics5", 3).unwrap_or_else(|e| panic!("level {}: {e}", l.id));
            assert_eq!(b[0].name, if l.genre == Genre::Match { "tactics5" } else { "idle" }, "{}", l.id);
        }
    }

    #[test]
    fn the_first_match_is_won_by_a_bot_with_the_first_three_sockets() {
        let l = level("1").unwrap();
        // (Its five workers meet the nest's first eight before there's a fighter, and it goes by
        // one worker: one of sixteen was lost so, 2026-12-26.)
        let played: Vec<_> = std::thread::scope(|s| {
            let all: Vec<_> = (1..=6).map(|seed| s.spawn(move || play(l, &sample_team("1"), "v5", seed, 20).unwrap())).collect();
            all.into_iter().map(|t| t.join().unwrap()).collect()
        });
        assert!(played.iter().filter(|p| p.0 == Some(true)).count() >= 5, "{played:?}");
    }

    /// The first match as a person plays it: the tactical layer running the units,
    /// and someone pressing the hall's buttons (workers up to so many, then fighters,
    /// whenever the hall is free). What happened: whether it was won, the seconds it
    /// took, and the workers and fighters lost.
    ///
    /// (The bot playing the whole side, above, isn't that: its build layer tells its
    /// tactical layer things, and it won this level while a person's army never left
    /// home.)
    fn first_match_as_a_player(team: &Faction, workers: usize, minutes: u64) -> (Option<bool>, u64, usize, usize) {
        let l = level("1").unwrap();
        let mut run = autorts_sim::campaign::start(l, team, 5).unwrap();
        let mut bots = bots(l, &run.game, "tactics5", 5).unwrap();
        let wk = run.game.unit_kind_index(0, "worker").unwrap();
        let fk = run.game.unit_kind_index(0, "fighter_1").unwrap();
        let hall = run.game.buildings.iter().find(|b| b.owner == ME).unwrap().id;
        let (mut lost_workers, mut lost_fighters) = (0, 0);
        while run.game.world.tick < minutes * 60 * TICKS_PER_SECOND as u64 && run.script.outcome().is_none() {
            let g = &mut run.game;
            if g.world.tick.is_multiple_of(TICKS_PER_SECOND as u64) && g.building(hall).is_some_and(|b| b.queue.is_empty()) {
                let have = g.world.units.iter().filter(|u| u.owner == ME && u.kind == wk).count();
                let _ = g.queue_train(hall, if have < workers { wk } else { fk }, Some(autorts_sim::data::Resource::Matter));
            }
            step(&mut run, &mut bots);
            lost_workers += run.game.deaths.iter().filter(|d| d.owner == ME && d.kind == wk).count();
            lost_fighters += run.game.deaths.iter().filter(|d| d.owner == ME && d.kind == fk).count();
        }
        (run.script.outcome(), run.game.world.tick / TICKS_PER_SECOND as u64, lost_workers, lost_fighters)
    }

    /// The team Henry played the first match with (2026-12-19): a slow worker that
    /// gathers standing, one to a patch, and takes a supply and a half; a fighter
    /// that costs 110 and hits for 25 three times a second.
    fn henrys_first_team() -> Faction {
        use autorts_sim::data::{Ability, Deposit, Resource, Sharing};
        let mut team = sample_team("1");
        let w = team.units.iter_mut().find(|u| u.id == "worker").unwrap();
        (w.health, w.speed, w.supply, w.build_time, w.cost.matter) = (55.0, 1.4, 1.5, 21.9, 109);
        for a in w.abilities.iter_mut() {
            match a {
                Ability::Gather { resource: Resource::Matter, sharing, deposit, amount, time, rate, .. } => (*sharing, *deposit, *amount, *time, *rate) = (Sharing::OnePerNode, Deposit::Instant, None, None, Some(2.3)),
                Ability::Gather { rate, .. } => *rate = Some(1.0),
                _ => {}
            }
        }
        let f = team.units.iter_mut().find(|u| u.id == "fighter_1").unwrap();
        (f.speed, f.cost.matter) = (3.25, 110);
        (f.defenses.melee, f.defenses.ranged, f.defenses.special) = (10.0, 20.0, 20.0);
        (f.attacks[0].damage, f.attacks[0].cooldown) = (25.0, 0.3);
        team
    }

    /// Henry, 2026-12-19, of this level: "the AI keeps losing my workers and isn't
    /// scouting/pressuring with my fighting units", and "it can easily win and yet is
    /// doing nothing". His five fighters waited at home for ten minutes while six
    /// workers were sent to look, one after another, and killed: the tactical layer
    /// took the nest to have made as much army as he had, in monsters at 6 to 10
    /// matter each. Now an army that can take the nest goes once a scout has seen
    /// its guards, and takes it. (The scout that looks may not get back: his worker
    /// is slower than the guards.)
    #[test]
    fn an_army_that_can_take_the_nest_goes_and_takes_it() {
        let team = henrys_first_team();
        for workers in [4, 5] {
            let (won, seconds, lost_workers, lost_fighters) = first_match_as_a_player(&team, workers, 10);
            println!("his team, {workers} workers: {won:?} after {seconds} s, {lost_workers} workers and {lost_fighters} fighters lost");
            assert_eq!(won, Some(true), "{workers} workers: after {seconds} s");
            assert!(seconds < 180, "{workers} workers: it took {seconds} s");
            assert!(lost_workers <= 1 && lost_fighters == 0, "{workers} workers: {lost_workers} workers and {lost_fighters} fighters lost");
        }
    }

    /// And with the team as it starts out, whether the hall makes fighters from the
    /// first or workers first.
    #[test]
    fn the_first_match_is_won_with_someone_pressing_the_halls_buttons() {
        for workers in [4, 7] {
            let (won, seconds, lost_workers, lost_fighters) = first_match_as_a_player(&sample_team("1"), workers, 10);
            println!("the team as it starts, {workers} workers: {won:?} after {seconds} s, {lost_workers} workers and {lost_fighters} fighters lost");
            assert_eq!(won, Some(true), "{workers} workers: after {seconds} s, {lost_workers} workers and {lost_fighters} fighters lost");
            assert!(seconds < 360 && lost_workers <= 2, "{workers} workers: {seconds} s, {lost_workers} workers and {lost_fighters} fighters lost");
        }
    }

    /// Every match, with the bot playing the team someone reaching it would have: each
    /// can be won. Slow without `--release`, so it's run by hand: `cargo test --release
    /// -p autorts-bot the_matches -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn the_matches_can_all_be_won() {
        for l in levels().iter().filter(|l| l.genre == Genre::Match) {
            let (won, ticks) = play(l, &sample_team(&l.id), "v5", 5, 25).unwrap();
            println!("level {} ({} against {} played by {}): {won:?} after {}:{:02}", l.id, l.map, l.enemy, l.enemy_bot(), ticks / 24 / 60, ticks / 24 % 60);
            assert_eq!(won, Some(true), "level {}", l.id);
        }
    }
}
