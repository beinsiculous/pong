use super::*;

const FRAME: f32 = 1.0 / 60.0;
const STILL: Option<SeatInput> = Some(SeatInput { steer: Vec2::ZERO, aim: Vec2::ZERO, grip_pressed: false, grip_held: false });

fn arena() -> Arena {
    let mut arena = Arena::new(ChaosMode::Normal, 0);
    arena.seconds = OPENING_SECONDS;
    arena
}

/// A patty about to reach `seat`'s bat plane, `across` from the middle of the counter.
fn incoming(seat: usize, across: f32) -> Patty {
    Patty {
        position: OUTWARD[seat] * (CONTACT_DISTANCE - 1.0) + along(seat) * across,
        velocity: OUTWARD[seat] * 300.0,
        state: PattyState::Flying,
        ..Patty::serving(0.0)
    }
}

/// A patty past `seat`'s bat, which leaves the court on the next frame.
fn past(seat: usize) -> Patty {
    Patty { position: OUTWARD[seat] * (ARENA_HALF - 1.0), ..incoming(seat, 0.0) }
}

fn lives(arena: &Arena) -> [u32; SEAT_COUNT] {
    arena.bats.map(|bat| bat.lives)
}

#[test]
fn every_seat_bats_the_same_way_in_its_own_terms() {
    for (seat, outward) in OUTWARD.into_iter().enumerate() {
        for across in [-40.0, 0.0, 40.0] {
            let mut arena = arena();
            arena.patties = vec![incoming(seat, across)];
            let events = arena.step(FRAME, &[STILL; SEAT_COUNT]);
            assert!(matches!(events[..], [ArenaEvent::Batted { seat: by, .. }] if by == seat), "{events:?}");
            let velocity = arena.patties[0].velocity;
            assert!(velocity.dot(outward) < 0.0, "sent back into the court");
            assert_eq!(velocity.dot(along(seat)).partial_cmp(&0.0), across.partial_cmp(&0.0), "the end that hits it aims it");
            assert!((velocity.length() - 300.0 * HIT_SPEED_UP).abs() < 0.01);
        }
    }
}

#[test]
fn a_patty_past_a_tong_costs_that_seat_one_life_and_is_served_again() {
    for seat in 0..SEAT_COUNT {
        let mut arena = arena();
        arena.patties = vec![Patty { last_touch: Some((seat + 1) % SEAT_COUNT), ..past(seat) }];
        let events = arena.step(FRAME, &[STILL; SEAT_COUNT]);
        assert!(matches!(events[..], [ArenaEvent::LifeLost { seat: by, scorer: Some(_), .. }] if by == seat));
        let mut expected = [ARENA_LIVES; SEAT_COUNT];
        expected[seat] -= 1;
        assert_eq!(lives(&arena), expected);
        assert!(matches!(arena.patties[0].state, PattyState::Serving { .. }));
    }
}

#[test]
fn the_last_seat_with_a_life_wins_and_the_match_stops() {
    let mut arena = arena();
    for seat in [0, 3] {
        arena.bats[seat].lives = 0;
    }
    arena.bats[2].lives = 1;
    arena.patties = vec![past(2)];
    let events = arena.step(FRAME, &[STILL; SEAT_COUNT]);
    assert!(events.contains(&ArenaEvent::Eliminated { seat: 2 }));
    assert_eq!(arena.winners, Some(vec![1]));
    assert!(arena.step(FRAME, &[STILL; SEAT_COUNT]).is_empty());
}

#[test]
fn an_elimination_leaves_a_rail_and_the_match_goes_on() {
    let mut arena = arena();
    arena.bats[0].lives = 1;
    arena.patties = vec![past(0)];
    arena.step(FRAME, &[STILL; SEAT_COUNT]);
    assert_eq!(arena.winners, None);

    arena.patties = vec![past(0)];
    let events = arena.step(FRAME, &[STILL; SEAT_COUNT]);
    assert!(events.is_empty(), "a sealed counter costs nobody a life: {events:?}");
    let patty = arena.patties[0];
    assert!(patty.velocity.x > 0.0);
    assert!(patty.velocity.y.abs() >= 300.0 * LEAST_CROSS_SHARE * 0.9, "it leaves the rail at a slant");
}

#[test]
fn the_last_two_out_in_one_frame_share_the_win_in_either_patty_order() {
    for order in [[1, 2], [2, 1]] {
        let mut arena = arena();
        for (seat, bat) in arena.bats.iter_mut().enumerate() {
            bat.lives = u32::from(order.contains(&seat));
        }
        arena.patties = order.map(past).to_vec();
        let events = arena.step(FRAME, &[STILL; SEAT_COUNT]);
        assert_eq!(events.iter().filter(|event| matches!(event, ArenaEvent::Eliminated { .. })).count(), 2);
        assert_eq!(arena.winners, Some(vec![1, 2]));
    }
}

#[test]
fn two_patties_past_one_seat_in_one_frame_cost_two_lives() {
    let mut arena = arena();
    arena.patties = vec![past(3), past(3)];
    arena.step(FRAME, &[STILL; SEAT_COUNT]);
    assert_eq!(lives(&arena), [5, 5, 5, 3]);
}

