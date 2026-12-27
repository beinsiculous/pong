//! The tong's jaw, as the art draws it: the five poses his frames hold, the two arm
//! capsules each open pose hangs from the one hinge, and the flat body the closed jaw
//! is. `gameplay::jaws` is what works these frame by frame.
//!
//! The numbers are the game's, and the modelled tong is baked to them: the tests
//! measure his sheet against every one. Tips point up here, and the body's own
//! rotation turns the whole shape.

use engine_core::prelude::*;
use crate::constants::*;
use crate::types::{
    Jaw, TONG_CLOSED, TONG_CLOSING, TONG_OPEN, TONG_OPENING, TONG_SCORED_ON,
};

/// Where a tong's two arms meet: the hinge both arms run into, on the cell's mirror
/// axis. World units from the cell's centre, Y up, like every number below.
pub(crate) const TONG_HINGE: Vec2 = Vec2::new(0.0, -33.5);

/// Half the arm's thickness at mid-length: the arms are drawn seven pixels thick
/// between the hinge and the tip pads.
pub(crate) const TONG_ARM_RADIUS: f32 = 3.5;

/// The drawn width of a tip pad: eleven pixels across, in every one of the five poses,
/// so the jaw's mouth is the whole of what opens and shuts. It is also the pad's cap
/// radius: the pad is drawn as a box with a semicircular top of this radius.
pub(crate) const TONG_PAD_HALF_WIDTH: f32 = 5.5;

/// The height every pose holds its tips at: where the arm meets its pad.
pub(crate) const TONG_TIP_Y: f32 = 27.5;

/// The pad's straight run, hinge end to tip end: a capsule of the pad's half-width
/// between these two runs from 21 up to 39, level with the closed tong's own top.
pub(crate) const TONG_PAD_INNER_Y: f32 = 26.5;
pub(crate) const TONG_PAD_OUTER_Y: f32 = 33.5;

/// A pose's gripping tips, for a tong whose tips point up: half its mouth plus half a
/// pad out from the axis, both sides of it.
const fn tong_tips(mouth_gap: f32) -> Vec2 {
    Vec2::new(mouth_gap / 2.0 + TONG_PAD_HALF_WIDTH, TONG_TIP_Y)
}

/// The faces a pose's two tip pads present to each other, pad to pad: how far open the
/// jaw is, and the whole of what closes on the way to `Closed`. Every one of them is
/// narrower than the meatball, so no closing jaw can take a ball in — the bite is a
/// tip deflection. The arm capsules come a little closer still, their inner faces
/// 28 px apart when `Open`, and that is under the ball too.
pub(crate) const TONG_MOUTH_GAP: f32 = 24.0;
const TONG_MOUTH_GAP_WIDE: f32 = 18.0;
const TONG_MOUTH_GAP_NARROW: f32 = 10.0;
const TONG_MOUTH_GAP_TWITCH: f32 = 4.0;

/// Where each pose's gripping tips stand. The closed jaw's is not here: it is one flat
/// body rather than two arms, and it keeps the capsule the tong has always had.
pub(crate) const TONG_TIP_OPEN: Vec2 = tong_tips(TONG_MOUTH_GAP);
pub(crate) const TONG_TIP_WIDE: Vec2 = tong_tips(TONG_MOUTH_GAP_WIDE);
pub(crate) const TONG_TIP_NARROW: Vec2 = tong_tips(TONG_MOUTH_GAP_NARROW);
pub(crate) const TONG_TIP_TWITCH: Vec2 = tong_tips(TONG_MOUTH_GAP_TWITCH);

/// One of the five jaw poses the tong's frames draw; `clip_poses` says which pose a
/// given frame draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum JawPose {
    Open,
    Wide,
    Narrow,
    Twitch,
    Closed,
}

impl JawPose {
    /// Where this pose's gripping tips are, for a tong whose tips point up. `None`
    /// for the closed jaw, which is one flat body rather than two arms.
    pub(crate) fn tips(self) -> Option<Vec2> {
        match self {
            JawPose::Open => Some(TONG_TIP_OPEN),
            JawPose::Wide => Some(TONG_TIP_WIDE),
            JawPose::Narrow => Some(TONG_TIP_NARROW),
            JawPose::Twitch => Some(TONG_TIP_TWITCH),
            JawPose::Closed => None,
        }
    }
}

