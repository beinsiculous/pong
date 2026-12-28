//! The tongs' looks: what the Players menu offers, and the sheets behind it.
//!
//! A look is a bare tong and one piece of gear laid over him. A tong is 20 MB on the graphics card,
//! and gear is a tenth of that. The menu deals in [`Look`]s, and [`GripSheets`] holds only the
//! sheets of those on screen.

use std::cell::RefCell;
use std::path::Path;

use crate::{
    constants::{TONG_CELL, TONG_LEFT, TONG_RIGHT},
    heading::Heading,
    types::*,
};
use engine_core::{
    assets::sprite_sheet::prepare_sheet,
    players::{Roster, Seat},
    players_menu::{draw_dressed_cell, matching_sheet, Base, Choice, GearRules, ListedGear, ListedLayer, ListedLook, Preview, Wardrobe, WardrobeListing},
    prelude::*,
};

/// A sheet of one piece of gear, with the same frames as a tong's in cells of its own. `cell` and
/// `ahead` are the bake's (`GEAR_CELL` and its fellows in deion_assets' `sculpt_tong.py`).
#[derive(Debug, PartialEq)]
pub(crate) struct Gear {
    pub(crate) path: &'static str,
    /// The side of its square cell.
    cell: f32,
    /// How far from his middle towards his tips the cell is centred, whichever way he points.
    ahead: f32,
}

impl Gear {
    /// Tied on the outside of his bend.
    const fn tied(path: &'static str) -> Self {
        Self { path, cell: 36.0, ahead: -46.0 }
    }

    /// Worn on both arms, under the eyes.
    const fn on_the_arms(path: &'static str) -> Self {
        Self { path, cell: 48.0, ahead: 17.0 }
    }

    /// How far from his middle the cell is centred at this heading, up being positive.
    fn offset(&self, heading: Heading) -> Vec2 {
        (heading.baked_aim() * self.ahead).round()
    }

    fn listed(&self, heading: Heading) -> ListedLayer {
        let offset = self.offset(heading) * Vec2::new(1.0, -1.0);
        let corner = (TONG_CELL - Vec2::splat(self.cell)) / 2.0 + offset;
        ListedLayer { sheet: self.path.to_owned(), corner: [corner.x as u32, corner.y as u32], dyes: Vec::new() }
    }

    /// The gear as it lies on a tong drawn at this heading.
    pub(crate) fn worn(&self, sheet: &SpriteSheet, tong: &SpriteSheet, heading: Heading) -> WornSprite {
        WornSprite::new(sheet.texture.id, sheet.grid, Vec2::splat(self.cell), tong.grid, TONG_CELL, self.offset(heading))
    }
}

const MUSTARD: Gear = Gear::tied("sprites/ai_tong_mustard_3d.png");
const BERRY: Gear = Gear::tied("sprites/ai_tong_berry_3d.png");
const KEY: Gear = Gear::tied("sprites/ai_tong_key_3d.png");
const BELL: Gear = Gear::tied("sprites/ai_tong_bell_3d.png");
const CANDY_BANDANA: Gear = Gear::tied("sprites/ai_tong_bandana_candy_3d.png");
const ICE_BANDANA: Gear = Gear::tied("sprites/ai_tong_bandana_ice_3d.png");
const CANDY_SWEATBANDS: Gear = Gear::on_the_arms("sprites/ai_tong_sweatbands_candy_3d.png");
const ICE_SWEATBANDS: Gear = Gear::on_the_arms("sprites/ai_tong_sweatbands_ice_3d.png");

/// A tong and what he wears.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Look {
    pub(crate) tong: &'static str,
    pub(crate) gear: Option<&'static Gear>,
}

impl Look {
    pub(crate) const CANDY: Self = Self { tong: TONG_LEFT.path, gear: None };
    pub(crate) const ICE: Self = Self { tong: TONG_RIGHT.path, gear: None };

    fn paths(self) -> impl Iterator<Item = &'static str> {
        std::iter::once(self.tong).chain(self.gear.map(|gear| gear.path))
    }
}

