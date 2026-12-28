use super::*;

const FRAME: f32 = 1.0 / 60.0;
const IDLE: SeatInput = SeatInput { steer: Vec2::ZERO, aim: Vec2::ZERO, grip_pressed: false, grip_held: false };
const GRIP: SeatInput = SeatInput { grip_pressed: true, grip_held: true, ..IDLE };
const HOLD: SeatInput = SeatInput { grip_held: true, ..IDLE };
const STILL: [Option<SeatInput>; SEAT_COUNT] = [Some(IDLE); SEAT_COUNT];

fn arena(format: Format) -> Arena {
    let mut arena = Arena::new(ChaosMode::Normal, format, 0);
    arena.seconds = OPENING_SECONDS;
    arena
}

fn loose(position: Vec2, velocity: Vec2) -> Patty {
    Patty { position, velocity, state: PattyState::Loose, ..Patty::serving(0.0) }
}

/// Only `seat` asks for something.
fn only(seat: usize, input: SeatInput) -> [Option<SeatInput>; SEAT_COUNT] {
    let mut inputs = STILL;
    inputs[seat] = Some(input);
    inputs
}

fn points(arena: &Arena) -> [u32; SEAT_COUNT] {
    arena.tongs.map(|tong| tong.points)
}

/// `seat` holds the patty in the middle of the court, past its grace, the others at their starts.
fn carrying(format: Format, seat: usize) -> Arena {
    let mut arena = arena(format);
    let toward = OUTWARD[format.grill_side(seat)];
    arena.tongs[seat] = Tong { position: -toward * GRIP_REACH, aim: toward, jaws: Jaws::Holding, ..arena.tongs[seat] };
    arena.patties = vec![Patty { state: PattyState::Held { seat }, ..loose(Vec2::ZERO, Vec2::ZERO) }];
    arena
}

#[test]
fn every_grill_pays_its_owner_whoever_puts_the_patty_there() {
    for (format, expected) in [
        (Format::FreeForAll, [[0, 1, 0, 0], [1, 0, 0, 0], [0, 0, 0, 1], [0, 0, 1, 0]]),
        (Format::Teams, [[0, 1, 0, 1], [1, 0, 1, 0], [0; 4], [0; 4]]),
    ] {
        for (side, owners) in expected.into_iter().enumerate() {
            let mut arena = arena(format);
            // Past the tong that starts there, which lets it through its open jaws.
            arena.patties = vec![loose(OUTWARD[side] * (GRATE_DISTANCE - 1.0), OUTWARD[side] * 300.0)];
            let events = arena.step(FRAME, &STILL);
            assert_eq!(points(&arena), owners, "{format:?}, side {side}");
            let scored = owners != [0; 4];
            assert_eq!(matches!(events[..], [ArenaEvent::Scored { side: at, .. }] if at == side), scored);
            assert_eq!(matches!(arena.patties[0].state, PattyState::Serving { .. }), scored);
        }
    }
}

#[test]
fn nobody_scores_on_the_side_they_start_from() {
    for format in Format::ALL {
        for seat in 0..SEAT_COUNT {
            assert_ne!(format.grill_side(seat), seat);
        }
    }
    assert!(Format::Teams.are_allies(0, 2) && Format::Teams.are_allies(1, 3) && !Format::Teams.are_allies(0, 1));
    assert!(!Format::FreeForAll.are_allies(0, 2));
}

#[test]
fn a_carrier_walks_the_patty_home_for_a_point_and_lets_go_of_it() {
    for format in Format::ALL {
        for seat in 0..SEAT_COUNT {
            let mut arena = carrying(format, seat);
            let side = format.grill_side(seat);
            for (other, tong) in arena.tongs.iter_mut().enumerate() {
                if other != seat {
                    tong.position = -OUTWARD[side] * TONG_LIMIT;
                }
            }
            let inputs = only(seat, SeatInput { steer: OUTWARD[side], ..HOLD });
            for _ in 0..90 {
                arena.step(FRAME, &inputs);
            }
            assert_eq!(arena.tongs[seat].points, 1, "{format:?}, seat {seat}");
            assert!(!arena.is_holding(seat));
        }
    }
}

