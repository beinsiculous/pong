//! The four-player arena: one tong on each side of a square, and the last with a life left wins.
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
use sim::{Arena, ArenaEvent, SeatInput, OUTWARD, SEAT_COUNT};
use view::ArenaCast;

/// How long a result stays up before a press may start the next match, so the press that was
/// meant for the last patty does not skip it.
const RESULT_SECONDS: f32 = 1.0;

/// A seat's tong by its place, as its phone is told it. Cues are English on every phone.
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
    /// Whether the one winner was the CPU, as the match ended: seats change hands afterwards.
    cpu_won: bool,
}

impl Default for ArenaMode {
    fn default() -> Self {
        Self { seats: PartySeats::new(SEAT_COUNT), match_number: 0, playing: None }
    }
}

impl ArenaMode {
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

/// What a phone that arrives, or returns, is told: its tong, or how the match it missed ended.
fn arrival_cue(guest: PlayerId, winners: Option<&[usize]>) -> RoomCue {
    match winners {
        Some(winners) => result_cue(guest, &winners.iter().copied().map(player).collect::<Vec<_>>()),
        None => seat_cue(guest, TONG_NAMES[guest.index()]),
    }
}

impl PongGame {
    pub(crate) fn start_arena(&mut self, ctx: &mut GameContext) {
        // The two-player board is put away whole: its patty would play on unseen.
        self.start_game(ctx.world);
        self.leave_arena_match(ctx.world);
        let rules = Arena::new(self.settings.chaos, self.arena.match_number);
        self.arena.match_number = self.arena.match_number.wrapping_add(1);
        let cast = self.spawn_arena_cast(ctx.world, &rules);
        self.arena.playing = Some(ArenaMatch { rules, cast, seconds_since_result: 0.0, cpu_won: false });
        self.state = GameState::Arena;
        self.music.restart(ctx);
        for guest in self.arena.seats.present() {
            ctx.emit_room_cue(&seat_cue(guest, TONG_NAMES[guest.index()]));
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
            ctx.emit_room_cue(&arrival_cue(guest, playing.rules.winners.as_deref()));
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
                .then(|| read_seat(seats, player(seat), playing.rules.is_holding(seat), toggles, ctx))
        });
        let events = playing.rules.step(ctx.delta_time, &inputs);
        playing.cast.follow(ctx.world, &playing.rules);
        for event in events {
            self.show_arena_event(ctx, event);
        }
        if let Some(winners) = self.arena.playing.as_ref().and_then(|playing| playing.rules.winners.clone()) {
            let winners: Vec<PlayerId> = winners.into_iter().map(player).collect();
            if let (Some(playing), [winner]) = (&mut self.arena.playing, winners.as_slice()) {
                playing.cpu_won = !self.arena.seats.is_present(*winner);
            }
            for cue in result_cues(&self.arena.seats, &winners) {
                ctx.emit_room_cue(&cue);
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
        let theme = self.current_theme();
        let white = self.sheets.white;
        let tong = |game: &Self, seat: usize| game.arena.playing.as_ref().map(|playing| playing.cast.tongs[seat]);
        match event {
            ArenaEvent::Batted { seat, position } | ArenaEvent::Thrown { seat, position } => {
                if let Some(tong) = tong(self, seat) {
                    self.music.hit(ctx, tong);
                }
                let burst = paddle_hit_burst(seat_color_vec(seat), -OUTWARD[seat], &theme, white);
                ctx.particles.spawn_burst(position, &burst);
                ripple_grid(ctx.world, position, crate::constants::HIT_RIPPLE_STRENGTH, crate::constants::HIT_RIPPLE_RADIUS);
            }
            ArenaEvent::Caught { seat } => {
                if let Some(tong) = tong(self, seat) {
                    self.music.hit(ctx, tong);
                }
            }
            ArenaEvent::LifeLost { seat, scorer, position } => {
                self.music.goal(ctx);
                ctx.particles.spawn_burst(position, &goal_explosion(seat_color_vec(seat), &theme, white));
                if let Some(tong) = tong(self, seat) {
                    set_clip_state(ctx.world, tong, &tong_state(TONG_SCORED_ON, Facing::Up));
                }
                ctx.emit_room_cue(&RoomCue::haptic(player(seat), "hit"));
                if let Some(scorer) = scorer {
                    ctx.emit_room_cue(&RoomCue::haptic(player(scorer), "score"));
                }
            }
            ArenaEvent::Eliminated { seat } => {
                ctx.emit_room_cue(&RoomCue::haptic(player(seat), "eliminate"));
            }
        }
    }
}

/// What the person in `seat` asks for. With the Toggle jaws setting, one press at this machine
/// grips and the next throws.
fn read_seat(seats: &PartySeats, seat: PlayerId, holding: bool, toggles: bool, ctx: &GameContext) -> SeatInput {
    let held = |action| seats.is_active(seat, action, ctx.input, ctx.players) as i8 as f32;
    let [left, right, down, up] = crate::controls::AIM.map(held);
    let pressed = seats.just_activated(seat, GameAction::Action1, ctx.input, ctx.players);
    let toggled = toggles && seats.is_local(seat);
    SeatInput {
        steer: seats.movement(seat, ctx.input, ctx.players),
        aim: Vec2::new(right - left, up - down),
        grip_pressed: pressed,
        grip_held: if toggled { holding && !pressed } else { held(GameAction::Action1) > 0.0 },
    }
}
