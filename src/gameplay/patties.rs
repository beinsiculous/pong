//! What a patty's face says about what is happening to him. The rules of both modes stay out of it:
//! each tells it only how he moves and whether he is held, and the change since last frame says
//! whether he was grabbed, thrown or bounced.

use ecs::{ComponentMeta, DeriveComponentMeta};
use engine_core::prelude::*;
use serde::{Deserialize, Serialize};

use crate::constants::FLUNG_SPEED;
use crate::types::*;

/// A bounce turns him at least this far, as a cosine. Flight alone never turns him.
const STRAIGHT_ON: f32 = 0.995;

/// How a patty moves in one frame, kept on him to compare the next with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, DeriveComponentMeta)]
pub(crate) struct PattyMotion {
    /// The seat that holds him.
    pub(crate) holder: Option<usize>,
    pub(crate) velocity: Vec2,
}

/// The editor puts back only the components it knows when Play stops, and a patty without his
/// motion never reacts again.
pub(crate) fn register_patty_motion() {
    ecs::register_components(|registry| registry.register_transient::<PattyMotion>());
}

impl PattyMotion {
    fn flies(self) -> bool {
        self.holder.is_none() && self.velocity.length() > FLUNG_SPEED
    }

    fn bounced_since(self, before: PattyMotion) -> bool {
        let (from, to) = (before.velocity.normalize_or_zero(), self.velocity.normalize_or_zero());
        self.holder.is_none() && before.holder.is_none() && from != Vec2::ZERO && to != Vec2::ZERO && from.dot(to) < STRAIGHT_ON
    }
}

/// The clip state he goes to, or `None` to let what he plays run on.
fn next_state(playing: &str, before: PattyMotion, now: PattyMotion) -> Option<&'static str> {
    // A flame outranks every face: it is how a boosted patty is told from the others.
    if playing == MEATBALL_TOASTED {
        return None;
    }
    let is_knocked = before.holder.is_some() && now.holder.is_none() && !now.flies();
    if now.holder.is_some() && now.holder != before.holder {
        Some(PATTY_GRABBED)
    } else if now.bounced_since(before) || is_knocked {
        Some(if now.flies() { PATTY_SMACKED } else { PATTY_BUMPED })
    } else if before.holder == now.holder && [PATTY_GRABBED, PATTY_SMACKED, PATTY_BUMPED].contains(&playing) {
        None
    } else {
        Some(if now.flies() { PATTY_FLUNG } else { MEATBALL_IDLE })
    }
}

pub(crate) fn act_out(world: &mut World, patty: EntityId, now: PattyMotion) {
    let Some(motion) = world.get_mut::<PattyMotion>(patty) else { return };
    let before = std::mem::replace(motion, now);
    let Some(playing) = world.get::<ClipStateMachine>(patty).map(|machine| machine.state().to_string()) else { return };
    if let Some(state) = next_state(&playing, before, now) {
        set_clip_state(world, patty, state);
    }
}

/// Put him back to waiting, with nothing behind him to react to.
pub(crate) fn settle(world: &mut World, patty: EntityId) {
    if let Some(motion) = world.get_mut::<PattyMotion>(patty) {
        *motion = PattyMotion::default();
    }
    set_clip_state(world, patty, MEATBALL_IDLE);
}

impl PongGame {
    pub(super) fn act_out_patties(&mut self, world: &mut World) {
        for patty in self.balls.all() {
            let now = PattyMotion {
                holder: [Side::Left, Side::Right].iter().position(|&side| self.tongs.get(side).held == Some(patty)),
                velocity: self.physics.get_body_velocity(patty).map_or(Vec2::ZERO, |(velocity, _)| velocity),
            };
            act_out(world, patty, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELD: PattyMotion = PattyMotion { holder: Some(0), velocity: Vec2::ZERO };
    const STOLEN: PattyMotion = PattyMotion { holder: Some(1), velocity: Vec2::ZERO };
    const fn loose(x: f32, y: f32) -> PattyMotion {
        PattyMotion { holder: None, velocity: Vec2::new(x, y) }
    }

    #[test]
    fn a_patty_still_reacts_after_the_editor_stops_a_play_session() {
        let mut harness = engine_core::test_support::GameHarness::new(PongGame::default(), GameConfig::new("patties"));
        let patty = harness.context(|game, _| game.balls.all()[0]);
        let before_play = editor::world_snapshot::WorldSnapshot::capture(harness.world());
        assert_eq!(before_play.loss_warning(), None);

        harness.context(|_, ctx| {
            before_play.restore(ctx.world);
            act_out(ctx.world, patty, HELD);
            assert_eq!(ctx.world.get::<ClipStateMachine>(patty).unwrap().state(), PATTY_GRABBED);
        });
    }

    #[test]
    fn each_thing_that_happens_to_a_patty_shows_on_his_face() {
        let still = loose(0.0, 0.0);
        for (playing, before, now, expected, what) in [
            (MEATBALL_IDLE, still, still, Some(MEATBALL_IDLE), "waiting"),
            (MEATBALL_IDLE, still, loose(250.0, 0.0), Some(MEATBALL_IDLE), "served, slowly"),
            (MEATBALL_IDLE, loose(250.0, 0.0), HELD, Some(PATTY_GRABBED), "grabbed"),
            (PATTY_GRABBED, HELD, HELD, None, "the grab plays out"),
            (MEATBALL_IDLE, HELD, STOLEN, Some(PATTY_GRABBED), "stolen out of a grip"),
            (PATTY_GRABBED, HELD, loose(580.0, 0.0), Some(PATTY_FLUNG), "thrown before it has"),
            (PATTY_FLUNG, loose(580.0, 0.0), loose(-580.0, 0.0), Some(PATTY_SMACKED), "off a rail or a shut jaw"),
            (PATTY_SMACKED, loose(-580.0, 0.0), loose(-580.0, 0.0), None, "the smack plays out"),
            (PATTY_SMACKED, loose(-580.0, 0.0), HELD, Some(PATTY_GRABBED), "caught out of it"),
            (MEATBALL_IDLE, loose(250.0, 0.0), loose(250.0, 60.0), Some(PATTY_BUMPED), "a slow glance"),
            (MEATBALL_IDLE, HELD, loose(250.0, 0.0), Some(PATTY_BUMPED), "knocked loose"),
            (MEATBALL_TOASTED, HELD, loose(580.0, 0.0), None, "a flame outranks a throw"),
            (MEATBALL_TOASTED, loose(250.0, 0.0), HELD, None, "and a grab"),
        ] {
            assert_eq!(next_state(playing, before, now), expected, "{what}");
        }
    }
}
