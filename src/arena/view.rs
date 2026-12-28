//! The arena on screen: its cast of entities, laid over the court while a match is on, and the
//! cards and panels around it.

use engine_core::prelude::*;

use super::sim::*;
use super::{player, seat_color_vec, ArenaMatch};
use crate::constants::*;
use crate::grips::{GripSheets, Look};
use crate::gameplay::{act_out, drive_tong, settle, PattyMotion};
use crate::spawning::{meatball_machine, spawn_effect, spawn_grill, tong_machine};
use crate::types::*;

const PANEL: Color = Color::new(0.075, 0.06, 0.12, 0.94);
const CREAM: Color = Color::new(1.0, 0.96, 0.82, 1.0);

/// How far behind a tong's middle its badge begins, past the bow or bell tied to the bend.
const BADGE_START: f32 = 64.0;
/// No badge goes further out than the walls: with his back to one, a name matters more than a bow.
const BADGE_LIMIT: f32 = ARENA_HALF + 16.0;
const BADGE_TEXT: f32 = 13.0;
/// Each side column between the window's edge and the court.
const COLUMN_WIDTH: f32 = 92.0;
const CARD_HEIGHT: f32 = 150.0;
const AIM_LENGTH: f32 = 70.0;
/// How far from the middle a grill's art stands: its grate over the part of the court that scores.
const GRILL_DISTANCE: f32 = GRATE_DISTANCE + GOAL_SENSOR_W / 2.0 + GRILL_X - GOAL_SENSOR_X;
/// Where a grill's label sits, over its hood.
const LABEL_DISTANCE: f32 = ARENA_HALF - 7.0;
const RAIL_DEPTH: f32 = 16.0;

/// The entities of one match.
pub(super) struct ArenaCast {
    pub(super) tongs: [EntityId; SEAT_COUNT],
    controls: [TongControl; SEAT_COUNT],
    patties: Vec<EntityId>,
    /// The grill on each side of the court, where one stands.
    pub(super) grills: [Option<EntityId>; SEAT_COUNT],
    rails: [EntityId; SEAT_COUNT],
}

impl ArenaCast {
    pub(super) fn despawn(self, world: &mut World) {
        for entity in self.tongs.into_iter().chain(self.patties).chain(self.grills.into_iter().flatten()).chain(self.rails) {
            world.remove_entity(&entity).ok();
        }
    }

    /// Put each seat's look on its tong, and its gear where the tong is turned to.
    fn dress(&self, world: &mut World, grips: &GripSheets, looks: &[Look; SEAT_COUNT]) {
        for ((tong, control), look) in self.tongs.iter().zip(&self.controls).zip(looks) {
            if let Some(sprite) = world.get_mut::<Sprite>(*tong) {
                sprite.texture_handle = grips.sheet(look.tong).texture.id;
            }
            match grips.worn(*look, control.turn.heading()) {
                Some(worn) => world.add_component(tong, worn).ok(),
                None => world.remove_component::<WornSprite>(tong).ok().map(|_| ()),
            };
        }
    }

    /// Put every entity where the rules say it is, `seconds` after the last time. Any look's
    /// `sheet` serves: they share one layout.
    pub(super) fn follow(&mut self, world: &mut World, rules: &Arena, sheet: &SpriteSheet, seconds: f32) {
        for (seat, tong) in rules.tongs.iter().enumerate() {
            place(world, self.tongs[seat], tong.position);
            let jaw = if tong.is_gripping() { Jaw::Closed } else { Jaw::Open };
            drive_tong(world, self.tongs[seat], &mut self.controls[seat], jaw);
            let turn = &mut self.controls[seat].turn;
            turn.swing(tong.aim, seconds);
            turn.draw(world, self.tongs[seat], sheet);
        }
        for (&entity, patty) in self.patties.iter().zip(&rules.patties) {
            place(world, entity, patty.position);
            let holder = match patty.state {
                PattyState::Serving { .. } => {
                    settle(world, entity);
                    continue;
                }
                PattyState::Loose => None,
                PattyState::Held { seat } => Some(seat),
            };
            act_out(world, entity, PattyMotion { holder, velocity: patty.velocity });
        }
    }
}

fn place(world: &mut World, entity: EntityId, position: Vec2) {
    if let Some(transform) = world.get_mut::<Transform2D>(entity) {
        transform.position = position;
    }
}

fn centered(center: Vec2, size: Vec2) -> Rect {
    Rect::new(center.x - size.x / 2.0, center.y - size.y / 2.0, size.x, size.y)
}

