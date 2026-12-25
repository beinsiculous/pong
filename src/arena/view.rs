//! The arena on screen: its cast of entities, laid over the court while a match is on, and the
//! cards and panels around it.

use engine_core::prelude::*;

use super::sim::*;
use super::player;
use crate::constants::*;
use crate::gameplay::drive_tong;
use crate::spawning::{meatball_machine, spawn_effect, tong_machine};
use crate::types::*;

const PANEL: Color = Color::new(0.075, 0.06, 0.12, 0.94);
const CREAM: Color = Color::new(1.0, 0.96, 0.82, 1.0);
const FADED: Color = Color::new(0.6, 0.57, 0.62, 1.0);

/// Where a badge rides: behind its tong, on the counter's edge.
const BADGE_DISTANCE: f32 = ARENA_HALF + 9.0;
const BADGE_TEXT: f32 = 13.0;
const COUNTER_LINE: f32 = 5.0;
/// Each side column between the window's edge and the court's badges.
const COLUMN_WIDTH: f32 = 92.0;
const CARD_HEIGHT: f32 = 150.0;
const AIM_LENGTH: f32 = 70.0;

/// The entities of one match.
pub(super) struct ArenaCast {
    pub(super) tongs: [EntityId; SEAT_COUNT],
    controls: [TongControl; SEAT_COUNT],
    patties: Vec<EntityId>,
    pub(super) rails: [EntityId; SEAT_COUNT],
    pub(super) posts: [EntityId; SEAT_COUNT],
}

impl ArenaCast {
    pub(super) fn despawn(self, world: &mut World) {
        for entity in self.tongs.into_iter().chain(self.patties).chain(self.rails).chain(self.posts) {
            world.remove_entity(&entity).ok();
        }
    }

    /// Put every entity where the rules say it is.
    pub(super) fn follow(&mut self, world: &mut World, rules: &Arena) {
        for seat in 0..SEAT_COUNT {
            place(world, self.tongs[seat], rules.bat_position(seat));
            // Open to catch, shut on the patty and shut to bat.
            let jaw = if matches!(rules.bats[seat].jaws, Jaws::Snapping { .. }) { Jaw::Open } else { Jaw::Closed };
            drive_tong(world, self.tongs[seat], &mut self.controls[seat], jaw, None);
            let alive = rules.is_alive(seat);
            set_sprites_visible(world, [self.tongs[seat]], alive);
            set_sprites_visible(world, [self.rails[seat]], !alive);
        }
        for (&entity, patty) in self.patties.iter().zip(&rules.patties) {
            place(world, entity, patty.position);
        }
    }
}

fn place(world: &mut World, entity: EntityId, position: Vec2) {
    if let Some(transform) = world.get_mut::<Transform2D>(entity) {
        transform.position = position;
    }
}

/// A point of the court, which is centered on the world's origin, in window pixels.
fn on_screen(window_size: Vec2, position: Vec2) -> Vec2 {
    window_size / 2.0 + Vec2::new(position.x, -position.y)
}

fn centered(center: Vec2, size: Vec2) -> Rect {
    Rect::new(center.x - size.x / 2.0, center.y - size.y / 2.0, size.x, size.y)
}

