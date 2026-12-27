//! Keep the grip, player number and saved name legible on a shared counter.
use crate::constants::{BALL_RADIUS, GRIP_REACH, TONG_CELL, WIN_W};
use crate::gameplay::entity_position;
use crate::heading::Heading;
use crate::types::*;
use engine_core::{players_menu::markers, prelude::*};

const HEADER_HEIGHT: f32 = 36.;
const JAW_REACH: f32 = GRIP_REACH + BALL_RADIUS;

fn plates(
    view: Rect,
    camera: &Camera,
    actors: [Option<Vec2>; 2],
    serving: bool,
) -> [Option<Rect>; 2] {
    let reach = JAW_REACH * camera.zoom;
    let centers = actors.map(|actor| {
        let center = camera.world_to_screen(actor?).round();
        view.expand(reach).contains(center).then_some(center)
    });
    let area = Rect::new(
        view.x,
        view.y + HEADER_HEIGHT,
        view.width,
        view.height - HEADER_HEIGHT,
    );
    if serving {
        // The kickoff instructions leave a narrow lane along the outside of each jaw.
        let labels = [0, 1].map(|index| {
            let point = centers[index]?;
            let distance = reach + 14.;
            let outside = if index == 0 { -distance } else { distance };
            [outside, -outside].into_iter().find_map(|offset| {
                let center = point + Vec2::X * offset;
                area.shrink(14.)
                    .contains(center)
                    .then(|| Rect::centered(center, Vec2::new(26., 18.)))
            })
        });
        if labels
            .iter()
            .zip(centers)
            .all(|(label, point)| point.is_none() || label.is_some())
        {
            return labels;
        }
    }
    markers::layout(area, centers, reach)
}

impl PongGame {
    pub(crate) fn draw_player_labels(
        &self,
        ctx: &mut GameContext,
        panel: Color,
        cream: Color,
        score_plate_width: f32,
    ) {
        let Some(players) = &self.wardrobe else {
            return;
        };
        let view = ctx.game_ui_bounds();
        let positions = [Side::Left, Side::Right].map(|side| {
            if self.is_cpu_tong(side) {
                return None;
            }
            entity_position(ctx.world, self.playfield.paddle(side)?)
        });
        let camera = ctx.game_ui_camera();
        markers::draw(
            ctx.ui,
            plates(view, &camera, positions, self.state == GameState::Serving),
        );
        let width = ((view.width.min(WIN_W) - score_plate_width) * 0.5 - 12.).min(292.);
        if width < 100. {
            return;
        }
        let half_score = score_plate_width * 0.5 + 8.;
        for index in 0..2 {
            let Some(name) = players.label(index) else {
                continue;
            };
            let shift = if index == 0 { -half_score - width } else { half_score };
            let badge = Rect::new(view.center().x + shift, view.y + 4., width, 30.);
            ctx.ui.rect_rounded(badge, panel, 8.);
            let sheet = self.sheets.grips.sheet(players.equipped(index));
            // Lying down with his tips toward the court.
            let clip = Heading::nearest(std::f32::consts::FRAC_PI_2).clip_name(TONG_OPEN);
            let frame = sheet
                .clips
                .iter()
                .find(|(key, _)| key == &clip)
                .and_then(|(_, clip)| clip.frame_indices.first())
                .copied()
                .unwrap_or(0);
            let portrait = if index == 0 {
                badge.x + 3.
            } else {
                badge.right() - 51.
            };
            let [left, top, width, height] = sheet.grid.uv_rect(frame);
            // From the gear on his tail to his tips he fills 96 by 56 of the cell, drawn here at half.
            let (width, top, height) = (width * 96. / TONG_CELL.x, top + height * 0.25, height * 0.5);
            let region = if index == 0 { [left, top, width, height] } else { [left + width, top, -width, height] };
            ctx.ui.image_region(Rect::new(portrait, badge.y + 1., 48., 28.), sheet.texture.id, Color::WHITE, region);
            let room = Rect::new(
                if index == 0 {
                    badge.x + 54.
                } else {
                    badge.x + 5.
                },
                badge.y,
                badge.width - 59.,
                badge.height,
            );
            engine_core::players_menu::names::draw_name(
                ctx.ui,
                &name,
                room,
                TextAlign::Center,
                cream,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement_uses_the_zoomed_jaws_and_ignores_a_hidden_seat() {
        let view = Rect::new(120., 90., 500., 360.);
        let camera = Camera::new(Vec2::new(60., 10.), Vec2::new(800., 600.)).with_zoom(1.5);
        for serving in [true, false] {
            let [first, second] = plates(
                view,
                &camera,
                [Some(Vec2::new(-30., 30.)), Some(Vec2::new(350., 0.))],
                serving,
            );
            let label = first.unwrap();
            let jaw = Vec2::new(265., 270.);
            assert!(view.contains(label.center()));
            assert!(!label.expand(JAW_REACH * camera.zoom).contains(jaw));
            if serving {
                assert_eq!(label.center().y, jaw.y);
            } else {
                assert_eq!(label.center().x, jaw.x);
            }
            assert!(second.is_none());
        }
    }
}