impl PongGame {
    /// What each seat's tong wears: its player's outfit, or the plain tong of its side for the
    /// computer and for anyone who asked for none.
    pub(crate) fn arena_looks(&self, identities: &SeatIdentities) -> [Look; SEAT_COUNT] {
        let identities = self.arena.playing.as_ref().map_or(identities, |playing| PartyResult::shown(&playing.result, identities));
        std::array::from_fn(|seat| {
            let own = self.wardrobe.as_ref().and_then(|wardrobe| wardrobe.worn_by(player(seat), identities));
            own.copied().unwrap_or(if stands_left(seat) { Look::CANDY } else { Look::ICE })
        })
    }

    /// Dress the arena's tongs as they are turned now. Nothing with no match on.
    pub(crate) fn dress_arena(&self, world: &mut World, identities: &SeatIdentities) {
        if let Some(playing) = &self.arena.playing {
            playing.cast.dress(world, &self.sheets.grips, &self.arena_looks(identities));
        }
    }

    pub(super) fn spawn_arena_cast(&self, world: &mut World, rules: &Arena) -> ArenaCast {
        let tongs = std::array::from_fn(|seat| {
            let spec = if stands_left(seat) { &TONG_LEFT } else { &TONG_RIGHT };
            let sheet = self.sheets.grips.sheet(spec.path);
            let machine = tong_machine(Jaw::Open);
            let tong = spawn_effect(world, &format!("Arena Tong {}", seat + 1), spec, sheet, Vec2::ZERO, machine, None);
            if let Some(sprite) = world.get_mut::<Sprite>(tong) {
                sprite.depth = TONG_DEPTH;
            }
            tong
        });
        let patties = (0..rules.patties.len())
            .map(|index| {
                let name = format!("Arena Patty {}", index + 1);
                let sheet = if index == 0 { &self.sheets.meatball } else { &self.sheets.bare_patty };
                let patty = spawn_effect(world, &name, &MEATBALL, sheet, Vec2::ZERO, meatball_machine(), None);
                world.add_component(&patty, PattyMotion::default()).ok();
                patty
            })
            .collect();
        let grills = std::array::from_fn(|side| {
            rules.format.owners(side).next()?;
            // The left grill's hood is on its left and the right one's on its right; the top and
            // bottom are those two turned, so every hood stands outside.
            let is_left_art = side == 0 || side == 2;
            let (spec, sheet) = if is_left_art { (&GRILL_LEFT, &self.sheets.grill_left) } else { (&GRILL_RIGHT, &self.sheets.grill_right) };
            let grill = spawn_grill(world, &format!("Arena Grill {}", side + 1), 0.0, spec, sheet);
            place(world, grill, OUTWARD[side] * GRILL_DISTANCE);
            if let Some(transform) = world.get_mut::<Transform2D>(grill) {
                transform.rotation = if side < 2 { 0.0 } else { -std::f32::consts::FRAC_PI_2 };
            }
            Some(grill)
        });
        let rails = std::array::from_fn(|side| {
            let turn = if side < 2 { std::f32::consts::FRAC_PI_2 } else { 0.0 };
            let size = Vec2::new(2.0 * (ARENA_HALF + RAIL_DEPTH), RAIL_DEPTH);
            self.spawn_edging(world, &format!("Arena Rail {}", side + 1), OUTWARD[side] * (ARENA_HALF + RAIL_DEPTH / 2.0), size, turn)
        });
        let mut cast = ArenaCast { tongs, controls: rules.tongs.each_ref().map(|tong| TongControl::new(tong.aim)), patties, grills, rails };
        cast.follow(world, rules, self.sheets.grips.sheet(TONG_LEFT.path), 0.0);
        cast
    }

    /// The court's edge strip, repeated over `size`.
    fn spawn_edging(&self, world: &mut World, name: &str, center: Vec2, size: Vec2, rotation: f32) -> EntityId {
        world
            .spawn()
            .with(Name::new(name))
            .with(Transform2D::from_parts(center, rotation, size / RENDER_UNIT))
            .with(self.sheets.court_edge.sprite().with_depth(WALL_DEPTH))
            .with(SpriteTiling { source_size: COURT_EDGE.cell, borders: Vec4::ZERO })
            .id()
    }