#[test]
fn a_press_catches_what_comes_within_reach_and_letting_go_throws_where_it_aims() {
    for seat in 0..SEAT_COUNT {
        let mut arena = arena(Format::FreeForAll);
        let start = arena.tongs[seat];
        arena.patties = vec![loose(start.position + start.aim * 110.0, -start.aim * 300.0)];
        arena.step(FRAME, &only(seat, GRIP));
        for _ in 0..12 {
            arena.step(FRAME, &only(seat, HOLD));
        }
        assert_eq!(arena.patties[0].holder(), Some(seat), "pressed before it came, caught when it did");
        let events = arena.step(FRAME, &only(seat, SeatInput { aim: along(seat), ..IDLE }));
        assert!(matches!(events[..], [ArenaEvent::Thrown { .. }]));
        assert!(arena.patties[0].velocity.distance(along(seat) * THROW_SPEED) < 0.01);
    }
}

#[test]
fn a_jaw_held_shut_bats_and_an_open_one_lets_the_patty_through() {
    for jaws in [Jaws::Shut, Jaws::Open] {
        let mut arena = arena(Format::FreeForAll);
        arena.tongs[0] = Tong { position: Vec2::ZERO, aim: Vec2::Y, jaws, ..arena.tongs[0] };
        arena.patties = vec![loose(Vec2::new(40.0, 10.0), Vec2::NEG_X * 300.0)];
        let input = if jaws == Jaws::Shut { HOLD } else { IDLE };
        let mut hits = 0;
        for _ in 0..12 {
            hits += arena.step(FRAME, &only(0, input)).iter().filter(|event| matches!(event, ArenaEvent::Batted { seat: 0, .. })).count();
        }
        let velocity = arena.patties[0].velocity;
        if jaws == Jaws::Shut {
            assert_eq!(hits, 1);
            assert!(velocity.x > 0.0 && (velocity.length() - 300.0 * HIT_SPEED_UP).abs() < 0.01);
        } else {
            assert_eq!((hits, velocity), (0, Vec2::NEG_X * 300.0));
        }
    }
}

#[test]
fn a_carriers_shut_tong_bats_the_other_patty() {
    let mut arena = carrying(Format::FreeForAll, 0);
    arena.patties.push(loose(Vec2::new(-GRIP_REACH, 30.0), Vec2::NEG_Y * 300.0));
    let events = arena.step(FRAME, &only(0, HOLD));
    assert!(matches!(events[..], [ArenaEvent::Batted { seat: 0, .. }]), "{events:?}");
    assert!(arena.is_holding(0) && arena.patties[1].velocity.y > 0.0);
}

#[test]
fn a_turn_and_a_throw_in_one_frame_leave_from_the_turned_tips() {
    let mut arena = carrying(Format::FreeForAll, 0);
    arena.step(FRAME, &only(0, SeatInput { aim: Vec2::NEG_X, ..SeatInput::default() }));
    let patty = arena.patties[0];
    assert!(patty.position.x < arena.tongs[0].position.x - GRIP_REACH + 1.0, "{patty:?}");
    assert!(patty.velocity.x < 0.0);
}

#[test]
fn the_computer_does_not_take_a_held_patty_while_it_reaches_for_a_loose_one() {
    let mut arena = carrying(Format::FreeForAll, 0);
    let held = arena.patties[0].position;
    arena.tongs[1].position = held + Vec2::X * GRIP_REACH;
    arena.tongs[1].aim = Vec2::NEG_X;
    arena.tongs[1].jaws = Jaws::Snapping { left: SNAP_SECONDS };
    arena.patties.push(loose(held + Vec2::X * (GRIP_RADIUS - 1.0), Vec2::ZERO));
    let mut events = Vec::new();
    arena.catch_patties(&[true, false, true, true], &mut events);
    assert_eq!((arena.patties[0].holder(), arena.patties[1].holder()), (Some(0), Some(1)));
}

