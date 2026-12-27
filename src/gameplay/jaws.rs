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
            self.tongs.get_mut(side).jaw = rest;
            lay_tong_jaw(world, tong, rest);
        }
    }
}

/// Work one tong's machine for the frame, toward the jaw it is now asked for.
///
/// It moves only from a resting jaw. A `closing`, `opening` or `scored_on` plays out
/// first, so a press released mid-chomp does not turn it into an `opening` halfway
/// through.
pub(crate) fn drive_tong(world: &mut World, tong: EntityId, control: &mut TongControl, jaw: Jaw) {
    let Some(machine) = world.get_mut::<ClipStateMachine>(tong) else { return };
    let clip = match (machine.state(), jaw) {
        (TONG_OPEN, Jaw::Closed) => Some(TONG_CLOSING),
        (TONG_CLOSED, Jaw::Open) => Some(TONG_OPENING),
        (TONG_OPEN | TONG_CLOSED, _) => None,
        // Mid-motion, and not this frame's to interrupt.
        _ => return,
    };
    control.jaw = jaw;
    if let Some(clip) = clip {
        set_clip_state(world, tong, clip);
    }
}

/// Dress a tong's collider in the pose of the frame it is drawing.
///
/// The write is skipped when the shape already is the wanted one: a pose a clip holds
/// over several frames — the whole of `closed`, the whole of `open` — is one
/// collider, and a rebuild is spent only where the drawn jaw actually changed.
pub(crate) fn apply_tong_collider(world: &mut World, tong: EntityId) {
    let Some((clip, frame)) = world.get::<SpriteAnimation>(tong).and_then(|animation| {
        Some((animation.current_clip.clone()?, animation.current_frame))
    }) else {
        return;
    };
    let Some(&pose) = clip_poses(&clip).get(frame) else { return };
    let wanted = tong_pose_collider(pose);

    if let Some(collider) = world.get_mut::<Collider>(tong) {
        if collider.shape != wanted {
            collider.shape = wanted;
        }
    }
}

#[cfg(test)]
mod tests;