    /// Who is in, how to join, and who plays the seats that stay empty.
    pub(crate) fn draw_arena_lobby(&self, ctx: &mut GameContext) {
        let binding = |action| ctx.players.prompt_label(PlayerId::P2, action);
        let join = ctx
            .strings
            .tr(ctx.touch.wording("arena.join", "arena.join_touch"))
            .replace("{p2_left}", &binding(GameAction::MoveLeft))
            .replace("{p2_right}", &binding(GameAction::MoveRight));
        let empty = ctx.strings.tr(if self.settings.format == Format::Teams { "arena.empty_teams" } else { "arena.empty" });
        let names: [String; SEAT_COUNT] = std::array::from_fn(|seat| ctx.identities.label(player(seat)));
        let empty = empty.replace("{team_1}", &format!("{} + {}", names[0], names[2])).replace("{team_2}", &format!("{} + {}", names[1], names[3]));
        draw_party_lobby(ctx.ui, ctx.window_size, ctx.touch.menu_scale(), &self.arena.seats, ctx.identities, [&join, &empty], self.player_font.handle());
    }

    pub(crate) fn draw_arena(&self, ctx: &mut GameContext) {
        let Some(playing) = &self.arena.playing else { return };
        let rules = &playing.rules;
        let view = ctx.game_ui_bounds();
        let camera = ctx.game_ui_camera();
        for x in [view.x, view.right() - COLUMN_WIDTH] {
            ctx.ui.rect(Rect::new(x, view.y, COLUMN_WIDTH, view.height), PANEL);
        }
        for side in 0..SEAT_COUNT {
            self.draw_grill_mark(ctx, &camera, playing, side);
        }
        for seat in 0..SEAT_COUNT {
            self.draw_tong_mark(ctx, &camera, playing, seat);
            self.draw_card(ctx, view, playing, seat);
        }
        if let Some(winners) = &rules.winners {
            self.draw_result(ctx, playing, winners);
        } else if rules.is_opening() {
            self.draw_opening(ctx, rules.format);
        }
        self.draw_pause(ctx);
    }

    /// Whose grill this is: a frame in the owner's color around the part that scores, bright while
    /// the owner has a patty to bring to it, and the owner's name on the hood.
    fn draw_grill_mark(&self, ctx: &mut GameContext, camera: &Camera, playing: &ArenaMatch, side: usize) {
        let rules = &playing.rules;
        let identities = PartyResult::shown(&playing.result, ctx.identities);
        let Some(owner) = rules.format.owners(side).next() else { return };
        let color = self.side_color(identities, owner);
        let is_wanted = rules.format.owners(side).any(|seat| rules.is_holding(seat));
        // Never the badge's exact color: that color on the court means the player.
        let shade = if is_wanted { 0.95 } else { 0.6 };
        let color = Color::new(color.r * shade, color.g * shade, color.b * shade, 1.0);
        let (out, side_way) = (OUTWARD[side], along(side));
        let depth = ARENA_HALF - GRATE_DISTANCE;
        let size = out.abs() * depth + side_way * 2.0 * GRATE_HALF_WIDTH;
        let frame = centered(camera.world_to_screen(out * (GRATE_DISTANCE + depth / 2.0)), size * camera.zoom);
        ctx.ui.rect_border(frame, color, if is_wanted { 5.0 } else { 3.0 }, 4.0);

        let label = grill_label(identities, rules.format, owner);
        let plate = centered(camera.world_to_screen(out * LABEL_DISTANCE), self.plate_size(ctx.ui, &label) * camera.zoom);
        ctx.ui.rect_rounded(plate, PANEL, 4.0);
        self.plain_label(ctx, &label, plate, CREAM, 14.0 * camera.zoom);
    }

    fn plate_size(&self, ui: &UIContext, label: &str) -> Vec2 {
        Vec2::new(badge_size(ui, label, 14.0, self.player_font.handle()).x.max(34.0), 20.0)
    }

    /// The badge behind a tong, ringed in its team's color, and its aim while it holds.
    fn draw_tong_mark(&self, ctx: &mut GameContext, camera: &Camera, playing: &ArenaMatch, seat: usize) {
        let rules = &playing.rules;
        let identities = PartyResult::shown(&playing.result, ctx.identities);
        let tong = rules.tongs[seat];
        let badge = identities.badge(player(seat));
        let half = badge_size(ctx.ui, &badge.label, BADGE_TEXT * camera.zoom, self.player_font.handle()) / (2.0 * camera.zoom);
        let mut center = badge_center(tong.position, tong.aim, half);
        for side in 0..SEAT_COUNT {
            let Some(owner) = rules.format.owners(side).next() else { continue };
            let plate = self.plate_size(ctx.ui, &grill_label(identities, rules.format, owner)) / 2.0;
            center = beside_plate(center, half, side, plate);
        }
        let center = camera.world_to_screen(center);
        let area = draw_seat_badge(ctx.ui, center, &badge, BADGE_TEXT * camera.zoom, self.player_font.handle());
        if rules.format == Format::Teams {
            let ring = Rect::new(area.x - 5.0, area.y - 5.0, area.width + 10.0, area.height + 10.0);
            ctx.ui.rect_border(ring, self.side_color(identities, seat), 3.0, 6.0);
        }
        if rules.is_holding(seat) {
            let from = tong.position + tong.aim * (GRIP_REACH + BALL_RADIUS);
            let (from, to) = (camera.world_to_screen(from), camera.world_to_screen(from + tong.aim * AIM_LENGTH));
            ctx.ui.line(from, to, CREAM, 3.0);
            ctx.ui.circle(to, 5.0, CREAM);
        }
    }

