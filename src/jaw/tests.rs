//! The jaw's numbers against the modelled sheet, and the shapes built from them.

use super::*;
use crate::heading::Heading;

#[test]
fn the_shut_tong_is_the_whole_measured_tong() {
    // `capsule_y` takes the total height: a 78-tall tong with 11 px caps has a
    // 28 px half-segment. Passing 28 as the height built a capsule 28 tall.
    let ColliderShape::CapsuleY { half_height, radius } = tong_pose_collider(JawPose::Closed) else {
        panic!("a shut tong is a vertical capsule");
    };
    assert_eq!((half_height, radius), (28.0, PADDLE_W / 2.0));
    assert_eq!(2.0 * half_height + 2.0 * radius, PADDLE_H, "the capsule spans the tong");
    assert_eq!(jaw_collider(Jaw::Closed), tong_collider());
    assert_eq!(jaw_collider(Jaw::Open), tong_pose_collider(JawPose::Open));
}

/// The segments a collider is made of, as `(start, end, radius)`: an open jaw's
/// are arm, pad, arm, pad.
fn parts_of(shape: &ColliderShape) -> Vec<(Vec2, Vec2, f32)> {
    let ColliderShape::Compound(parts) = shape else { panic!("an open jaw is a compound of arms, not {shape:?}") };
    parts
        .iter()
        .map(|part| match part {
            ColliderShape::Capsule { a, b, radius } => (*a, *b, *radius),
            other => panic!("a jaw's arm is a capsule, not {other:?}"),
        })
        .collect()
}

#[test]
fn a_pose_is_two_arms_hanging_from_one_hinge_each_wearing_a_pad() {
    for pose in [JawPose::Open, JawPose::Wide, JawPose::Narrow, JawPose::Twitch] {
        let parts = parts_of(&tong_pose_collider(pose));
        let [(hinge, tip, arm), (inner, outer, pad), (other_hinge, other_tip, _), (other_inner, _, _)] = parts[..] else {
            panic!("{pose:?} is two arms and two pads");
        };
        assert_eq!((hinge, other_hinge), (TONG_HINGE, TONG_HINGE));
        assert_eq!((arm, pad), (TONG_ARM_RADIUS, TONG_PAD_HALF_WIDTH));
        assert_eq!(other_tip, Vec2::new(-tip.x, tip.y), "{pose:?}: the jaw opens as far to each side");
        assert_eq!((inner.x, outer.x, other_inner.x), (tip.x, tip.x, other_tip.x), "{pose:?}: a pad stands on its arm's tip");
        assert!(outer.y > inner.y, "{pose:?}: and runs outward");
    }
}

/// The opaque box of one cell of the candy sheet, as `(left, top, right, bottom)` in cell pixels.
fn drawn_box(image: &image::RgbaImage, columns: u32, cell: u32) -> [f32; 4] {
    let [width, height] = [TONG_CELL.x as u32, TONG_CELL.y as u32];
    let (left, top) = (cell % columns * width, cell / columns * height);
    let mut found = [f32::MAX, f32::MAX, 0.0_f32, 0.0_f32];
    for y in 0..height {
        for x in 0..width {
            if image.get_pixel(left + x, top + y)[3] > 0 {
                let (x, y) = (x as f32, y as f32);
                found = [found[0].min(x), found[1].min(y), found[2].max(x + 1.0), found[3].max(y + 1.0)];
            }
        }
    }
    found
}

#[test]
fn every_frame_of_every_clip_draws_the_pose_its_collider_wears() {
    let sheet = test_sheet();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(TONG_LEFT.path);
    let image = image::open(path).expect("the candy tong is synced").to_rgba8();
    for (clip, frames) in Heading::nearest(0.0).clips(&sheet) {
        let poses = clip_poses(&clip);
        assert_eq!(poses.len(), frames.frame_indices.len(), "{clip}: a pose for each frame, and no more");
        for (&pose, &cell) in poses.iter().zip(&frames.frame_indices) {
            let half_width = pose.tips().map_or(PADDLE_W / 2.0, |tips| tips.x + TONG_PAD_HALF_WIDTH);
            let middle = TONG_CELL / 2.0;
            let [left, top, right, bottom] = drawn_box(&image, sheet.grid.cols, cell);
            assert_eq!([top, bottom], [middle.y - PADDLE_H / 2.0, middle.y + PADDLE_H / 2.0], "{clip}, cell {cell}");
            // He bulges by a pixel each side as he strains to keep shut.
            for (drawn, expected) in [(middle.x - left, half_width), (right - middle.x, half_width)] {
                assert!((expected..=expected + 1.0).contains(&drawn), "{clip}, {pose:?}, cell {cell}: {drawn} for {expected}");
            }
        }
    }
    assert!(clip_poses("no_such_clip").is_empty(), "an unknown clip draws no pose");
}

#[test]
fn every_heading_holds_the_same_clips() {
    let sheet = test_sheet();
    let upright = Heading::nearest(0.0).clips(&sheet);
    for step in 1..=16 {
        let turned = Heading::nearest(step as f32 / 16.0 * std::f32::consts::PI).clips(&sheet);
        assert_eq!(turned.len(), 5);
        for ((name, clip), (other_name, other)) in upright.iter().zip(&turned) {
            assert_eq!((name, clip.fps, clip.looping, clip.frame_indices.len()), (other_name, other.fps, other.looping, other.frame_indices.len()));
            assert!(clip.frame_indices.iter().all(|cell| !other.frame_indices.contains(cell)), "{name} is drawn anew at step {step}");
        }
    }
}

#[test]
fn the_mouth_is_narrower_than_the_patty() {
    // The bite is a tip deflection, never a catch: the pad capsules' inner faces
    // are the drawn mouth, and it leaves no room for a patty, so no closing jaw can
    // take one in.
    let parts = parts_of(&tong_pose_collider(JawPose::Open));
    let mouth = (parts[1].0.x - parts[3].0.x).abs() - 2.0 * parts[1].2;
    assert_eq!(mouth, TONG_MOUTH_GAP, "the collider's mouth is the drawn mouth");
    assert!(mouth < BALL_RADIUS * 2.0);
}