#[test]
fn a_carriers_point_does_not_open_its_jaws_before_the_other_patty_has_moved() {
    let paths = [false, true].map(|swapped| {
        let mut arena = carrying(Format::FreeForAll, 0);
        arena.tongs[0].position = Vec2::X * (GRATE_DISTANCE - GRIP_REACH - 1.0);
        arena.tongs[1].position = Vec2::new(-150.0, 150.0);
        let beside = arena.tongs[0].position + Vec2::new(GRIP_REACH / 2.0, 24.0);
        arena.patties.push(loose(beside, Vec2::NEG_Y * 400.0));
        if swapped {
            arena.patties.swap(0, 1);
        }
        arena.step(FRAME, &only(0, SeatInput { steer: Vec2::X, ..HOLD }));
        assert_eq!(arena.tongs[0].points, 1);
        assert!(!arena.is_holding(0));
        arena.patties[usize::from(!swapped)].velocity
    });
    assert_eq!(paths[0], paths[1]);
    assert!(paths[0].y > 0.0, "the shut tong batted it: {paths:?}");
}

#[test]
fn a_rival_who_runs_into_a_carrier_knocks_the_patty_loose_and_a_partner_does_not() {
    for (format, other, knocks) in [(Format::FreeForAll, 1, true), (Format::FreeForAll, 2, true), (Format::Teams, 1, true), (Format::Teams, 2, false)] {
        let mut arena = carrying(format, 0);
        arena.tongs[other].position = Vec2::new(5.0, -10.0);
        let events = arena.step(FRAME, &only(0, HOLD));
        if !knocks {
            assert!(events.is_empty() && arena.is_holding(0), "partners pass");
            continue;
        }
        assert!(matches!(events[..], [ArenaEvent::Knocked { seat: 0, by, .. }] if by == other), "{events:?}");
        let velocity = arena.patties[0].velocity;
        assert!((velocity.length() - RALLY_SPEED).abs() < 0.01);
        assert!(velocity.x < 0.0 && velocity.y > 0.0, "away from its grill and from the blow: {velocity:?}");
        // Neither can grip again until the jolt passes, whatever they press.
        for _ in 0..(KNOCK_STUN_SECONDS / FRAME) as u32 - 1 {
            let mut inputs = only(0, GRIP);
            inputs[other] = Some(GRIP);
            arena.step(FRAME, &inputs);
            assert!(!arena.tongs[0].is_gripping() && !arena.tongs[other].is_gripping());
        }
        assert!(!arena.tongs[0].body().touches(arena.tongs[other].body()), "and it throws them clear of each other");
    }
}

#[test]
fn either_of_two_rivals_at_the_same_distance_may_be_the_one_who_struck() {
    let mut struck_by = [0; SEAT_COUNT];
    let mut arena = carrying(Format::FreeForAll, 0);
    for _ in 0..40 {
        let mut again = arena.clone();
        let middle = again.tongs[0].position;
        for (seat, side) in [(1, 1.0), (3, -1.0)] {
            again.tongs[seat].position = middle + Vec2::Y * 12.0 * side;
            again.tongs[seat].aim = Vec2::X;
        }
        let mut events = Vec::new();
        again.knock_patties_loose(&mut events);
        let [ArenaEvent::Knocked { by, .. }] = events[..] else { panic!("{events:?}") };
        struck_by[by] += 1;
        arena.roll();
    }
    assert!(struck_by[1] > 5 && struck_by[3] > 5, "{struck_by:?}");
}