/// The poses a clip draws, one per frame, indexed by the animation's
/// **clip-relative** `current_frame` — a position within the clip, never a sheet cell
/// index, so every heading reads the same table.
///
/// A name outside the five yields nothing, and the collider is then left as it is: a
/// clip the game has no poses for is a sheet the game has not been told about, and
/// holding the jaw's last outline beats inventing one.
pub(crate) fn clip_poses(clip: &str) -> &'static [JawPose] {
    match clip {
        TONG_OPEN => &[JawPose::Open; 8],
        TONG_CLOSING => &[JawPose::Wide, JawPose::Narrow, JawPose::Twitch, JawPose::Closed],
        TONG_CLOSED => &[JawPose::Closed; 4],
        TONG_OPENING => &[JawPose::Twitch, JawPose::Narrow, JawPose::Wide, JawPose::Open],
        TONG_SCORED_ON => &[JawPose::Twitch, JawPose::Narrow, JawPose::Twitch, JawPose::Narrow],
        _ => &[],
    }
}

/// How far a stick is pushed toward the field before it asks a tong's jaw to move: a
/// stick leaning inside this band leaves the intent where it was, which is what makes
/// the jaw stick rather than chatter.
pub(crate) const JAW_AXIS_DEAD_ZONE: f32 = 0.5;

/// The collider a tong draws at `pose`: for the four open poses, one capsule per arm
/// from the hinge to its tip and one per pad standing on that tip — the pad is the
/// whole of what a ball meets at the jaw's end, and an arm's chord alone stops a
/// pad's dome short — and the closed tong's own flat capsule when the jaw is shut.
///
/// A capsule from the hinge to a tip is a chord across a drawn arm, not a trace of
/// it — the arms bow outward from that line — so the outline is at its loosest at
/// mid-length and exact at both ends. It is one shape for a jaw that moves every
/// frame, and it is what the F1 overlay is read against.
pub(crate) fn tong_pose_collider(pose: JawPose) -> ColliderShape {
    let Some(tips) = pose.tips() else { return tong_collider() };
    let mut parts = Vec::with_capacity(4);
    for mirror in [1.0, -1.0] {
        let tip = Vec2::new(mirror * tips.x, tips.y);
        parts.push(ColliderShape::capsule(TONG_HINGE, tip, TONG_ARM_RADIUS));
        parts.push(ColliderShape::capsule(
            Vec2::new(tip.x, TONG_PAD_INNER_Y),
            Vec2::new(tip.x, TONG_PAD_OUTER_Y),
            TONG_PAD_HALF_WIDTH,
        ));
    }
    ColliderShape::compound(parts)
}

/// The collider a jaw resting in this position wears: what a tong is born with, and
/// what a match start lays it back to.
pub(crate) fn jaw_collider(jaw: Jaw) -> ColliderShape {
    let pose = match jaw {
        Jaw::Open => JawPose::Open,
        Jaw::Closed => JawPose::Closed,
    };
    tong_pose_collider(pose)
}

/// The tong's collider at rest: the closed tong's measured box as a vertical capsule,
/// 22 wide and 78 tall. Its rounded caps give an edge hit a real angle, and its
/// footprint is the art's own.
///
/// The engine's `capsule_y` takes the **total** height and the cap radius — it derives
/// the straight segment itself — so this is the whole 78 px tong with 11 px caps, not
/// rapier's half-height form, which would build a capsule a third as tall.
pub(crate) fn tong_collider() -> ColliderShape {
    ColliderShape::capsule_y(PADDLE_H, PADDLE_W / 2.0)
}

/// The candy tong's sheet without its texture: the real clips over the real grid.
#[cfg(test)]
pub(crate) fn test_sheet() -> SpriteSheet {
    use engine_core::assets::sprite_sheet::prepare_sheet;
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let sheet = prepare_sheet(&base, TONG_LEFT.path).expect("the candy tong is synced").sheet;
    SpriteSheet { texture: TextureHandle { id: 1 }, grid: sheet.grid, clips: sheet.clips, path: TONG_LEFT.path.to_string() }
}

#[cfg(test)]
mod tests;
