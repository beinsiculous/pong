//! The arena on screen: its cast of entities, laid over the court while a match is on, and the
//! cards and panels around it.

use engine_core::prelude::*;

use super::sim::*;
use super::{player, seat_color_vec};
use crate::constants::*;
use crate::gameplay::{act_out, drive_tong, settle, PattyMotion};
use crate::spawning::{meatball_machine, spawn_effect, spawn_grill, tong_machine};
use crate::types::*;

const PANEL: Color = Color::new(0.075, 0.06, 0.12, 0.94);
const CREAM: Color = Color::new(1.0, 0.96, 0.82, 1.0);

/// How far behind a tong's middle its badge rides, past the hinge.
const BADGE_DISTANCE: f32 = 50.0;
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
        let empty = ctx.strings.tr(if self.settings.format == Format::Teams { "arena.empty_teams" } else { "arena.empty" }).to_string();
        draw_party_lobby(ctx.ui, ctx.window_size, ctx.touch.menu_scale(), &self.arena.seats, [&join, &empty], self.player_font.handle());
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
            self.draw_grill_mark(ctx, &camera, rules, side);
        }
        for seat in 0..SEAT_COUNT {
            self.draw_tong_mark(ctx, &camera, rules, seat);
            self.draw_card(ctx, view, rules, seat);
        }
        if let Some(winners) = &rules.winners {
            self.draw_result(ctx, rules.format, winners, playing.cpu_won);
        } else if rules.is_opening() {
            self.draw_opening(ctx, rules.format);
        }
        self.draw_pause(ctx);
    }

    /// Whose grill this is: a frame in the owner's color around the part that scores, bright while
    /// the owner has a patty to bring to it, and the owner's name on the hood.
    fn draw_grill_mark(&self, ctx: &mut GameContext, camera: &Camera, rules: &Arena, side: usize) {
        let Some(owner) = rules.format.owners(side).next() else { return };
        let color = self.side_color(owner);
        let is_wanted = rules.format.owners(side).any(|seat| rules.is_holding(seat));
        // Never the badge's exact color: that color on the court means the player.
        let shade = if is_wanted { 0.95 } else { 0.6 };
        let color = Color::new(color.r * shade, color.g * shade, color.b * shade, 1.0);
        let (out, side_way) = (OUTWARD[side], along(side));
        let depth = ARENA_HALF - GRATE_DISTANCE;
        let size = out.abs() * depth + side_way * 2.0 * GRATE_HALF_WIDTH;
        let frame = centered(camera.world_to_screen(out * (GRATE_DISTANCE + depth / 2.0)), size * camera.zoom);
        ctx.ui.rect_border(frame, color, if is_wanted { 5.0 } else { 3.0 }, 4.0);

        let label = match rules.format {
            Format::FreeForAll => seat_label(player(owner)),
            Format::Teams => (team(owner) + 1).to_string(),
        };
        let plate = centered(camera.world_to_screen(out * LABEL_DISTANCE), Vec2::new(34.0, 20.0) * camera.zoom);
        ctx.ui.rect_rounded(plate, PANEL, 4.0);
        self.plain_label(ctx, &label, plate, CREAM, 14.0 * camera.zoom);
    }

    /// The badge behind a tong, ringed in its team's color, and its aim while it holds.
    fn draw_tong_mark(&self, ctx: &mut GameContext, camera: &Camera, rules: &Arena, seat: usize) {
        let tong = rules.tongs[seat];
        let badge = camera.world_to_screen(tong.position - tong.aim * BADGE_DISTANCE);
        let area = draw_seat_badge(ctx.ui, badge, player(seat), BADGE_TEXT * camera.zoom, self.player_font.handle());
        if rules.format == Format::Teams {
            let ring = Rect::new(area.x - 5.0, area.y - 5.0, area.width + 10.0, area.height + 10.0);
            ctx.ui.rect_border(ring, self.side_color(seat), 3.0, 6.0);
        }
        if rules.is_holding(seat) {
            let from = tong.position + tong.aim * (GRIP_REACH + BALL_RADIUS);
            let (from, to) = (camera.world_to_screen(from), camera.world_to_screen(from + tong.aim * AIM_LENGTH));
            ctx.ui.line(from, to, CREAM, 3.0);
            ctx.ui.circle(to, 5.0, CREAM);
        }
    }

    /// The color a seat plays under: its own, or its team's.
    fn side_color(&self, seat: usize) -> Color {
        let color = match self.settings.format {
            Format::FreeForAll => seat_color_vec(seat),
            Format::Teams => [LEFT_COLOR, RIGHT_COLOR][team(seat)],
        };
        Color::new(color.x, color.y, color.z, 1.0)
    }

    /// A seat's name, points and side, in the side columns: players one and three on the left.
    fn draw_card(&self, ctx: &mut GameContext, view: Rect, rules: &Arena, seat: usize) {
        let left = if stands_left(seat) { view.x + 4.0 } else { view.right() - COLUMN_WIDTH + 4.0 };
        let top = view.center().y + if seat < 2 { -CARD_HEIGHT - 12.0 } else { 12.0 };
        let card = Rect::new(left, top, COLUMN_WIDTH - 8.0, CARD_HEIGHT);
        let color = self.side_color(seat);
        ctx.ui.rect_border(card, color, 2.0, 8.0);

        let row = |offset: f32, height: f32| Rect::new(card.x, card.y + offset, card.width, height);
        self.plain_label(ctx, &seat_label(player(seat)), row(8.0, 26.0), CREAM, 22.0);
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
        if !self.arena.seats.is_present(player(seat)) {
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

    fn draw_result(&self, ctx: &mut GameContext, format: Format, winners: &[usize], cpu_won: bool) {
        let first = winners.first().copied().unwrap_or(0);
        let (key, names) = match format {
            Format::Teams => ("arena.team_wins", (team(first) + 1).to_string()),
            Format::FreeForAll if cpu_won => ("arena.cpu_wins", (first + 1).to_string()),
            Format::FreeForAll => ("arena.wins", (first + 1).to_string()),
        };
        let title = ctx.strings.tr(key).replace("{n}", &names);
        let again = match ctx.touch.label(GameAction::Action1) {
            Some(button) => ctx.strings.tr("touch.again").replace("{button}", button),
            None => crate::ui::control_prompt(ctx, ctx.players, true, "arena.again"),
        };
        let hint = ctx.strings.tr(ctx.touch.wording("over.hint", "touch.over_hint")).to_string();
        let style = self.menu_style();
        let panel = MenuPanel::new(&title, ctx.game_ui_bounds().center(), 340.0, 1).scaled(ctx.touch.menu_scale());
        let y = panel.begin(ctx.ui, &style);
        panel.line(ctx.ui, y, &again, &style);
        panel.hint(ctx.ui, &hint, &style);
    }
}

/// Players one and three have the left tong's art and the left column's cards.
fn stands_left(seat: usize) -> bool {
    seat.is_multiple_of(2)
}
