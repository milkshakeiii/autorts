//! Short-lived observations of resolved combat for a live client. No game rule
//! reads this history. Headless games leave it uninitialised.

use std::collections::VecDeque;
use std::sync::OnceLock;

use crate::combat::{CastTarget, EffectRules, Target};
use crate::data::{AreaShape, AttackType};
use crate::terrain::Pos;
use crate::world::TICKS_PER_SECOND;

#[derive(Clone, Debug)]
pub enum CombatEvent {
    /// Only once payment and targeting succeeded, at the actual place of the cast.
    Cast { caster: u32, kind: usize, ability: usize, target: CastTarget, at: Pos },
    /// Mana burnt off a unit: what it had, and what it has now.
    Drained { unit: u32, was: i64, now: i64 },
    /// On contact, including the actual chain order and secondary hits. A projectile
    /// that has already travelled should not flash its source again on arrival.
    Strike {
        source: Target,
        from: Pos,
        at: Pos,
        kind: AttackType,
        area: Option<(AreaShape, i64, i64)>,
        reach: i64,
        effects: Vec<EffectRules>,
        /// What the attack was paid for with, if it was an enhanced one: mana, health.
        paid: [bool; 2],
        hits: Vec<(Target, Pos)>,
        travelled: bool,
    },
}

#[derive(Clone, Default)]
pub struct CombatEvents(OnceLock<VecDeque<(u64, CombatEvent)>>);

impl CombatEvents {
    /// Subscribe when a view opens, even if several views share the same game.
    pub fn watch(&self) {
        self.0.get_or_init(VecDeque::new);
    }

    pub fn recent(&self) -> impl Iterator<Item = &(u64, CombatEvent)> {
        self.0.get().into_iter().flatten()
    }

    pub(crate) fn watching(&self) -> bool {
        self.0.get().is_some()
    }

    pub(crate) fn push(&mut self, tick: u64, event: CombatEvent) {
        if let Some(events) = self.0.get_mut() {
            events.push_back((tick, event));
        }
    }

    pub(crate) fn expire(&mut self, now: u64) {
        if let Some(events) = self.0.get_mut() {
            while events.front().is_some_and(|(tick, _)| now.saturating_sub(*tick) >= TICKS_PER_SECOND as u64) {
                events.pop_front();
            }
        }
    }
}

#[cfg(test)]
mod tests;
