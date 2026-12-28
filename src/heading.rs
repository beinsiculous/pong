//! Which way a tong is drawn. His body turns and his picture never does: the art is baked at
//! seventeen headings, tips up round to tips down, and the other side is those mirrored.
//!
//! His body and his grip follow the aim at once. Only the picture takes time over a turn, so a
//! quarter turn is a swing and not a jump.

use engine_core::prelude::*;
use std::f32::consts::{PI, TAU};

use crate::constants::TURN_SPEED;
use crate::types::TONG_CLIPS;

/// Headings in a full turn.
const HEADINGS: i32 = 32;
/// Tips straight down: the last one baked.
const LAST_BAKED: i32 = HEADINGS / 2;

/// One of the thirty-two ways he can be drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Heading {
    baked: i32,
    pub(crate) is_mirrored: bool,
}

impl Heading {
    /// The nearest heading to an angle, clockwise from tips up.
    pub(crate) fn nearest(angle: f32) -> Self {
        let heading = ((angle / TAU * HEADINGS as f32).round() as i32).rem_euclid(HEADINGS);
        let is_mirrored = heading > LAST_BAKED;
        Self { baked: if is_mirrored { HEADINGS - heading } else { heading }, is_mirrored }
    }

    /// The sheet's name for `clip` at this heading.
    pub(crate) fn clip_name(self, clip: &str) -> String {
        format!("{clip}_{:02}", self.baked)
    }

    /// The way his tips point in the baked picture, before any mirroring.
    pub(crate) fn baked_aim(self) -> Vec2 {
        let turn = self.baked as f32 / HEADINGS as f32 * TAU;
        Vec2::new(turn.sin(), turn.cos())
    }

    /// The tong's five clips at this heading, under the plain names his clip machine plays.
    pub(crate) fn clips(self, sheet: &SpriteSheet) -> Vec<(String, AnimationClip)> {
        TONG_CLIPS
            .iter()
            .filter_map(|&clip| {
                let baked = self.clip_name(clip);
                let (_, frames) = sheet.clips.iter().find(|(name, _)| *name == baked)?;
                // The sidecar rounds a 75 ms frame to 13.333 a second, which would end a snap a
                // frame of the game late, and the jaw bats only once it is shut. A hair fast
                // instead keeps the sums of a clip's frames from ever coming out late.
                Some((clip.to_string(), AnimationClip { fps: (frames.fps * 3.0).round() / 3.0 + 0.0002, ..frames.clone() }))
            })
            .collect()
    }
}

/// The angle of an aim, clockwise from straight up.
pub(crate) fn angle_of(aim: Vec2) -> f32 {
    aim.x.atan2(aim.y)
}

/// The turn as it is drawn, on its way to the aim.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DrawnTurn {
    angle: f32,
}

impl DrawnTurn {
    pub(crate) fn new(aim: Vec2) -> Self {
        Self { angle: angle_of(aim) }
    }

    /// The heading he is drawn at.
    pub(crate) fn heading(self) -> Heading {
        Heading::nearest(self.angle)
    }

    /// Swing toward `aim` the short way round.
    pub(crate) fn swing(&mut self, aim: Vec2, seconds: f32) {
        let left = (angle_of(aim) - self.angle + PI).rem_euclid(TAU) - PI;
        let step = TURN_SPEED * seconds;
        self.angle += left.clamp(-step, step);
    }