struct Grip {
    choice: Choice,
    bare: Look,
    /// The pieces dyed to match him.
    bandana: &'static Gear,
    sweatbands: &'static Gear,
}

const GRIPS: [Grip; 2] = [
    Grip { choice: Choice::new("candy", "players.look.candy", "Candy stripes"), bare: Look::CANDY, bandana: &CANDY_BANDANA, sweatbands: &CANDY_SWEATBANDS },
    Grip { choice: Choice::new("ice", "players.look.ice", "Ice checks"), bare: Look::ICE, bandana: &ICE_BANDANA, sweatbands: &ICE_SWEATBANDS },
];

impl Grip {
    fn gear(&self) -> [(Choice, &'static Gear); 6] {
        [
            (Choice::new("mustard", "players.gear.mustard", "Mustard bow"), &MUSTARD),
            (Choice::new("berry", "players.gear.berry", "Berry bow"), &BERRY),
            (Choice::new("bandana", "players.gear.bandana", "Bandana"), self.bandana),
            (Choice::new("key", "players.gear.key", "Wind-up key"), &KEY),
            (Choice::new("bell", "players.gear.bell", "Bell"), &BELL),
            (Choice::new("sweatbands", "players.gear.sweatbands", "Sweatbands"), self.sweatbands),
        ]
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    fn looks(&self) -> impl Iterator<Item = Look> {
        let bare = self.bare;
        std::iter::once(bare).chain(self.gear().map(|(_, gear)| Look { gear: Some(gear), ..bare }))
    }
}

/// Every tong and piece, pictured with his tips up and to the right: on a slant even the gear that
/// hangs outside his bend stays within his cell.
pub(crate) fn listing() -> WardrobeListing {
    let heading = Heading::nearest(std::f32::consts::FRAC_PI_4);
    let looks = GRIPS.iter().map(|grip| ListedLook {
        choice: grip.choice,
        sheet: grip.bare.tong.to_owned(),
        bare: None,
        usual: Vec::new(),
        gear: grip.gear().map(|(choice, gear)| (choice, ListedGear::Layer(gear.listed(heading)))).to_vec(),
    });
    WardrobeListing { looks: looks.collect(), cells: WardrobeListing::one_cell(&heading.clip_name(TONG_OPEN)), rules: GearRules::default() }
}

/// The menu's own pose: he turns on the spot, which shows the gear from every side.
const POSE_TURN: &str = "turn";
const TURN_SECONDS: f32 = 4.0;
/// What the menu may hang over its panel, both sides together, in UI points.
const CELL_RIM: f32 = 12.0;

const POSES: [Choice; 6] = [
    Choice::new(TONG_OPEN, "players.pose.open", "Open"),
    Choice::new(TONG_CLOSING, "players.pose.closing", "Snap"),
    Choice::new(TONG_CLOSED, "players.pose.closed", "Grip"),
    Choice::new(TONG_OPENING, "players.pose.opening", "Release"),
    Choice::new(TONG_SCORED_ON, "players.pose.reaction", "Scored on"),
    Choice::new(POSE_TURN, "players.pose.turn", "Turn"),
];

#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn optional_asset(path: &str) -> bool {
    let sheet = path.replace(".sheet.ron", ".png");
    sheet != TONG_LEFT.path && GRIPS.iter().flat_map(Grip::looks).flat_map(Look::paths).any(|optional| optional == sheet)
}

/// The sheets held on the graphics card: the candy tong always, since every other tong falls back
/// on him, and whatever else was last asked for.
pub(crate) struct GripSheets {
    candy: SpriteSheet,
    others: Vec<SpriteSheet>,
    /// Sheets that would not load, which are not tried again: they are asked for every frame.
    refused: Vec<&'static str>,
    /// What the player screens asked to show since the last frame. A look is loaded a frame after
    /// it is asked for.
    asked: RefCell<Vec<Look>>,
}

impl Default for GripSheets {
    fn default() -> Self {
        Self::new(SpriteSheet::placeholder())
    }
}

impl GripSheets {
    pub(crate) fn new(candy: SpriteSheet) -> Self {
        Self { candy, others: Vec::new(), refused: Vec::new(), asked: RefCell::default() }
    }

