use engine_core::prelude::*;
use crate::jaw::*;
use crate::spawning::lay_tong_jaw;
use crate::types::*;
impl PongGame {
    /// Lay each tong's jaw the way this match rests it, and dress the collider to
    /// match. The resting jaw is where `scored_on` returns to, so it is part of the
    /// table rather than a runtime flag: the machine is rebuilt, not nudged.
    pub(crate) fn lay_tong_jaws(&mut self, world: &mut World) {
        let (Some(left), Some(right)) =
            (self.playfield.left_paddle, self.playfield.right_paddle)
        else {
            return;
        };
        for (side, tong) in [(Side::Left, left), (Side::Right, right)] {
            let rest = Jaw::Open;
            let mut control = *self.tongs.get(side);
            control.jaw = rest;
            *self.tongs.get_mut(side) = control;
            lay_tong_jaw(world, tong, control.facing, rest);
        }
    }
}

/// Work one tong's machine for the frame: the jaw it is now asked for, in the facing
/// its stick now asks for.
///
/// Both move only from a resting jaw. A `closing`, `opening` or `scored_on` plays out
/// first, so a press released mid-chomp does not turn it into an `opening` halfway
/// through, and the face never turns under a clip — a transition restarts the clip it
/// lands in, and the engine's `transition_to` restarts one entered afresh.
pub(crate) fn drive_tong(
    world: &mut World,
    tong: EntityId,
    control: &mut TongControl,
    jaw: Jaw,
    asked_facing: Option<Facing>,
) {
    let Some(state) = world
        .get::<ClipStateMachine>(tong)
        .map(|machine| machine.state().to_string())
    else {
        return;
    };
    let Some((clip, _)) = Facing::split(&state) else { return };
    let resting = match clip {
        TONG_OPEN => Jaw::Open,
        TONG_CLOSED => Jaw::Closed,
        // Mid-motion, and not this frame's to interrupt.
        _ => return,
    };

    let facing = asked_facing.unwrap_or(control.facing);
    let target = match resting {
        Jaw::Open if jaw == Jaw::Closed => tong_state(TONG_CLOSING, facing),
        Jaw::Closed if jaw == Jaw::Open => tong_state(TONG_OPENING, facing),
        // The same jaw, in the facing the stick now asks for.
        resting => tong_state(resting.clip(), facing),
    };

    control.jaw = jaw;
    control.facing = facing;
    if target != state {
        set_clip_state(world, tong, &target);
    }
}

/// Dress a tong's collider in the pose of the frame it is drawing.
///
/// The write is skipped when the shape already is the wanted one: a pose a clip holds
/// over several frames — the whole of `closed`, both frames of `open` — is one
/// collider, and a rebuild is spent only where the drawn jaw actually changed.
pub(crate) fn apply_tong_collider(world: &mut World, tong: EntityId) {
    let Some((clip, frame)) = world.get::<SpriteAnimation>(tong).and_then(|animation| {
        Some((animation.current_clip.clone()?, animation.current_frame))
    }) else {
        return;
    };
    let Some((clip, facing)) = Facing::split(&clip) else { return };
    let Some(&pose) = clip_poses(clip).get(frame) else { return };
    let wanted = tong_pose_collider(pose, facing);

    if let Some(collider) = world.get_mut::<Collider>(tong) {
        if collider.shape != wanted {
            collider.shape = wanted;
        }
    }
}

#[cfg(test)]
mod tests;