#[test]
fn a_press_catches_and_letting_go_throws_faster_where_it_was_aimed() {
    for seat in 0..SEAT_COUNT {
        let mut arena = arena();
        arena.patties = vec![Patty { position: OUTWARD[seat] * (CONTACT_DISTANCE - 50.0), ..incoming(seat, 0.0) }];
        let mut inputs = [STILL; SEAT_COUNT];
        inputs[seat] = Some(SeatInput { grip_pressed: true, grip_held: true, ..SeatInput::default() });
        arena.step(FRAME, &inputs);
        inputs[seat] = Some(SeatInput { grip_held: true, aim: along(seat), ..SeatInput::default() });
        for _ in 0..20 {
            arena.step(FRAME, &inputs);
        }
        assert_eq!(arena.patties[0].state, PattyState::Held { seat }, "pressed before it came, caught when it did");

        inputs[seat] = Some(SeatInput { aim: along(seat), ..SeatInput::default() });
        let events = arena.step(FRAME, &inputs);
        assert!(matches!(events[..], [ArenaEvent::Thrown { .. }]));
        let velocity = arena.patties[0].velocity;
        assert!((velocity.length() - 300.0 * THROW_SPEED_UP).abs() < 0.01);
        assert!(velocity.dot(along(seat)) > 0.0 && velocity.dot(OUTWARD[seat]) < 0.0);
    }
}

#[test]
fn a_held_patty_throws_itself_and_a_late_press_catches_nothing() {
    let mut arena = arena();
    arena.patties = vec![incoming(0, 0.0)];
    arena.bats[0].jaws = Jaws::Snapping { left: SNAP_SECONDS };
    let holding = [Some(SeatInput { grip_held: true, ..SeatInput::default() }), STILL, STILL, STILL];
    arena.step(FRAME, &holding);
    assert!(arena.is_holding(0));
    for _ in 0..(HOLD_SECONDS / FRAME) as u32 + 2 {
        arena.step(FRAME, &holding);
    }
    assert!(!arena.is_holding(0));

    arena.patties = vec![incoming(1, 0.0)];
    arena.bats[1].jaws = Jaws::Resting { left: SNAP_REST_SECONDS };
    arena.step(FRAME, &[STILL; SEAT_COUNT]);
    assert!(!arena.is_holding(1), "resting jaws bat");
}

#[test]
fn no_patty_escapes_the_court_or_gets_stuck_with_any_seats_sealed() {
    for sealed in 0..0b1111_u32 {
        if sealed.count_ones() > 2 {
            continue;
        }
        for chaos in ChaosMode::ALL {
            let mut arena = Arena::new(chaos, sealed);
            for (seat, bat) in arena.bats.iter_mut().enumerate() {
                bat.lives = if sealed & (1 << seat) != 0 { 0 } else { u32::MAX };
            }
            let mut quiet = 0.0_f32;
            for _ in 0..60 * 90 {
                let events = arena.step(FRAME, &[None; SEAT_COUNT]);
                quiet = if events.is_empty() { quiet + FRAME } else { 0.0 };
                assert!(quiet < IDLE_PATTY_SECONDS + OPENING_SECONDS, "sealed {sealed:04b}: nothing happens");
                for patty in &arena.patties {
                    assert!(patty.position.abs().max_element() <= ARENA_HALF + LONGEST_STEP, "{patty:?}");
                    assert!(patty.position.is_finite() && patty.velocity.length() <= INSANE_MAX_PATTY_SPEED + 0.1);
                }
            }
        }
    }
}

#[test]
fn an_untouched_patty_is_served_again() {
    let mut arena = arena();
    arena.patties = vec![Patty { state: PattyState::Flying, ..Patty::serving(0.0) }];
    for _ in 0..(IDLE_PATTY_SECONDS / FRAME) as u32 + 2 {
        arena.step(FRAME, &[STILL; SEAT_COUNT]);
    }
    assert!(matches!(arena.patties[0].state, PattyState::Serving { .. }));
}

#[test]
fn serves_go_round_the_seats_still_in_and_start_somewhere_else_each_match() {
    let served = |match_number| {
        let mut arena = Arena::new(ChaosMode::Normal, match_number);
        arena.bats[2].lives = 0;
        (0..6).map(|_| { arena.serve(); arena.served }).collect::<Vec<_>>()
    };
    assert_eq!(served(0), [1, 3, 0, 1, 3, 0]);
    assert_eq!(served(3), [0, 1, 3, 0, 1, 3]);
    let firsts: std::collections::BTreeSet<usize> = (0..4).map(|number| {
        let mut arena = Arena::new(ChaosMode::Normal, number);
        arena.serve();
        arena.served
    }).collect();
    assert_eq!(firsts.len(), SEAT_COUNT);
}

#[test]
fn four_computers_always_finish_and_no_seat_is_favored() {
    let mut wins = [0; SEAT_COUNT];
    let mut longest = 0.0_f32;
    for number in 0..200 {
        let mut arena = Arena::new(ChaosMode::ALL[number as usize % 4], number / 4);
        let mut seconds = 0.0;
        while arena.winners.is_none() {
            arena.step(FRAME, &[None; SEAT_COUNT]);
            seconds += FRAME;
            assert!(seconds < 600.0, "match {number} never ends: {:?}", lives(&arena));
        }
        longest = longest.max(seconds);
        for &seat in arena.winners.as_ref().unwrap() {
            wins[seat] += 1;
        }
    }
    println!("wins {wins:?}, longest {longest:.0} s");
    assert!(wins.iter().all(|&won| (25..=80).contains(&won)), "{wins:?}");
}

#[test]
fn a_person_can_reach_every_part_of_their_counter() {
    let mut arena = arena();
    let up = Some(SeatInput { steer: Vec2::ONE, ..SeatInput::default() });
    for _ in 0..60 {
        arena.step(FRAME, &[up; SEAT_COUNT]);
    }
    for bat in arena.bats {
        assert_eq!(bat.offset, BAT_TRAVEL);
        assert_eq!(bat.offset + BAT_HALF_LENGTH, OPENING_HALF);
    }
}