impl PongGame {
    pub(super) fn spawn_arena_cast(&self, world: &mut World, rules: &Arena) -> ArenaCast {
        let tongs = std::array::from_fn(|seat| {
            let (spec, sheet) = if stands_left(seat) { (&TONG_LEFT, &self.sheets.tong_left) } else { (&TONG_RIGHT, &self.sheets.tong_right) };
            let machine = tong_machine(Facing::Up, Jaw::Closed);
            let tong = spawn_effect(world, &format!("Arena Tong {}", seat + 1), spec, sheet, Vec2::ZERO, machine, None);
            if let Some(transform) = world.get_mut::<Transform2D>(tong) {
                transform.scale *= BAT_SCALE;
                transform.rotation = counter_angle(seat);
            }
            tong
        });
        let patties = (0..rules.patties.len())
            .map(|index| {
                let name = format!("Arena Patty {}", index + 1);
                spawn_effect(world, &name, &MEATBALL, &self.sheets.meatball, Vec2::ZERO, meatball_machine(), None)
            })
            .collect();
        let rails = std::array::from_fn(|seat| {
            let center = OUTWARD[seat] * (ARENA_HALF - RAIL_DEPTH / 2.0);
            self.spawn_edging(world, &format!("Arena Rail {}", seat + 1), center, Vec2::new(2.0 * OPENING_HALF, RAIL_DEPTH), counter_angle(seat) + std::f32::consts::FRAC_PI_2)
        });
        let posts = [Vec2::new(1.0, 1.0), Vec2::new(1.0, -1.0), Vec2::new(-1.0, 1.0), Vec2::new(-1.0, -1.0)]
            .map(|corner| self.spawn_edging(world, "Arena Post", corner * (OPENING_HALF + CORNER_SIZE / 2.0), Vec2::splat(CORNER_SIZE), 0.0));
        let mut cast = ArenaCast { tongs, controls: [TongControl::new(Facing::Up); SEAT_COUNT], patties, rails, posts };
        cast.follow(world, rules);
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
        let empty = ctx.strings.tr("arena.empty").to_string();
        draw_party_lobby(ctx.ui, ctx.window_size, ctx.touch.menu_scale(), &self.arena.seats, [&join, &empty], self.score_font);
    }

    pub(crate) fn draw_arena(&self, ctx: &mut GameContext) {
        let Some(playing) = &self.arena.playing else { return };
        let rules = &playing.rules;
        for x in [0.0, ctx.window_size.x - COLUMN_WIDTH] {
            ctx.ui.rect(Rect::new(x, 0.0, COLUMN_WIDTH, ctx.window_size.y), PANEL);
        }
        for seat in 0..SEAT_COUNT {
            if rules.is_alive(seat) {
                self.draw_counter(ctx, rules, seat);
            }
            self.draw_card(ctx, rules, seat);
        }
        if let Some(winners) = &rules.winners {
            self.draw_result(ctx, winners, playing.cpu_won);
        } else if rules.is_opening() {
            self.draw_opening(ctx);
        }
        self.draw_pause(ctx);
    }

    /// A living seat's counter edge, the badge behind its tong, and its aim while it holds.
    fn draw_counter(&self, ctx: &mut GameContext, rules: &Arena, seat: usize) {
        let color = seat_color(player(seat));
        let out = OUTWARD[seat];
        let line = Vec2::new(COUNTER_LINE, COUNTER_LINE) + along(seat) * (2.0 * OPENING_HALF - COUNTER_LINE);
        let edge = on_screen(ctx.window_size, out * (ARENA_HALF - COUNTER_LINE / 2.0));
        ctx.ui.rect(centered(edge, line), Color::new(color.r * 0.6, color.g * 0.6, color.b * 0.6, 0.9));

        let badge = out * BADGE_DISTANCE + along(seat) * rules.bats[seat].offset;
        draw_seat_badge(ctx.ui, on_screen(ctx.window_size, badge), player(seat), BADGE_TEXT, self.score_font);

        if rules.is_holding(seat) {
            let from = rules.bat_position(seat) - out * (BAT_DISTANCE - OPENING_HALF);
            let to = from + rules.throw_direction(seat) * AIM_LENGTH;
            let (from, to) = (on_screen(ctx.window_size, from), on_screen(ctx.window_size, to));
            ctx.ui.line(from, to, CREAM, 3.0);
            ctx.ui.circle(to, 5.0, CREAM);
        }
    }

