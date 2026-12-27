//! The four-player arena: a scramble on a square court, everyone for themselves or two against
//! two, where each player or team has a grill to get the patty onto.
//!
//! - [`sim`] — the rules, with no engine in them
//! - [`view`] — the entities, the score cards and the panels
//! - here — who is in the room, what each seat asks for, and what an event sounds like
//!
//! A seat nobody holds is the computer's, so a room of any size plays and a guest who leaves
//! never stops a match. No achievement and no score comes out of it.

mod sim;
#[cfg(test)]
mod tests;
mod view;

use engine_core::prelude::*;

use crate::effects::{goal_explosion, paddle_hit_burst};
use crate::gameplay::ripple_grid;
use crate::types::*;
pub(crate) use sim::Format;
use sim::{team, Arena, ArenaEvent, SeatInput, SEAT_COUNT};
use view::ArenaCast;

/// How long a result stays up before a press may start the next match, so the press that was
/// meant for the last patty does not skip it.
const RESULT_SECONDS: f32 = 1.0;

/// A seat's tong by where it starts, as its phone is told it. Cues are English on every phone.
const TONG_NAMES: [&str; SEAT_COUNT] = ["Left Tong", "Right Tong", "Top Tong", "Bottom Tong"];

/// Who is in the arena, from the lobby on, and the match while there is one.
pub(crate) struct ArenaMode {
    pub(crate) seats: PartySeats,
    /// Matches begun, which turns who is served first.
    match_number: u32,
    playing: Option<ArenaMatch>,
}

struct ArenaMatch {
    rules: Arena,
    cast: ArenaCast,
    seconds_since_result: f32,
    /// Whether nobody who won was a person, as the match ended: seats change hands afterwards.
    cpu_won: bool,
}

impl Default for ArenaMode {
    fn default() -> Self {
        Self { seats: PartySeats::new(SEAT_COUNT), match_number: 0, playing: None }
    }
}

impl ArenaMode {
    pub(crate) fn is_playing(&self) -> bool {
        self.playing.is_some()
    }

    /// Drop the match after the editor's Stop, and let the local partner go. The restore has
    /// already taken the match's entities, so there is nothing to despawn.
    pub(crate) fn forget_match(&mut self) {
        self.playing = None;
        self.seats.forget_local_partner();
    }
}

fn player(seat: usize) -> PlayerId {
    PlayerId(seat as u8)
}

fn seat_color_vec(seat: usize) -> Vec4 {
    let color = seat_color(player(seat));
    Vec4::new(color.r, color.g, color.b, 1.0)
}

/// What a phone is told about its place: its tong, and the side it plays for.
fn role_cue(guest: PlayerId, format: Format) -> RoomCue {
    let tong = TONG_NAMES[guest.index()];
    match format {
        Format::FreeForAll => seat_cue(guest, tong),
        Format::Teams => seat_cue(guest, &format!("{tong}, Team {}", team(guest.index()) + 1)),
    }
}

/// What a phone is told when the match is over. A pair has won together, not shared a win.
fn ending_cue(guest: PlayerId, format: Format, winners: &[usize]) -> RoomCue {
    if format == Format::Teams {
        let won = winners.contains(&guest.index());
        let team = winners.first().map_or(0, |&seat| team(seat)) + 1;
        return seat_cue(guest, &if won { "Your team wins".to_string() } else { format!("Team {team} wins") });
    }
    result_cue(guest, &winners.iter().copied().map(player).collect::<Vec<_>>())
}

/// What a phone that arrives, or returns, is told: its place, or how the match it missed ended.
fn arrival_cue(guest: PlayerId, format: Format, winners: Option<&[usize]>) -> RoomCue {
    match winners {
        Some(winners) => ending_cue(guest, format, winners),
        None => role_cue(guest, format),
    }
}

impl PongGame {
    pub(crate) fn start_arena(&mut self, ctx: &mut GameContext) {
        // The two-player board is put away whole: its patty would play on unseen.
        self.start_game(ctx.world);
        self.leave_arena_match(ctx.world);
        let rules = Arena::new(self.settings.chaos, self.settings.format, self.arena.match_number);
        self.arena.match_number = self.arena.match_number.wrapping_add(1);
        self.sheets.grips.load(ctx.assets, crate::constants::TONG_RIGHT.path);
        let cast = self.spawn_arena_cast(ctx.world, &rules);
        self.arena.playing = Some(ArenaMatch { rules, cast, seconds_since_result: 0.0, cpu_won: false });
        self.state = GameState::Arena;
        self.music.restart(ctx);
        for guest in self.arena.seats.present() {
            ctx.emit_room_cue(&role_cue(guest, self.settings.format));
        }
    }

    /// Put the arena away and let its local partner go. Safe with no match on.
    pub(crate) fn leave_arena(&mut self, world: &mut World) {
        self.leave_arena_match(world);
        self.arena.seats.forget_local_partner();
    }

    fn leave_arena_match(&mut self, world: &mut World) {
        if let Some(played) = self.arena.playing.take() {
            played.cast.despawn(world);
        }
    }