    /// Draw `tong` at this turn, upright whichever way his body lies. Every heading holds the
    /// same frames, so changing it mid-clip carries on from the frame he was on.
    pub(crate) fn draw(self, world: &mut World, tong: EntityId, sheet: &SpriteSheet) {
        let heading = self.heading();
        let body = world.get::<Transform2D>(tong).map_or(0.0, |transform| transform.rotation);
        if let Some(sprite) = world.get_mut::<Sprite>(tong) {
            sprite.rotation = -body;
            sprite.scale.x = if heading.is_mirrored { -1.0 } else { 1.0 };
        }
        if let Some(animation) = world.get_mut::<SpriteAnimation>(tong) {
            let clips = heading.clips(sheet);
            if animation.clips != clips {
                animation.clips = clips;
            }
            // The editor's hot reload would put the sheet's own names back, which no state plays.
            animation.sheet = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_right_side_is_baked_and_the_left_side_mirrors_it() {
        for (aim, clip, is_mirrored) in [
            (Vec2::Y, "open_00", false),
            (Vec2::new(1.0, 1.0), "open_04", false),
            (Vec2::X, "open_08", false),
            (Vec2::NEG_Y, "open_16", false),
            (Vec2::new(-1.0, -1.0), "open_12", true),
            (Vec2::NEG_X, "open_08", true),
            (Vec2::new(-0.01, 1.0), "open_00", false),
        ] {
            let heading = Heading::nearest(angle_of(aim));
            assert_eq!((heading.clip_name("open").as_str(), heading.is_mirrored), (clip, is_mirrored), "{aim}");
        }
    }

    #[test]
    fn a_snap_never_ends_later_than_three_frames_of_a_tenth_of_a_second() {
        let sheet = crate::jaw::test_sheet();
        let frames_to_end = |clip: AnimationClip, rate: f32| {
            let mut animation = SpriteAnimation { clips: vec![("snap".to_string(), clip)], ..Default::default() };
            assert!(animation.play("snap"));
            (1..200).find(|_| {
                animation.update(1.0 / rate);
                !animation.playing
            })
        };
        let drawn = AnimationClip { frame_indices: vec![0, 1, 2], fps: 10.0, looping: false };
        for rate in [30.0, 50.0, 60.0, 75.0, 90.0, 120.0, 144.0, 165.0, 240.0] {
            for heading in [Heading::nearest(0.0), Heading::nearest(2.0)] {
                for (name, clip) in heading.clips(&sheet) {
                    if [crate::types::TONG_CLOSING, crate::types::TONG_OPENING].contains(&name.as_str()) {
                        let (ends, ended) = (frames_to_end(clip, rate).expect("it ends"), frames_to_end(drawn.clone(), rate).expect("it ends"));
                        assert!(ends == ended || ends + 1 == ended, "{name} at {rate} frames a second: {ends}, not {ended}");
                        assert!(ends == ended || ![60.0, 120.0].contains(&rate), "{name} at {rate} frames a second");
                    }
                }
            }
        }
    }

    #[test]
    fn a_turn_takes_the_short_way_and_stops_on_the_aim() {
        let from = Vec2::from_angle(170_f32.to_radians());
        let aim = Vec2::from_angle(-170_f32.to_radians());
        let mut turn = DrawnTurn::new(from);
        turn.swing(aim, 5_f32.to_radians() / TURN_SPEED);
        assert_eq!(Heading::nearest(turn.angle), Heading::nearest(angle_of(Vec2::NEG_X)), "through the left, not round by the right");
        turn.swing(aim, 1.0);
        assert!((turn.angle - angle_of(aim)).rem_euclid(TAU) < 1e-4 || (angle_of(aim) - turn.angle).rem_euclid(TAU) < 1e-4);
    }

    #[test]
    fn a_turn_mid_clip_keeps_the_frame_and_stays_upright_on_a_turned_body() {
        let sheet = crate::jaw::test_sheet();
        let mut turn = DrawnTurn::new(Vec2::Y);
        let mut world = World::new();
        let tong = world
            .spawn()
            .with(Transform2D::from_parts(Vec2::ZERO, 1.25, Vec2::ONE))
            .with(sheet.sprite())
            .with(sheet.animation())
            .with(crate::spawning::tong_machine(crate::types::Jaw::Open))
            .id();
        turn.draw(&mut world, tong, &sheet);
        for _ in 0..4 {
            world.get_mut::<SpriteAnimation>(tong).expect("he moves").update(0.1);
            ClipStateMachineSystem.update(&mut world, 0.1);
        }
        let shown = |world: &World| world.get::<SpriteAnimation>(tong).map(|shown| (shown.current_clip.clone(), shown.current_frame, shown.time_accumulator));
        let before = shown(&world);
        let frame = before.as_ref().map_or(0, |shown| shown.1);
        assert!(frame > 0, "he is part way through");

        turn.swing(Vec2::NEG_X, 1.0);
        turn.draw(&mut world, tong, &sheet);
        assert_eq!(shown(&world), before);
        let sprite = world.get::<Sprite>(tong).expect("he is drawn");
        assert_eq!((sprite.rotation + 1.25, sprite.scale.x), (0.0, -1.0));
        let cell = sheet.clips.iter().find(|(name, _)| name == "open_08").expect("sideways").1.frame_indices[frame];
        let drawn = world.get::<SpriteAnimation>(tong).and_then(|shown| shown.active_clip()).expect("a clip plays");
        assert_eq!(drawn.frame_indices[frame], cell);
    }
}