    /// A seat's place, name and lives, in the side columns: players one and three on the left.
    fn draw_card(&self, ctx: &mut GameContext, rules: &Arena, seat: usize) {
        let left = if stands_left(seat) { 4.0 } else { ctx.window_size.x - COLUMN_WIDTH + 4.0 };
        let top = ctx.window_size.y / 2.0 + if seat < 2 { -CARD_HEIGHT - 12.0 } else { 12.0 };
        let card = Rect::new(left, top, COLUMN_WIDTH - 8.0, CARD_HEIGHT);
        let alive = rules.is_alive(seat);
        let color = seat_color(player(seat));
        ctx.ui.rect_border(card, if alive { color } else { FADED }, 2.0, 8.0);

        let row = |offset: f32, height: f32| Rect::new(card.x, card.y + offset, card.width, height);
        let ink = if alive { CREAM } else { FADED };
        self.plain_label(ctx, &seat_label(player(seat)), row(8.0, 26.0), ink, 22.0);
        let name = ctx.strings.tr(["arena.left", "arena.right", "arena.top", "arena.bottom"][seat]).to_string();
        let fitted = ((card.width - 8.0) / ctx.ui.measure_text_styled(&name, 13.0).x.max(1.0)).min(1.0) * 13.0;
        ctx.ui.label_in_bounds_styled(&name, row(34.0, 18.0), TextAlign::Center, ink, fitted, 0.0);

        self.plain_label(ctx, &rules.bats[seat].lives.to_string(), row(56.0, 38.0), ink, 32.0);
        for life in 0..ARENA_LIVES {
            let center = Vec2::new(card.x + card.width / 2.0 + (life as f32 - (ARENA_LIVES - 1) as f32 / 2.0) * 14.0, card.y + 106.0);
            ctx.ui.circle(center, 5.0, if life < rules.bats[seat].lives { color } else { Color::new(0.25, 0.22, 0.3, 1.0) });
        }
        let status = match (alive, self.arena.seats.is_present(player(seat))) {
            (false, _) => "arena.out",
            (true, false) => "hud.cpu",
            (true, true) => return,
        };
        let status = ctx.strings.tr(status).to_string();
        ctx.ui.label_in_bounds_styled(&status, row(118.0, 24.0), TextAlign::Center, ink, 16.0, 0.0);
    }

    /// Numbers stay in the game's own font: Pirate's draws a 1 as a tick.
    fn plain_label(&self, ctx: &mut GameContext, text: &str, bounds: Rect, color: Color, size: f32) {
        match self.score_font {
            Some(font) => ctx.ui.label_in_bounds_with_font(text, bounds, TextAlign::Center, color, font, size),
            None => ctx.ui.label_in_bounds_styled(text, bounds, TextAlign::Center, color, size, 0.0),
        }
    }

    fn draw_opening(&self, ctx: &mut GameContext) {
        let center = ctx.window_size / 2.0;
        let panel = Rect::new(center.x - 205.0, center.y - 160.0, 410.0, 122.0);
        ctx.ui.rect_rounded(panel, PANEL, 12.0);
        for (index, (key, size)) in [("arena.rule", 22.0), ("arena.lives", 16.0), ("arena.slide", 15.0), ("arena.grip", 15.0)].into_iter().enumerate() {
            let line = ctx.strings.tr(key).to_string();
            let fitted = ((panel.width - 20.0) / ctx.ui.measure_text_styled(&line, size).x.max(1.0)).min(1.0) * size;
            let row = Rect::new(panel.x, panel.y + 8.0 + 27.0 * index as f32, panel.width, 27.0);
            ctx.ui.label_in_bounds_styled(&line, row, TextAlign::Center, CREAM, fitted, 0.0);
        }
    }

    fn draw_result(&self, ctx: &mut GameContext, winners: &[usize], cpu_won: bool) {
        let names = winners.iter().map(|seat| (seat + 1).to_string()).collect::<Vec<_>>().join(" + P");
        let key = match winners {
            [_] if cpu_won => "arena.cpu_wins",
            [_] => "arena.wins",
            _ => "arena.shared",
        };
        let title = ctx.strings.tr(key).replace("{n}", &names);
        let again = match ctx.touch.label(GameAction::Action1) {
            Some(button) => ctx.strings.tr("touch.again").replace("{button}", button),
            None => crate::ui::control_prompt(ctx, ctx.players, true, "arena.again"),
        };
        let hint = ctx.strings.tr(ctx.touch.wording("over.hint", "touch.over_hint")).to_string();
        let style = self.menu_style();
        let panel = MenuPanel::new(&title, ctx.window_size / 2.0, 340.0, 1).scaled(ctx.touch.menu_scale());
        let y = panel.begin(ctx.ui, &style);
        panel.line(ctx.ui, y, &again, &style);
        panel.hint(ctx.ui, &hint, &style);
    }
}

/// The turn that lays a tong, drawn standing, along its counter.
fn counter_angle(seat: usize) -> f32 {
    if seat < 2 { 0.0 } else { std::f32::consts::FRAC_PI_2 }
}

/// Players one and three have the left tong's art and the left column's cards.
fn stands_left(seat: usize) -> bool {
    seat.is_multiple_of(2)
}