    pub(crate) fn update_arena(&mut self, ctx: &mut GameContext) {
        self.arena.seats.update(ctx.input, ctx.players, false);
        let Some(playing) = &self.arena.playing else {
            self.reset_to_title(ctx.world);
            return;
        };
        for guest in self.arena.seats.just_connected() {
            ctx.emit_room_cue(&arrival_cue(guest, playing.rules.format, playing.rules.winners.as_deref()));
        }
        if playing.rules.winners.is_some() {
            self.update_arena_result(ctx);
            return;
        }
        if self.pause_holds(ctx) {
            return;
        }
        self.music.pulse(ctx, [None, None]);

        let toggles = crate::menu::jaws_toggle(ctx.settings);
        let Some(playing) = &mut self.arena.playing else { return };
        let seats = &self.arena.seats;
        let inputs = std::array::from_fn(|seat| {
            seats
                .is_present(player(seat))
                .then(|| read_seat(seats, player(seat), playing.rules.tongs[seat].is_gripping(), toggles, ctx))
        });
        let events = playing.rules.step(ctx.delta_time, &inputs);
        let sheet = self.sheets.grips.sheet(crate::constants::TONG_LEFT.path);
        playing.cast.follow(ctx.world, &playing.rules, sheet, ctx.delta_time);
        for event in events {
            self.show_arena_event(ctx, event);
        }
        if let Some(winners) = self.arena.playing.as_ref().and_then(|playing| playing.rules.winners.clone()) {
            if let Some(playing) = &mut self.arena.playing {
                playing.cpu_won = !winners.iter().any(|&seat| self.arena.seats.is_present(player(seat)));
            }
            // The host's own phone, if any, is the big screen.
            for guest in self.arena.seats.present().filter(|&guest| guest != PlayerId::P1) {
                ctx.emit_room_cue(&ending_cue(guest, self.settings.format, &winners));
            }
        }
    }

    fn update_arena_result(&mut self, ctx: &mut GameContext) {
        let input = MenuInput::read_local(ctx.input);
        let Some(playing) = &mut self.arena.playing else { return };
        playing.seconds_since_result += ctx.delta_time;
        if playing.seconds_since_result < RESULT_SECONDS {
            return;
        }
        if input.back || ctx.players.just_activated_locally(GameAction::Menu, ctx.input) {
            self.reset_to_title(ctx.world);
        } else if ctx.players.just_activated_locally(GameAction::Action1, ctx.input) {
            self.start_arena(ctx);
        }
    }

    /// The burst, the ripple, the note and the phones' buzz each event has.
    fn show_arena_event(&mut self, ctx: &mut GameContext, event: ArenaEvent) {
        let Some(playing) = &self.arena.playing else { return };
        let (tongs, grills, format) = (playing.cast.tongs, playing.cast.grills, playing.rules.format);
        let theme = self.current_theme();
        let white = self.sheets.white;
        match event {
            ArenaEvent::Batted { seat, position } | ArenaEvent::Thrown { seat, position } | ArenaEvent::Knocked { by: seat, position, .. } => {
                let away = position - playing.rules.tongs[seat].position;
                self.music.hit(ctx, tongs[seat]);
                let burst = paddle_hit_burst(seat_color_vec(seat), away.normalize_or_zero(), &theme, white);
                ctx.particles.spawn_burst(position, &burst);
                ripple_grid(ctx.world, position, crate::constants::HIT_RIPPLE_STRENGTH, crate::constants::HIT_RIPPLE_RADIUS);
                if let ArenaEvent::Knocked { seat: robbed, .. } = event {
                    ctx.emit_room_cue(&RoomCue::haptic(player(robbed), "hit"));
                }
            }
            ArenaEvent::Caught { seat } => {
                self.music.hit(ctx, tongs[seat]);
                ctx.emit_room_cue(&RoomCue::haptic(player(seat), "hit"));
            }
            ArenaEvent::Scored { side, position } => {
                self.music.goal(ctx);
                if let Some(grill) = grills[side] {
                    set_clip_state(ctx.world, grill, GRILL_SCORE);
                }
                for owner in format.owners(side) {
                    ctx.particles.spawn_burst(position, &goal_explosion(seat_color_vec(owner), &theme, white));
                    ctx.emit_room_cue(&RoomCue::haptic(player(owner), "score"));
                }
            }
        }
    }
}

/// What the person in `seat` asks for. With the Toggle jaws setting, one press at this machine
/// grips and the next throws.
fn read_seat(seats: &PartySeats, seat: PlayerId, gripping: bool, toggles: bool, ctx: &GameContext) -> SeatInput {
    let held = |action| seats.is_active(seat, action, ctx.input, ctx.players) as i8 as f32;
    let [left, right, down, up] = crate::controls::AIM.map(held);
    let pressed = seats.just_activated(seat, GameAction::Action1, ctx.input, ctx.players);
    let toggled = toggles && seats.is_local(seat);
    SeatInput {
        steer: seats.movement(seat, ctx.input, ctx.players),
        aim: Vec2::new(right - left, up - down),
        grip_pressed: pressed,
        grip_held: if toggled { gripping != pressed } else { held(GameAction::Action1) > 0.0 },
    }
}