    fn find(&self, path: &str) -> Option<&SpriteSheet> {
        std::iter::once(&self.candy).chain(&self.others).find(|sheet| sheet.path == path)
    }

    /// The tong at `path`, or the candy tong when it is not held.
    pub(crate) fn sheet(&self, path: &str) -> &SpriteSheet {
        self.find(path).unwrap_or(&self.candy)
    }

    /// What a look wears at this heading: nothing, when its sheet is not held, or when his own is not
    /// and the candy tong stands in, whom it may not match.
    pub(crate) fn worn(&self, look: Look, heading: Heading) -> Option<WornSprite> {
        let gear = look.gear.filter(|_| self.find(look.tong).is_some())?;
        Some(gear.worn(self.find(gear.path)?, &self.candy, heading))
    }

    /// Load a tong unless he is already held. One that will not load is left out.
    pub(crate) fn load(&mut self, assets: &mut AssetManager, path: &'static str) {
        self.admit(assets, path, matching_sheet);
    }

    fn admit(&mut self, assets: &mut AssetManager, path: &'static str, fits: impl Fn(&AssetManager, &SpriteSheet, &SpriteSheet) -> bool) {
        if self.find(path).is_some() || self.refused.contains(&path) {
            return;
        }
        match assets.load_sprite_sheet(path) {
            Ok(sheet) if fits(assets, &self.candy, &sheet) => return self.others.push(sheet),
            Ok(sheet) => {
                assets.unload_texture(sheet.texture);
                log::warn!("tong: {path} is not laid out like the candy tong");
            }
            Err(error) => log::warn!("tong: {path} did not load: {error}"),
        }
        self.refused.push(path);
    }

