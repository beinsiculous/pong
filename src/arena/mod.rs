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
mod stick_handoff_tests;
#[cfg(test)]
mod stick_tests;
#[cfg(test)]
mod tests;
mod view;

use engine_core::prelude::*;

use crate::effects::{goal_explosion, paddle_hit_burst};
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
    pub(crate) playing: Option<ArenaMatch>,
}

#[derive(Default, Clone, Copy)]
pub(crate) struct SeatJawState {
    pub(crate) stick_closed: bool,
    pub(crate) stick_reengage: bool,
    pub(crate) reengage_aim: Option<Vec2>,
    pub(crate) button_reengage: bool,
    pub(crate) pending_flick_throw: Option<Vec2>,
    pub(crate) interrupted: bool,
    pub(crate) latch_owner: PressOwner,
    pub(crate) replacement_flick: Option<Vec2>,
}

pub(crate) struct ArenaMatch {
    rules: Arena,
    cast: ArenaCast,
    pub(crate) jaw_state: [SeatJawState; SEAT_COUNT],
    seconds_since_result: f32,
    /// What everyone was called when the match ended.
    result: Option<PartyResult>,
    /// Which tongs the computer had as the match ended: seats change hands afterwards.
    computers: [bool; SEAT_COUNT],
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

fn seat_color_vec(identities: &SeatIdentities, seat: usize) -> Vec4 {
    let color = identities.color(player(seat)).color();
    Vec4::new(color.r, color.g, color.b, 1.0)
}

/// What a phone is told about its place: its tong, and the side it plays for.
fn role_cue(identities: &SeatIdentities, guest: PlayerId, format: Format) -> RoomCue {
    let tong = TONG_NAMES[guest.index()];
    match format {
        Format::FreeForAll => identities.room_cue(guest, tong),
        Format::Teams => identities.room_cue(guest, &format!("{tong}, Team {}", team(guest.index()) + 1)),
    }
}

/// What a phone is told when the match is over. A pair has won together, not shared a win.
fn ending_cue(identities: &SeatIdentities, guest: PlayerId, format: Format, winners: &[usize], result: &PartyResult) -> RoomCue {
    if format == Format::Teams {
        let won = winners.contains(&guest.index());
        let team = winners.first().map_or(0, |&seat| team(seat)) + 1;
        return identities.room_cue(guest, &if won { "Your team wins".to_string() } else { format!("Team {team} wins") });
    }
    result.cue(identities, guest)
}

/// What a phone that arrives, returns or is known by something new is told: its place, or how the
/// match it missed ended.
fn arrival_cue(identities: &SeatIdentities, guest: PlayerId, playing: &ArenaMatch) -> RoomCue {
    let format = playing.rules.format;
    match (&playing.rules.winners, &playing.result) {
        (Some(winners), Some(result)) => ending_cue(identities, guest, format, winners, result),
        _ => role_cue(identities, guest, format),
    }
}

impl PongGame {
    pub(crate) fn start_arena(&mut self, ctx: &mut GameContext) {
        // The two-player board is put away whole: its patty would play on unseen.
        self.start_game(ctx.world);
        self.leave_arena_match(ctx.world);
        // The creator may have stood over the lobby while people came and went.
        self.arena.seats.update(ctx.input, ctx.players, false);
        let humans = self.human_seats();
        if let Some(players) = &mut self.wardrobe {
            players.begin_match(ctx, humans);
        }
        let rules = Arena::new(self.settings.chaos, self.settings.format, self.arena.match_number);
        self.arena.match_number = self.arena.match_number.wrapping_add(1);
        let cast = self.spawn_arena_cast(ctx.world, &rules);
        self.arena.playing = Some(ArenaMatch {
            rules,
            cast,
            jaw_state: [SeatJawState::default(); SEAT_COUNT],
            seconds_since_result: 0.0,
            result: None,
            computers: [false; SEAT_COUNT],
        });
        self.dress_tongs(ctx);
        self.state = GameState::Arena;
        self.music.restart(ctx);
        for guest in self.arena.seats.tell_everyone(ctx.identities) {
            ctx.emit_room_cue(&role_cue(ctx.identities, guest, self.settings.format));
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

    pub(crate) fn drop_interrupted_arena_grips(&mut self, ctx: &GameContext, frozen: bool) {
        let Some(playing) = &mut self.arena.playing else { return };
        for seat in 0..SEAT_COUNT {
            playing.jaw_state[seat].interrupted = false;
            let person = player(seat);
            let latched = crate::menu::jaws_toggle(ctx.settings) && playing.rules.tongs[seat].is_gripping()
                && !playing.jaw_state[seat].stick_closed;
            if frozen && !latched && self.arena.seats.is_local(person)
                && crate::interruption::wardrobe_retired_controls(ctx, person) {
                continue;
            }
            if !self.arena.seats.is_present(person) || !lost_grip(&self.arena.seats, person, ctx, latched.then_some(playing.jaw_state[seat].latch_owner)) {
                continue;
            }
            playing.jaw_state[seat] = SeatJawState { interrupted: true, ..Default::default() };
            let tong = &mut playing.rules.tongs[seat];
            if tong.is_gripping() {
                tong.jaws = sim::Jaws::Open;
            }
            for patty in &mut playing.rules.patties {
                if patty.state == (sim::PattyState::Held { seat }) {
                    patty.state = sim::PattyState::Loose;
                    patty.velocity = Vec2::ZERO;
                }
            }
        }
    }

    pub(crate) fn update_arena(&mut self, ctx: &mut GameContext) {
        self.arena.seats.update(ctx.input, ctx.players, false);
        let Some(playing) = &self.arena.playing else {
            self.reset_to_title(ctx.world);
            return;
        };
        for guest in self.arena.seats.to_tell(ctx.identities) {
            ctx.emit_room_cue(&arrival_cue(ctx.identities, guest, playing));
        }
        if playing.result.is_some() {
            self.update_arena_result(ctx);
            return;
        }
        if self.pause_holds(ctx, SEAT_COUNT) {
            return;
        }

        let toggles = crate::menu::jaws_toggle(ctx.settings);
        let Some(playing) = &mut self.arena.playing else { return };
        let seats = &self.arena.seats;
        let jaw_state = &mut playing.jaw_state;
        let inputs = std::array::from_fn(|seat| {
            let gripping = playing.rules.tongs[seat].is_gripping();
            let tong_aim = playing.rules.tongs[seat].aim;
            if !gripping {
                jaw_state[seat].stick_closed = false;
                jaw_state[seat].pending_flick_throw = None;
            }
            if !seats.is_present(player(seat)) {
                jaw_state[seat] = SeatJawState::default();
                return None;
            }
            Some(read_seat(
                seats,
                player(seat),
                gripping,
                tong_aim,
                &mut jaw_state[seat],
                toggles,
                ctx,
            ))
        });
        let events = playing.rules.step(ctx.delta_time, &inputs);
        let sheet = self.sheets.grips.sheet(crate::constants::TONG_LEFT.path);
        playing.cast.follow(ctx.world, &playing.rules, sheet, ctx.delta_time);
        self.dress_arena(ctx.world, ctx.identities);
        for event in events {
            self.show_arena_event(ctx, event);
        }
        let Some(playing) = &mut self.arena.playing else { return };
        if let Some(winners) = &playing.rules.winners {
            playing.computers = std::array::from_fn(|seat| !self.arena.seats.is_present(player(seat)));
            let result = PartyResult::new(ctx.identities, winners.iter().copied().map(player));
            // The host's own phone, if any, is the big screen.
            for guest in self.arena.seats.present().filter(|&guest| guest != PlayerId::P1) {
                ctx.emit_room_cue(&ending_cue(ctx.identities, guest, playing.rules.format, winners, &result));
            }
            playing.result = Some(result);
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

    /// The burst, the note and the phones' buzz each event has.
    fn show_arena_event(&mut self, ctx: &mut GameContext, event: ArenaEvent) {
        let Some(playing) = &self.arena.playing else { return };
        let (tongs, grills, format) = (playing.cast.tongs, playing.cast.grills, playing.rules.format);
        let theme = self.current_theme();
        let white = self.sheets.white;
        match event {
            ArenaEvent::Batted { seat, position } | ArenaEvent::Thrown { seat, position } | ArenaEvent::Knocked { by: seat, position, .. } => {
                let away = position - playing.rules.tongs[seat].position;
                self.music.hit(ctx, tongs[seat]);
                let burst = paddle_hit_burst(seat_color_vec(ctx.identities, seat), away.normalize_or_zero(), &theme, white);
                ctx.particles.spawn_burst(position, &burst);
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
                    ctx.particles.spawn_burst(position, &goal_explosion(seat_color_vec(ctx.identities, owner), &theme, white));
                    ctx.emit_room_cue(&RoomCue::haptic(player(owner), "score"));
                }
            }
        }
    }
}

fn lost_grip(seats: &PartySeats, seat: PlayerId, ctx: &GameContext, latch: Option<PressOwner>) -> bool {
    if seats.is_local(seat) && latch.is_some() {
        return crate::interruption::grip_lost(ctx, seat, latch);
    }
    seats.hold_interrupted(seat, GameAction::Action1, ctx.input, ctx.players)
}

/// What the person in `seat` asks for. With the Toggle jaws setting, one press at this machine
/// grips and the next throws; right-stick aiming always releases to throw.
fn read_seat(
    seats: &PartySeats,
    seat: PlayerId,
    gripping: bool,
    tong_aim: Vec2,
    jaw_state: &mut SeatJawState,
    toggles: bool,
    ctx: &GameContext,
) -> SeatInput {
    let toggled = toggles && seats.is_local(seat);
    if seats.is_local(seat) {
        if let Some(owner) = ctx.players.last_press_owner(seat, GameAction::Action1, ctx.input) {
            jaw_state.latch_owner = owner;
        }
    }
    if jaw_state.interrupted {
        let (press, flick) = ctx.players.replacement_presses(seat, GameAction::Action1, ctx.input, seats.is_local(seat));
        jaw_state.replacement_flick = flick.map(|aim| Vec2::from(aim).normalize_or_zero());
        jaw_state.stick_reengage = seats.is_aim_hold_active(seat, ctx.input, ctx.players);
        jaw_state.button_reengage = (toggled && press) || seats.is_active(seat, GameAction::Action1, ctx.input, ctx.players);
        return SeatInput { steer: seats.movement(seat, ctx.input, ctx.players), ..Default::default() };
    }
    if let Some(aim) = jaw_state.replacement_flick.take() {
        jaw_state.pending_flick_throw = Some(aim);
        jaw_state.stick_closed = true;
        return SeatInput {
            steer: seats.movement(seat, ctx.input, ctx.players), aim, grip_pressed: true, grip_held: true,
        };
    }
    let committed_flick_aim = jaw_state.pending_flick_throw.take();
    let button_down = seats.is_active(seat, GameAction::Action1, ctx.input, ctx.players);
    let was_button_down = seats.was_active(seat, GameAction::Action1, ctx.input, ctx.players);
    let raw_button_pressed = seats.just_activated(seat, GameAction::Action1, ctx.input, ctx.players);
    let raw_deferred_button = std::mem::take(&mut jaw_state.button_reengage);
    let deferred_aim = jaw_state.reengage_aim.take();
    let deferred_button = raw_deferred_button && (toggled || button_down);
    let button_pressed = raw_button_pressed || deferred_button;
    let stick_down = seats.is_aim_hold_active(seat, ctx.input, ctx.players);
    let stick_released = seats.aim_hold_just_released(seat, ctx.input, ctx.players);
    let held_across_stick_release =
        seats.is_held_across_aim_release(seat, GameAction::Action1, ctx.input, ctx.players);
    let continuous_hold =
        seats.is_combined_hold_continuous(seat, GameAction::Action1, ctx.input, ctx.players);
    let deferred_active = std::mem::take(&mut jaw_state.stick_reengage) && (stick_down || stick_released);
    let stick_pressed =
        seats.aim_hold_just_activated(seat, ctx.input, ctx.players) || deferred_active;

    let grip_holding = !toggled
        && committed_flick_aim.is_none()
        && continuous_hold;
    let release_hold_aim = (!toggled)
        .then(|| {
            seats.combined_hold_release_aim(
                seat,
                GameAction::Action1,
                crate::controls::AIM,
                crate::jaw::JAW_AXIS_DEAD_ZONE,
                ctx.input,
                ctx.players,
            )
        })
        .flatten();
    let releasing_stick_grip = gripping
        && !grip_holding
        && (committed_flick_aim.is_some()
            || (!toggled
                && ((jaw_state.stick_closed && (stick_released || !stick_down))
                    || (!jaw_state.stick_closed
                        && (was_button_down || release_hold_aim.is_some())))));
    let toggle_carry_replay = (toggled && gripping && committed_flick_aim.is_none()).then(|| {
        let opened_at_start = raw_deferred_button;
        let initial_state = if opened_at_start {
            (false, false)
        } else {
            (true, jaw_state.stick_closed)
        };
        let replay = seats.toggle_state_after_release(
            seat,
            GameAction::Action1,
            initial_state,
            ctx.input,
            ctx.players,
        );
        (opened_at_start, replay)
    });
    let toggle_opening = toggle_carry_replay
        .as_ref()
        .is_some_and(|&(opened_at_start, replay)| {
            opened_at_start || replay.first_open_serial.is_some()
        });
    let toggle_open_replay = (toggled && !gripping).then(|| {
        let initial_state = if deferred_active {
            (true, true)
        } else if deferred_button {
            (true, false)
        } else {
            (false, false)
        };
        let replay = seats.toggle_state_after_release(
            seat,
            GameAction::Action1,
            initial_state,
            ctx.input,
            ctx.players,
        );
        let single_frame_flick = !raw_deferred_button
            && !deferred_button
            && !stick_down
            && replay.first_stick_open;
        (replay, single_frame_flick)
    });
    let handoff_held = button_down && stick_released && held_across_stick_release;
    let stick_closing = stick_down || (!gripping && stick_pressed && !handoff_held);
    let hold_open_flick = !toggled && !gripping && stick_closing && !stick_down;
    let scheduling_open_flick = hold_open_flick
        || toggle_open_replay.is_some_and(|(_, flick)| flick);
    let release_aim = || seats.fresh_release_aim(
        seat, crate::controls::AIM, crate::jaw::JAW_AXIS_DEAD_ZONE, ctx.input, ctx.players,
    );
    let current_aim = seats.aim(
        seat,
        crate::controls::AIM,
        crate::jaw::JAW_AXIS_DEAD_ZONE,
        ctx.input,
        ctx.players,
    );
    let aim = if releasing_stick_grip {
        if let Some(flick_aim) = committed_flick_aim {
            flick_aim
        } else if !toggled {
            release_hold_aim.unwrap_or(Vec2::ZERO)
        } else {
            Vec2::ZERO
        }
    } else if toggle_opening {
        if let Some(&(_, replay)) = toggle_carry_replay.as_ref() {
            if let Some(open_serial) = replay.first_open_serial {
                let open_aim = seats.aim_at_serial(
                    seat,
                    open_serial,
                    crate::controls::AIM,
                    crate::jaw::JAW_AXIS_DEAD_ZONE,
                    ctx.input,
                    ctx.players,
                );
                if open_aim != Vec2::ZERO {
                    open_aim
                } else if replay.first_stick_open {
                    release_aim()
                        .unwrap_or(Vec2::ZERO)
                } else {
                    Vec2::ZERO
                }
            } else {
                Vec2::ZERO
            }
        } else {
            Vec2::ZERO
        }
    } else if scheduling_open_flick {
        let flick_release_aim = if toggled {
            toggle_open_replay
                .as_ref()
                .and_then(|(replay, _)| replay.first_open_serial)
                .map(|open_serial| {
                    seats.aim_at_serial(
                        seat,
                        open_serial,
                        crate::controls::AIM,
                        crate::jaw::JAW_AXIS_DEAD_ZONE,
                        ctx.input,
                        ctx.players,
                    )
                })
                .filter(|vector| *vector != Vec2::ZERO)
                .or_else(release_aim)
        } else {
            release_hold_aim.or_else(release_aim)
        };
        flick_release_aim
            .filter(|vector| *vector != Vec2::ZERO)
            .unwrap_or_else(|| {
                if current_aim != Vec2::ZERO {
                    current_aim
                } else if deferred_active {
                    deferred_aim.unwrap_or(Vec2::ZERO)
                } else {
                    Vec2::ZERO
                }
            })
    } else if current_aim != Vec2::ZERO {
        current_aim
    } else if deferred_active || deferred_button {
        deferred_aim.unwrap_or(Vec2::ZERO)
    } else if stick_released && !stick_down {
        release_aim()
            .unwrap_or(Vec2::ZERO)
    } else {
        Vec2::ZERO
    };
    let effective_flick_aim = if aim != Vec2::ZERO { aim } else { tong_aim };

    let (grip_pressed, grip_held) = if releasing_stick_grip {
        jaw_state.stick_closed = false;
        if toggled {
            let replay = seats.toggle_state_after_release(
                seat,
                GameAction::Action1,
                (raw_deferred_button, false),
                ctx.input,
                ctx.players,
            );
            jaw_state.stick_reengage = replay.closed && replay.stick_closed;
            jaw_state.button_reengage = replay.closed && !replay.stick_closed;
            jaw_state.reengage_aim = replay
                .closed
                .then_some(current_aim)
                .filter(|vector| *vector != Vec2::ZERO);
        } else {
            jaw_state.stick_reengage = stick_down;
            jaw_state.reengage_aim = stick_down
                .then_some(current_aim)
                .filter(|vector| *vector != Vec2::ZERO);
            jaw_state.button_reengage = button_down;
        }
        (false, false)
    } else if let Some((_, replay)) = toggle_carry_replay {
        if toggle_opening {
            jaw_state.stick_closed = false;
            jaw_state.stick_reengage = replay.closed && replay.stick_closed;
            jaw_state.button_reengage = replay.closed && !replay.stick_closed;
            jaw_state.reengage_aim = replay
                .closed
                .then_some(current_aim)
                .filter(|vector| *vector != Vec2::ZERO);
            (false, false)
        } else {
            jaw_state.stick_closed = replay.stick_closed;
            (false, replay.closed)
        }
    } else if let Some((replay, single_frame_flick)) = toggle_open_replay {
        if single_frame_flick {
            jaw_state.stick_closed = true;
            jaw_state.pending_flick_throw = Some(effective_flick_aim);
            jaw_state.button_reengage = replay.closed && !replay.stick_closed;
            (true, true)
        } else {
            jaw_state.stick_closed = replay.stick_closed;
            (replay.closed, replay.closed)
        }
    } else {
        jaw_state.stick_closed = stick_closing;
        if hold_open_flick {
            jaw_state.pending_flick_throw = Some(effective_flick_aim);
        }
        (button_pressed || (!gripping && stick_pressed), button_down || stick_closing)
    };

    SeatInput {
        steer: seats.movement(seat, ctx.input, ctx.players),
        aim,
        grip_pressed,
        grip_held,
    }
}