#[test]
fn a_fresh_grip_can_be_neither_knocked_nor_stolen_and_a_partner_never_steals() {
    let mut arena = carrying(Format::FreeForAll, 0);
    arena.tongs[0].grace = STEAL_GRACE;
    arena.tongs[1].position = Vec2::new(30.0, 0.0);
    arena.step(FRAME, &only(0, HOLD));
    assert!(arena.is_holding(0));

    for (format, thief, steals) in [(Format::FreeForAll, 1, true), (Format::Teams, 2, false)] {
        let mut arena = carrying(format, 0);
        arena.tongs[thief] = Tong { position: Vec2::new(45.0, 45.0), aim: Vec2::NEG_ONE.normalize(), ..arena.tongs[thief] };
        let mut inputs = only(0, HOLD);
        inputs[thief] = Some(GRIP);
        arena.step(FRAME, &inputs);
        assert_eq!(arena.is_holding(thief), steals, "{format:?}");
        assert_eq!(arena.is_holding(0), !steals);
    }
}

#[test]
fn two_carriers_who_collide_both_lose_their_patties() {
    let mut arena = carrying(Format::FreeForAll, 0);
    arena.tongs[1] = Tong { position: Vec2::new(30.0, 0.0), aim: Vec2::NEG_X, jaws: Jaws::Holding, ..arena.tongs[1] };
    arena.patties.push(Patty { state: PattyState::Held { seat: 1 }, ..loose(Vec2::ZERO, Vec2::ZERO) });
    let mut inputs = only(0, HOLD);
    inputs[1] = Some(HOLD);
    let events = arena.step(FRAME, &inputs);
    assert_eq!(events.iter().filter(|event| matches!(event, ArenaEvent::Knocked { .. })).count(), 2);
    assert!(arena.patties.iter().all(|patty| patty.state == PattyState::Loose));
}

#[test]
fn a_carrier_struck_by_one_still_in_its_grace_loses_only_its_own() {
    let mut arena = carrying(Format::FreeForAll, 0);
    arena.tongs[1] = Tong { position: Vec2::new(30.0, 0.0), aim: Vec2::NEG_X, jaws: Jaws::Holding, grace: STEAL_GRACE, ..arena.tongs[1] };
    arena.patties.push(Patty { state: PattyState::Held { seat: 1 }, ..loose(Vec2::ZERO, Vec2::ZERO) });
    let mut inputs = only(0, HOLD);
    inputs[1] = Some(HOLD);
    arena.step(FRAME, &inputs);
    assert!(!arena.is_holding(0) && arena.is_holding(1));
    assert_eq!(arena.patties[1].holder(), Some(1));
}

#[test]
fn the_points_and_the_lead_win_and_a_tie_plays_on() {
    let mut arena = arena(Format::FreeForAll);
    arena.tongs[0].points = ARENA_POINTS - 1;
    arena.tongs[1].points = ARENA_POINTS - 1;
    let onto = |side: usize| loose(OUTWARD[side] * (GRATE_DISTANCE - 1.0), OUTWARD[side] * 300.0);
    arena.patties = vec![onto(0), onto(1)];
    arena.step(FRAME, &STILL);
    assert_eq!(points(&arena), [ARENA_POINTS, ARENA_POINTS, 0, 0]);
    assert_eq!(arena.winners, None);
    arena.patties = vec![onto(1)];
    arena.step(FRAME, &STILL);
    assert_eq!(arena.winners, Some(vec![0]));
    assert!(arena.step(FRAME, &STILL).is_empty(), "and the match stops");

    let mut arena = self::arena(Format::Teams);
    for seat in [1, 3] {
        arena.tongs[seat].points = ARENA_POINTS - 1;
    }
    arena.patties = vec![onto(0)];
    arena.step(FRAME, &STILL);
    assert_eq!(arena.winners, Some(vec![1, 3]));
}

#[test]
fn an_untouched_serve_reaches_no_grill_first_and_every_side_gets_its_turn() {
    for number in 0..40 {
        let mut arena = Arena::new(ChaosMode::Normal, Format::FreeForAll, number);
        let first = arena.served;
        let patty = arena.serve();
        let to_rail = PATTY_LIMIT / patty.velocity.abs().max_element();
        assert!((patty.velocity.abs().min_element() * to_rail) > GRATE_HALF_WIDTH, "{patty:?}");
        let served: std::collections::BTreeSet<usize> = (0..SEAT_COUNT).map(|_| { arena.serve(); arena.served }).collect();
        assert_eq!((served.len(), first), (SEAT_COUNT, number as usize % SEAT_COUNT));
    }
}