    /// The color a seat plays under: its own, or its team's.
    fn side_color(&self, identities: &SeatIdentities, seat: usize) -> Color {
        let color = match self.settings.format {
            Format::FreeForAll => seat_color_vec(identities, seat),
            Format::Teams => [LEFT_COLOR, RIGHT_COLOR][team(seat)],
        };
        Color::new(color.x, color.y, color.z, 1.0)
    }

    /// A seat's name, points and side, in the side columns: players one and three on the left.
    fn draw_card(&self, ctx: &mut GameContext, view: Rect, playing: &ArenaMatch, seat: usize) {
        let rules = &playing.rules;
        let identities = PartyResult::shown(&playing.result, ctx.identities);
        let left = if stands_left(seat) { view.x + 4.0 } else { view.right() - COLUMN_WIDTH + 4.0 };
        let top = view.center().y + if seat < 2 { -CARD_HEIGHT - 12.0 } else { 12.0 };
        let card = Rect::new(left, top, COLUMN_WIDTH - 8.0, CARD_HEIGHT);
        let color = self.side_color(identities, seat);
        ctx.ui.rect_border(card, color, 2.0, 8.0);

        let row = |offset: f32, height: f32| Rect::new(card.x, card.y + offset, card.width, height);
        self.plain_label(ctx, &identities.label(player(seat)), row(8.0, 26.0), CREAM, 22.0);
        let place = match rules.format {
            Format::FreeForAll => ctx.strings.tr(["arena.left", "arena.right", "arena.top", "arena.bottom"][seat]).to_string(),
            Format::Teams => ctx.strings.tr("arena.team").replace("{n}", &(team(seat) + 1).to_string()),
        };
        let fitted = ((card.width - 8.0) / ctx.ui.measure_text_styled(&place, 13.0).x.max(1.0)).min(1.0) * 13.0;
        self.plain_label(ctx, &place, row(34.0, 18.0), CREAM, fitted);

        let points = rules.tongs[seat].points;
        self.plain_label(ctx, &points.to_string(), row(56.0, 38.0), CREAM, 32.0);
        for point in 0..ARENA_POINTS {
            let center = Vec2::new(card.x + card.width / 2.0 + (point as f32 - (ARENA_POINTS - 1) as f32 / 2.0) * 10.5, card.y + 106.0);
            ctx.ui.circle(center, 4.0, if point < points { color } else { Color::new(0.25, 0.22, 0.3, 1.0) });
        }
        let is_computer = if playing.result.is_some() { playing.computers[seat] } else { !self.arena.seats.is_present(player(seat)) };
        if is_computer {
            let status = ctx.strings.tr("hud.cpu").to_string();
            ctx.ui.label_in_bounds_styled(&status, row(118.0, 24.0), TextAlign::Center, CREAM, 16.0, 0.0);
        }
    }

    /// Numbers stay in the game's own font: Pirate's draws a 1 as a tick.
    fn plain_label(&self, ctx: &mut GameContext, text: &str, bounds: Rect, color: Color, size: f32) {
        match self.player_font.handle() {
            Some(font) => ctx.ui.label_in_bounds_with_font(text, bounds, TextAlign::Center, color, font, size),
            None => ctx.ui.label_in_bounds_styled(text, bounds, TextAlign::Center, color, size, 0.0),
        }
    }

    fn draw_opening(&self, ctx: &mut GameContext, format: Format) {
        let center = ctx.game_ui_bounds().center();
        let rule = if format == Format::Teams { "arena.rule_teams" } else { "arena.rule" };
        // Between the tongs that start left and right, clear of the patty in the middle.
        let panel = Rect::new(center.x - 205.0, center.y - 160.0, 410.0, 122.0);
        ctx.ui.rect_rounded(panel, PANEL, 12.0);
        for (index, (key, size)) in [(rule, 22.0), ("arena.points", 16.0), ("arena.grip", 15.0), ("arena.knock", 15.0)].into_iter().enumerate() {
            let line = ctx.strings.tr(key).to_string();
            let fitted = ((panel.width - 20.0) / ctx.ui.measure_text_styled(&line, size).x.max(1.0)).min(1.0) * size;
            let row = Rect::new(panel.x, panel.y + 8.0 + 27.0 * index as f32, panel.width, 27.0);
            ctx.ui.label_in_bounds_styled(&line, row, TextAlign::Center, CREAM, fitted, 0.0);
        }
    }

