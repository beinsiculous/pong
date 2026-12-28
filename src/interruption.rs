//! A cancelled hold leaves the patty where it was. Only a deliberate lift launches it.
use crate::types::{PongGame, Side};
use engine_core::prelude::*;

/// Toggle carries survive the loss of an unrelated aiming finger. Disconnecting
/// the controller itself still ends a latched grip even after its button came up.
pub(crate) fn grip_lost(ctx: &GameContext, player: PlayerId, latch: Option<PressOwner>) -> bool {
    if let Some(owner) = latch {
        return match owner {
            PressOwner::Local => false,
            PressOwner::Guest => ctx.input.remote_players().was_cleared(player),
            PressOwner::Gamepad(id) => ctx.input.gamepads().disconnected(id),
        };
    }
    ctx.players.hold_interrupted(player, GameAction::Action1, ctx.input)
}

pub(crate) fn wardrobe_retired_controls(ctx: &GameContext, player: PlayerId) -> bool {
    !ctx.input.remote_players().was_cleared(player)
        && !ctx.players.player(player).and_then(|binding| binding.pad())
            .is_some_and(|id| ctx.input.gamepads().disconnected(id))
        && ctx.input.remote_players().interrupted_actions(player) == 0
}

impl PongGame {
    pub(crate) fn drop_interrupted_grips(&mut self, ctx: &mut GameContext) {
        // A frozen wardrobe deliberately retires the controls under it.
        let frozen = self.pause.is_active() && self.wardrobe.as_ref().is_some_and(|wardrobe| wardrobe.is_open());
        if self.arena.playing.is_some() {
            self.drop_interrupted_arena_grips(ctx, frozen);
            return;
        }
        for (side, player) in [(Side::Left, PlayerId::P1), (Side::Right, PlayerId::P2)] {
            self.tongs.get_mut(side).interrupted = false;
            if self.is_cpu_tong(side) {
                continue;
            }
            let control = self.tongs.get_mut(side);
            let latched = crate::menu::jaws_toggle(ctx.settings) && control.closed && !control.stick_closed;
            if frozen && !latched && wardrobe_retired_controls(ctx, player) {
                continue;
            }
            if !grip_lost(ctx, player, latched.then_some(control.latch_owner)) {
                continue;
            }
            control.interrupted = true;
            control.replacement_flick = None;
            control.closed = false;
            control.stick_closed = false;
            control.stick_reengage = false;
            control.button_reengage = false;
            control.reengage_aim = None;
            control.pending_flick_throw = None;
            control.protection = 0.0;
            if let Some(ball) = control.held.take() {
                if let Some(collider) = ctx.world.get_mut::<Collider>(ball) {
                    collider.is_sensor = false;
                }
                self.physics.set_velocity(ball, Vec2::ZERO, 0.0);
            }
        }
    }
}