#[test]
fn an_untouched_patty_is_served_again() {
    let mut arena = arena(Format::FreeForAll);
    let at_the_grill = Patty { idle_seconds: IDLE_PATTY_SECONDS, ..loose(Vec2::X * (GRATE_DISTANCE - 1.0), Vec2::X * 300.0) };
    arena.patties = vec![at_the_grill];
    arena.step(FRAME, &STILL);
    assert_eq!(arena.tongs[0].points, 1, "but not off a grill it just reached");

    arena.patties = vec![loose(Vec2::ZERO, Vec2::ZERO)];
    for _ in 0..(IDLE_PATTY_SECONDS / FRAME) as u32 + 2 {
        arena.step(FRAME, &STILL);
    }
    assert!(matches!(arena.patties[0].state, PattyState::Serving { .. }));
}

#[test]
fn a_person_can_reach_every_corner_and_no_further() {
    let mut arena = arena(Format::FreeForAll);
    for _ in 0..90 {
        arena.step(FRAME, &[Some(SeatInput { steer: Vec2::ONE, ..IDLE }); SEAT_COUNT]);
    }
    assert!(arena.tongs.iter().all(|tong| tong.position == Vec2::splat(TONG_LIMIT)));
}

/// Whole matches between four computers: they end, no seat or team is favored, and nothing leaves
/// the court or is held by two.
#[test]
fn four_computers_always_finish_and_no_seat_is_favored() {
    for format in Format::ALL {
        let mut wins = [0; SEAT_COUNT];
        let (mut longest, mut total, mut knocks) = (0.0_f32, 0.0, 0);
        const MATCHES: u32 = 200;
        for number in 0..MATCHES {
            let mut arena = Arena::new(ChaosMode::ALL[number as usize % 4], format, number / 4);
            let mut seconds = 0.0;
            while arena.winners.is_none() {
                let events = arena.step(FRAME, &[None; SEAT_COUNT]);
                knocks += events.iter().filter(|event| matches!(event, ArenaEvent::Knocked { .. })).count();
                seconds += FRAME;
                assert!(seconds < 600.0, "{format:?} match {number} never ends: {:?}", points(&arena));
                for patty in &arena.patties {
                    assert!(patty.position.abs().max_element() <= PATTY_LIMIT + 0.01, "{patty:?}");
                    assert!(patty.velocity.length() <= MAX_PATTY_SPEED * INSANE_PACE + 0.1);
                }
                for seat in 0..SEAT_COUNT {
                    let held = arena.patties.iter().filter(|patty| patty.holder() == Some(seat)).count();
                    assert_eq!(held, usize::from(arena.is_holding(seat)));
                }
            }
            longest = longest.max(seconds);
            total += seconds;
            for &seat in arena.winners.as_ref().unwrap() {
                wins[seat] += 1;
            }
        }
        println!("{format:?}: wins {wins:?}, average {:.0} s, longest {longest:.0} s, {:.1} knocks a match", total / MATCHES as f32, knocks as f32 / MATCHES as f32);
        let fair = if format == Format::Teams { 70..=130 } else { 25..=80 };
        assert!(wins.iter().all(|won| fair.contains(won)), "{format:?}: {wins:?}");
        assert!(knocks > 0);
    }
}

#[test]
fn a_shut_tong_can_bat_a_patty_dropped_at_rest() {
    let mut arena = carrying(Format::FreeForAll, 0);
    arena.patties.push(loose(Vec2::new(-GRIP_REACH, 25.0), Vec2::ZERO));
    let events = arena.step(FRAME, &only(0, HOLD));
    assert!(matches!(events[..], [ArenaEvent::Batted { seat: 0, .. }]), "{events:?}");
    assert!(arena.patties[1].velocity.y > 0.0);
}