    fn draw_result(&self, ctx: &mut GameContext, playing: &ArenaMatch, winners: &[usize]) {
        let first = winners.first().copied().unwrap_or(0);
        let name = playing.result.as_ref().map_or(String::new(), |result| result.label(player(first)));
        let (key, name) = match playing.rules.format {
            Format::Teams => ("arena.team_wins", (team(first) + 1).to_string()),
            Format::FreeForAll if playing.computers[first] => ("arena.cpu_wins", name),
            Format::FreeForAll => ("arena.wins", name),
        };
        let title = ctx.strings.tr(key).replace("{n}", &name).replace("{player}", &name);
        let again = match ctx.touch.label(GameAction::Action1) {
            Some(button) => ctx.strings.tr("touch.again").replace("{button}", button),
            None => crate::ui::control_prompt(ctx, ctx.players, true, "arena.again"),
        };
        let hint = ctx.strings.tr(ctx.touch.wording("over.hint", "touch.over_hint")).to_string();
        let style = self.menu_style();
        let panel = MenuPanel::new(&title, ctx.game_ui_bounds().center(), 340.0, 1).scaled(ctx.touch.menu_scale());
        let mut y = 0.0;
        self.player_font.draw(ctx, |ctx| y = panel.begin(ctx.ui, &style));
        panel.line(ctx.ui, y, &again, &style);
        panel.hint(ctx.ui, &hint, &style);
    }
}

/// Where the badge of half this size goes: behind the tong and all he wears, but inside the walls.
fn badge_center(tong: Vec2, aim: Vec2, half: Vec2) -> Vec2 {
    let limit = Vec2::splat(BADGE_LIMIT) - half;
    (tong - aim * (BADGE_START + aim.abs().dot(half))).clamp(-limit, limit)
}

/// What a grill says: whose it is, or which team's.
fn grill_label(identities: &SeatIdentities, format: Format, owner: usize) -> String {
    match format {
        Format::FreeForAll => identities.label(player(owner)),
        Format::Teams => (team(owner) + 1).to_string(),
    }
}

/// `badge` moved along the wall when it would cover the plate on this side's grill. One player's
/// letters over another's would send everyone to the wrong grill.
fn beside_plate(badge: Vec2, half: Vec2, side: usize, plate: Vec2) -> Vec2 {
    let gap = badge - OUTWARD[side] * LABEL_DISTANCE;
    let room = half + plate + Vec2::splat(2.0);
    if gap.x.abs() >= room.x || gap.y.abs() >= room.y {
        return badge;
    }
    let way = along(side).abs();
    let off = gap.dot(way);
    badge + way * (room.dot(way) * if off < 0.0 { -1.0 } else { 1.0 } - off)
}

/// Players one and three have the left tong's art and the left column's cards.
fn stands_left(seat: usize) -> bool {
    seat.is_multiple_of(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_badge_hides_nothing_a_tong_wears_and_stays_inside_the_walls() {
        let half = Vec2::new(25.0, 10.0);
        for aim in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y, Vec2::ONE.normalize()] {
            let apart = badge_center(Vec2::ZERO, aim, half).dot(-aim) - aim.abs().dot(half);
            assert!(apart >= BADGE_START - 0.01, "{aim}: {apart}");
        }
        let backed_up = badge_center(Vec2::new(-230.0, 0.0), Vec2::X, half);
        assert_eq!(backed_up.x - half.x, -BADGE_LIMIT);
    }

    #[test]
    fn a_badge_never_covers_the_letters_on_a_grill() {
        let (half, plate) = (Vec2::new(25.0, 10.0), Vec2::new(27.0, 10.0));
        for (side, out) in OUTWARD.into_iter().enumerate() {
            for off in [-12.0, 0.0, 5.0] {
                let badge = beside_plate(out * (LABEL_DISTANCE - 4.0) + along(side) * off, half, side, plate);
                let gap = (badge - out * LABEL_DISTANCE).abs() - half - plate;
                assert!(gap.max_element() >= 0.0, "side {side}, {off}: {gap}");
            }
            let clear = -out * 40.0;
            assert_eq!(beside_plate(clear, half, side, plate), clear);
        }
    }
}
