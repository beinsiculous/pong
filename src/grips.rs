//! Shared by Tong and The Food Pyramid. The working set's check-tong-jaw-sync.sh
//! compares this file in both games. Each game supplies its paths, turn and save key.
use crate::{
    constants::{
        CANDY_BERRY, CANDY_MUSTARD, ICE_BERRY, ICE_MUSTARD, PREVIEW_TURN, TONG_LEFT, TONG_RIGHT,
    },
    types::*,
};
use engine_core::{
    players::{Roster, Seat},
    players_menu::{wear, Choice, Preview, SheetLook, Wardrobe},
    prelude::*,
};

const MUSTARD: Choice = Choice::new("mustard", "players.gear.mustard", "Mustard bow");
const BERRY: Choice = Choice::new("berry", "players.gear.berry", "Berry bow");

const fn tied(path: &'static str) -> SheetSpec {
    SheetSpec { path, ..TONG_LEFT }
}

const GRIPS: [SheetLook; 2] = [
    SheetLook {
        choice: Choice::new("candy", "players.look.candy", "Candy stripes"),
        bare: TONG_LEFT,
        gear: &[(MUSTARD, tied(CANDY_MUSTARD)), (BERRY, tied(CANDY_BERRY))],
    },
    SheetLook {
        choice: Choice::new("ice", "players.look.ice", "Ice checks"),
        bare: TONG_RIGHT,
        gear: &[(MUSTARD, tied(ICE_MUSTARD)), (BERRY, tied(ICE_BERRY))],
    },
];

const POSES: [Choice; 5] = [
    Choice::new(TONG_OPEN, "players.pose.open", "Open"),
    Choice::new(TONG_CLOSING, "players.pose.closing", "Snap"),
    Choice::new(TONG_CLOSED, "players.pose.closed", "Grip"),
    Choice::new(TONG_OPENING, "players.pose.opening", "Release"),
    Choice::new(TONG_SCORED_ON, "players.pose.reaction", "Scored on"),
];

#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn optional_asset(path: &str) -> bool {
    SheetLook::optional_asset(&GRIPS, path)
}

pub(crate) fn load(
    ctx: &mut GameContext,
    reference: &SpriteSheet,
    slug: &'static str,
) -> Wardrobe<SpriteSheet> {
    let roster = if cfg!(any(test, feature = "editor")) || !ctx.settings.has_game_slot() {
        Roster::default()
    } else {
        Roster::for_game(slug)
    };
    load_for_roster(ctx, reference, roster)
}

pub(crate) fn load_for_roster(
    ctx: &mut GameContext,
    reference: &SpriteSheet,
    roster: Roster,
) -> Wardrobe<SpriteSheet> {
    Wardrobe::load_sheets(roster, ctx.assets, reference, &GRIPS, &POSES)
        .expect("the required candy grip and its jaw poses")
        .with_guest_base(Seat::Two, GRIPS[1].choice)
}

/// Keep the next spawn and the current jaw in sync without restarting its clip.
pub(crate) fn fit(
    world: &mut World,
    players: &Wardrobe<SpriteSheet>,
    sheets: &mut Sheets,
    paddles: [Option<EntityId>; 2],
) {
    let grips = [&mut sheets.tong_left, &mut sheets.tong_right];
    for (index, (paddle, grip)) in paddles.into_iter().zip(grips).enumerate() {
        grip.clone_from(players.equipped(index));
        if let Some(sprite) = paddle.and_then(|entity| world.get_mut::<Sprite>(entity)) {
            wear(sprite, grip);
        }
    }
}

pub(crate) fn preview(ui: &mut UIContext, preview: Preview<'_>, sheet: &SpriteSheet) {
    let facing = match preview.seat {
        Seat::One => Facing::Up,
        Seat::Two => Facing::Down,
    };
    let clip = tong_state(preview.pose.id, facing);
    preview.draw_rotated(ui, sheet, &clip, TONG_LEFT.cell, PREVIEW_TURN);
}

#[test]
fn each_grip_tracks_both_jaws_and_the_web_requires_the_default_and_match_art() {
    use engine_core::players_menu::matching_sheet;
    let mut assets = AssetManager::headless(Default::default());
    assets.set_base_path(concat!(env!("CARGO_MANIFEST_DIR"), "/assets"));
    let reference = crate::load_sheet(&mut assets, &TONG_LEFT);
    assert!(!optional_asset(TONG_LEFT.path));
    assert!(!optional_asset(crate::constants::COURT_TILE.path));
    for grip in GRIPS {
        for spec in std::iter::once(&grip.bare).chain(grip.gear.iter().map(|(_, sheet)| sheet)) {
            assert_eq!(optional_asset(spec.path), spec.path != TONG_LEFT.path);
            if let Some(name) = spec.path.strip_suffix(".png") {
                assert_eq!(
                    optional_asset(&format!("{name}.sheet.ron")),
                    spec.path != TONG_LEFT.path
                );
            }
            let candidate = crate::load_sheet(&mut assets, spec);
            assert!(matching_sheet(&assets, &reference, &candidate));
            assert_eq!(spec.sprite_offset(), Vec2::ZERO);
            for pose in POSES {
                for facing in [Facing::Up, Facing::Down] {
                    let state = tong_state(pose.id, facing);
                    assert!(
                        candidate
                            .clips
                            .iter()
                            .any(|(key, clip)| key == &state && !clip.frame_indices.is_empty()),
                        "{} {state}",
                        spec.path
                    );
                }
            }
        }
    }
}