    /// Hold these looks, and those the open player screen shows, and let every other go.
    fn hold(&mut self, assets: &mut AssetManager, wanted: impl IntoIterator<Item = Look>) {
        let mut wanted: Vec<_> = wanted.into_iter().collect();
        let asked = self.asked.take();
        self.others.retain(|sheet| {
            let is_wanted = wanted.iter().chain(&asked).any(|look| look.paths().any(|path| path == sheet.path));
            if !is_wanted {
                assets.unload_texture(sheet.texture);
            }
            is_wanted
        });
        // A screen of outfits asks for seven at once. One is loaded a frame, so none of them stalls.
        let is_settled = |look: &&Look| look.paths().all(|path| self.find(path).is_some() || self.refused.contains(&path));
        wanted.extend(asked.iter().find(|look| !is_settled(look)));
        for look in wanted {
            self.load(assets, look.tong);
            if let Some(gear) = look.gear {
                // Smaller cells, in the same order.
                self.admit(assets, gear.path, |_, candy, sheet| sheet.clips == candy.clips);
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn held(&self) -> Vec<&str> {
        std::iter::once(&self.candy).chain(&self.others).map(|sheet| sheet.path.as_str()).collect()
    }

    /// The sheet a texture on a tong or his gear is from.
    #[cfg(test)]
    pub(crate) fn path_of(&self, texture: u32) -> &str {
        let worn = std::iter::once(&self.candy).chain(&self.others).find(|sheet| sheet.texture.id == texture);
        &worn.expect("a tong wears a look that is held").path
    }

    pub(crate) fn preview(&self, ui: &mut UIContext, mut preview: Preview<'_>, look: Look) {
        self.asked.borrow_mut().push(look);
        let (pose, heading) = if preview.pose.id == POSE_TURN {
            (TONG_OPEN, there_and_back(preview.seconds, preview.frame_offset))
        } else {
            (preview.pose.id, Heading::nearest(0.0))
        };
        // His cell is a few pixels too wide for the panel at twice its size, and its rim is empty.
        preview.bounds = Rect::centered(preview.bounds.center(), preview.bounds.size() + Vec2::splat(CELL_RIM));
        preview.draw_dressed(ui, self.sheet(look.tong), self.worn(look, heading).as_ref(), &heading.clip_name(pose), TONG_CELL);
    }

    /// A look at half its size over `bounds`, lying down with its tips to the right, or to the left mirrored.
    pub(crate) fn portrait(&self, ui: &mut UIContext, bounds: Rect, look: Look, is_mirrored: bool) {
        let heading = Heading::nearest(std::f32::consts::FRAC_PI_2);
        let sheet = self.sheet(look.tong);
        let clip = heading.clip_name(TONG_OPEN);
        let Some(&cell) = sheet.clips.iter().find(|(name, _)| *name == clip).and_then(|(_, clip)| clip.frame_indices.first()) else { return };
        draw_dressed_cell(ui, bounds, sheet, self.worn(look, heading).as_ref(), cell, is_mirrored);
    }
}

/// Tips up round to tips down and back, a heading at a time under manual steps.
fn there_and_back(seconds: f32, steps: i32) -> Heading {
    let turns = seconds / TURN_SECONDS + steps as f32 / 32.0;
    Heading::nearest((1.0 - (turns.rem_euclid(1.0) * 2.0 - 1.0).abs()) * std::f32::consts::PI)
}

pub(crate) fn load(ctx: &mut GameContext, candy: &SpriteSheet, slug: &'static str) -> Wardrobe<Look> {
    let roster = if cfg!(any(test, feature = "editor")) || !ctx.settings.has_game_slot() {
        Roster::default()
    } else {
        Roster::for_player_profiles(slug)
    };
    load_for_roster(ctx, candy, roster)
}

/// Offer every look whose sheets are there and hold the candy tong's frames, without loading any.
pub(crate) fn load_for_roster(ctx: &mut GameContext, candy: &SpriteSheet, roster: Roster) -> Wardrobe<Look> {
    let base = Path::new(ctx.assets.base_path()).to_path_buf();
    let filter = prepare_sheet(&base, candy.path.as_str()).map(|found| found.filter).unwrap_or_default();
    let bases = GRIPS.iter().map(|grip| Base {
        choice: grip.choice,
        gear: grip.gear().map(|(choice, _)| choice).to_vec(),
    });
    Wardrobe::load(roster, bases, &POSES, |outfit| {
        let grip = GRIPS.iter().find(|grip| grip.choice.id == outfit.base)?;
        let gear = match &outfit.accessory {
            None => None,
            Some(id) => Some(grip.gear().into_iter().find(|(choice, _)| choice.id == id)?.1),
        };
        let look = Look { gear, ..grip.bare };
        look.paths()
            .all(|path| {
                prepare_sheet(&base, path).is_ok_and(|found| {
                    let is_laid_out_alike = path != look.tong || found.sheet.grid == candy.grid;
                    found.filter == filter && is_laid_out_alike && found.sheet.clips == candy.clips
                })
            })
            .then_some(look)
    })
    .expect("the candy tong is required, and the menu has poses")
    .with_guest_base(Seat::Two, GRIPS[1].choice)
    .with_codes()
}

impl PongGame {
    /// Hold the looks this frame shows and put each on its tong, without touching the clip or the
    /// frame he is on.
    pub(crate) fn dress_tongs(&mut self, ctx: &mut GameContext) {
        let Some(players) = &self.wardrobe else { return };
        let worn = [0, 1].map(|index| *players.equipped(index));
        // While the arena is on, the board's own two tongs wait behind it unseen.
        let wanted = if self.arena.is_playing() { self.arena_looks(ctx.identities).to_vec() } else { worn.to_vec() };
        self.sheets.grips.hold(ctx.assets, wanted);
        self.dress_arena(ctx.world, ctx.identities);
        for (paddle, look) in [self.playfield.left_paddle, self.playfield.right_paddle].into_iter().zip(worn) {
            if let Some(sprite) = paddle.and_then(|entity| ctx.world.get_mut::<Sprite>(entity)) {
                sprite.texture_handle = self.sheets.grips.sheet(look.tong).texture.id;
            }
        }
        self.lay_gear(ctx.world);
    }

    /// Lay each tong's gear on him where he is drawn. It hangs from his bend, so it moves whenever
    /// he is dressed or turns.
    pub(crate) fn lay_gear(&self, world: &mut World) {
        let Some(players) = &self.wardrobe else { return };
        for (index, side) in [Side::Left, Side::Right].into_iter().enumerate() {
            let Some(tong) = self.playfield.paddle(side) else { continue };
            match self.sheets.grips.worn(*players.equipped(index), self.tongs.get(side).turn.heading()) {
                Some(worn) => world.add_component(&tong, worn).ok(),
                None => world.remove_component::<WornSprite>(&tong).ok().map(|_| ()),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assets() -> AssetManager {
        let mut assets = AssetManager::headless(Default::default());
        assets.set_base_path(concat!(env!("CARGO_MANIFEST_DIR"), "/assets"));
        assets
    }

    fn every_look() -> impl Iterator<Item = Look> {
        GRIPS.iter().flat_map(Grip::looks)
    }

    #[test]
    fn every_look_holds_the_candy_tongs_frames_and_only_he_is_required() {
        let mut assets = assets();
        let mut grips = GripSheets::new(crate::load_sheet(&mut assets, &TONG_LEFT));
        assert!(!optional_asset(crate::constants::COURT_TILE.path));
        assert_eq!(every_look().count(), 14);
        grips.hold(&mut assets, every_look());
        assert!(grips.refused.is_empty(), "{:?}", grips.refused);
        assert_eq!(grips.held().len(), 10, "two tongs, and eight pieces of gear between them");
        for sheet in std::iter::once(&grips.candy).chain(&grips.others) {
            for path in [sheet.path.clone(), sheet.path.replace(".png", ".sheet.ron")] {
                assert_eq!(optional_asset(&path), sheet.path != TONG_LEFT.path, "{path}");
            }
        }
        for step in 0..32 {
            let heading = Heading::nearest(step as f32 / 32.0 * std::f32::consts::TAU);
            assert_eq!(heading.clips(&grips.candy).len(), TONG_CLIPS.len(), "{heading:?}");
        }
    }

    /// The bake and the game each hold the gear's cell and how far along him it goes. Were they to
    /// disagree, gear would float beside him or cover his eyes.
    #[test]
    fn gear_lies_against_the_tong_in_every_frame() {
        let mut assets = assets();
        let mut grips = GripSheets::new(crate::load_sheet(&mut assets, &TONG_LEFT));
        grips.hold(&mut assets, every_look());
        let picture = |path: &str| image::open(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/assets")).join(path)).expect("it is synced").to_rgba8();
        let corner = |cell: u32, columns: u32, size: u32| (cell % columns * size, cell / columns * size);
        let tong = picture(TONG_LEFT.path);
        for look in GRIPS[0].looks().chain([Look { gear: Some(&ICE_BANDANA), ..Look::ICE }, Look { gear: Some(&ICE_SWEATBANDS), ..Look::ICE }]) {
            let Some(gear) = look.gear else { continue };
            let (sheet, art) = (grips.find(gear.path).expect("it is held"), picture(gear.path));
            let size = gear.cell as u32;
            assert_eq!(art.width(), sheet.grid.cols * size, "{}", gear.path);
            for (clip, frames) in &sheet.clips {
                let heading = Heading::nearest(clip[clip.len() - 2..].parse::<f32>().expect("a heading") / 32.0 * std::f32::consts::TAU);
                let place = gear.worn(sheet, &grips.candy, heading).offset * TONG_CELL;
                let left_top = TONG_CELL / 2.0 + Vec2::new(place.x, -place.y) - Vec2::splat(gear.cell / 2.0);
                assert_eq!(left_top, left_top.round());
                for &cell in &frames.frame_indices {
                    let (from, on) = (corner(cell, sheet.grid.cols, size), corner(cell, grips.candy.grid.cols, TONG_CELL.x as u32));
                    let (mut drawn, mut touching, mut over_an_eye) = (0, 0, 0);
                    for (x, y) in (0..size).flat_map(|x| (0..size).map(move |y| (x, y))) {
                        if art.get_pixel(from.0 + x, from.1 + y)[3] == 0 {
                            continue;
                        }
                        drawn += 1;
                        let at = left_top + Vec2::new(x as f32, y as f32);
                        if at.cmpge(Vec2::ZERO).all() && at.cmplt(TONG_CELL).all() && tong.get_pixel(on.0 + at.x as u32, on.1 + at.y as u32)[3] > 0 {
                            touching += 1;
                            let along = (at + 0.5 - TONG_CELL / 2.0).dot(heading.baked_aim() * Vec2::new(1.0, -1.0));
                            over_an_eye += i32::from(along > 27.0);
                        }
                    }
                    assert!(drawn > 40 && touching >= 2 && over_an_eye == 0, "{} {clip}, cell {cell}: {drawn} drawn, {touching} on him, {over_an_eye} on an eye", gear.path);
                }
            }
        }
    }

    #[test]
    fn only_the_looks_asked_for_are_held() {
        let mut assets = assets();
        let mut grips = GripSheets::new(crate::load_sheet(&mut assets, &TONG_LEFT));
        for look in every_look() {
            grips.asked.borrow_mut().push(look);
            grips.hold(&mut assets, [Look::CANDY, Look::ICE]);
            assert!(look.paths().all(|path| grips.find(path).is_some()));
            assert_eq!(grips.worn(look, Heading::nearest(0.0)).is_some(), look.gear.is_some());
            assert!(grips.held().len() <= 3 && assets.texture_count() == grips.held().len(), "{:?}", grips.held());
        }
        grips.hold(&mut assets, [Look::CANDY, Look::CANDY]);
        assert_eq!(grips.held(), [TONG_LEFT.path]);
        assert_eq!(assets.texture_count(), 1);
    }

    #[test]
    fn a_screen_of_outfits_is_loaded_one_a_frame_and_then_shows_them_all() {
        let mut assets = assets();
        let mut grips = GripSheets::new(crate::load_sheet(&mut assets, &TONG_LEFT));
        let looks: Vec<_> = GRIPS[1].looks().collect();
        for frame in 1..=looks.len() {
            grips.asked.borrow_mut().extend(&looks);
            grips.hold(&mut assets, [Look::CANDY, Look::CANDY]);
            assert_eq!(grips.held().len(), frame + 1, "the candy tong, and one more sheet a frame");
        }
        assert!(looks.iter().flat_map(|look| look.paths()).all(|path| grips.find(path).is_some()));
    }

    #[test]
    fn a_sheet_that_will_not_load_is_tried_once_and_he_goes_without() {
        const WRONG: Gear = Gear::tied(crate::constants::MEATBALL.path);
        let mut assets = assets();
        let mut grips = GripSheets::new(crate::load_sheet(&mut assets, &TONG_LEFT));
        // One is not there and the other holds something else.
        let wrong = Look { tong: "sprites/no_such_tong.png", gear: Some(&WRONG) };
        for _ in 0..3 {
            grips.hold(&mut assets, [wrong]);
            assert_eq!((grips.refused.as_slice(), assets.texture_count()), ([wrong.tong, WRONG.path].as_slice(), 1));
        }
        assert_eq!(grips.sheet(wrong.tong).path, TONG_LEFT.path);
        assert_eq!(grips.worn(wrong, Heading::nearest(0.0)), None);
        let misplaced = Look { gear: Some(&ICE_BANDANA), ..wrong };
        grips.hold(&mut assets, [misplaced]);
        assert!(grips.find(ICE_BANDANA.path).is_some());
        assert_eq!(grips.worn(misplaced, Heading::nearest(0.0)), None, "the candy tong in ice cloth");
    }

    #[test]
    fn the_turn_pose_shows_every_heading_and_steps_one_at_a_time() {
        let up = Heading::nearest(0.0);
        assert_eq!(there_and_back(0.0, 0), up);
        assert_eq!(there_and_back(TURN_SECONDS, 0), up);
        for step in 0..=16 {
            assert_eq!(there_and_back(0.0, step).clip_name(TONG_OPEN), format!("open_{step:02}"));
            assert_eq!(there_and_back(0.0, -step), there_and_back(0.0, step));
        }
    }
}
