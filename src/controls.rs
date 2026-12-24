//! Tong's controls where they are not the engine's: a tong aims as well as moves, so aim has four
//! actions of the game's own, and player two moves on I/J/K/L because the engine's arrows aim
//! player one.
//!
//! Every one of them is a binding like any other, changed in Settings. `settle` brings what the
//! engine's defaults and saves from before aim could be rebound leave out.

use engine_core::prelude::*;
use KeyCode::*;

/// Aim left, right, down and up.
pub(crate) const AIM: [GameAction; 4] =
    [GameAction::Custom(0), GameAction::Custom(1), GameAction::Custom(2), GameAction::Custom(3)];

/// The key each aim action rests on, for player one and player two.
const AIM_KEYS: [[KeyCode; 4]; 2] = [[ArrowLeft, ArrowRight, ArrowDown, ArrowUp], [KeyF, KeyH, KeyG, KeyT]];

/// The stick direction each aim action rests on.
const AIM_STICK: [(GamepadAxis, AxisDirection); 4] = [
    (GamepadAxis::RightStickX, AxisDirection::Negative),
    (GamepadAxis::RightStickX, AxisDirection::Positive),
    (GamepadAxis::RightStickY, AxisDirection::Negative),
    (GamepadAxis::RightStickY, AxisDirection::Positive),
];

/// The key each action rests on in Tong, for player one and player two.
const HOME_KEYS: [(GameAction, [KeyCode; 2]); 5] = [
    (GameAction::MoveUp, [KeyW, KeyI]),
    (GameAction::MoveLeft, [KeyA, KeyJ]),
    (GameAction::MoveDown, [KeyS, KeyK]),
    (GameAction::MoveRight, [KeyD, KeyL]),
    (GameAction::Action1, [Space, Enter]),
];

/// Where an action goes when its home key is taken. One more than the nine other actions
/// could hold between them, so there is always a free one.
const SPARE_KEYS: [KeyCode; 10] = [KeyU, KeyO, KeyP, KeyN, KeyM, KeyY, KeyB, KeyV, KeyC, KeyX];

/// What each player's controls start as, and reset to.
pub(crate) fn default_bindings() -> Vec<PlayerBindings> {
    let mut players = InputSettings::default_two_player();
    settle(&mut players);
    [PlayerId::P1, PlayerId::P2].into_iter().filter_map(|player| players.player(player).cloned()).collect()
}

/// Give each player the aim controls they have none of, moving any other action off those keys.
/// Changes nothing, and dirties nothing, once every aim action is bound.
pub(crate) fn settle(players: &mut InputSettings) {
    let seats = [PlayerId::P1, PlayerId::P2];
    let is_bound = |players: &InputSettings, player, action, on_pad| {
        let sources = players.player(player).map_or(&[][..], |bindings| bindings.bindings(action));
        sources.iter().any(|source: &PlayerSource| source.is_pad_source() == on_pad)
    };
    if seats.iter().any(|&player| AIM.iter().any(|&action| !is_bound(players, player, action, false))) {
        clear_aim_keys(players);
    }
    for (seat, player) in seats.into_iter().enumerate() {
        release_unused(players, player);
        for (direction, action) in AIM.into_iter().enumerate() {
            let (axis, sign) = AIM_STICK[direction];
            for source in [PlayerSource::Keyboard(AIM_KEYS[seat][direction]), PlayerSource::PadAxis(axis, sign)] {
                if is_bound(players, player, action, source.is_pad_source()) {
                    continue;
                }
                if let Some(bindings) = players.player_mut(player) {
                    bindings.bind(action, source);
                }
            }
        }
    }
}

/// Drop the controls of the engine's actions that Tong has no use for. Left bound, they would
/// refuse their buttons to aim in the name of an action Settings does not list.
fn release_unused(players: &mut InputSettings, player: PlayerId) {
    for action in [GameAction::Action2, GameAction::Action3, GameAction::Action4] {
        let sources = players.player(player).map_or(&[][..], |bindings| bindings.bindings(action)).to_vec();
        if sources.is_empty() {
            continue;
        }
        if let Some(bindings) = players.player_mut(player) {
            sources.iter().for_each(|source| bindings.unbind(action, source));
        }
    }
}

/// Move every action bound to an aim key onto its home key, or a spare when another action
/// holds that.
fn clear_aim_keys(players: &mut InputSettings) {
    for (seat, player) in [PlayerId::P1, PlayerId::P2].into_iter().enumerate() {
        for (action, homes) in HOME_KEYS {
            let sources = players.player(player).map_or(&[][..], |bindings| bindings.bindings(action));
            if !sources.iter().any(is_aim_key) {
                continue;
            }
            let sources = sources.to_vec();
            let has_another_key =
                sources.iter().any(|source| matches!(source, PlayerSource::Keyboard(_)) && !is_aim_key(source));
            let replacement = (!has_another_key)
                .then(|| [homes[seat]].into_iter().chain(SPARE_KEYS).find(|key| !is_bound(players, *key)))
                .flatten()
                .map(PlayerSource::Keyboard);
            let Some(bindings) = players.player_mut(player) else { continue };
            for source in sources.iter().filter(|source| is_aim_key(source)) {
                bindings.unbind(action, source);
            }
            if let Some(source) = replacement {
                bindings.bind(action, source);
                // Listed first, where the engine's defaults list a key.
                bindings.reorder_bindings(action, &[source]);
            }
        }
    }
}

fn is_aim_key(source: &PlayerSource) -> bool {
    matches!(source, PlayerSource::Keyboard(key) if AIM_KEYS.as_flattened().contains(key))
}

fn is_bound(players: &InputSettings, key: KeyCode) -> bool {
    [PlayerId::P1, PlayerId::P2].into_iter().filter_map(|player| players.player(player)).any(|bindings| {
        bindings.all_bindings().any(|(_, sources)| sources.contains(&PlayerSource::Keyboard(key)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(players: &InputSettings, player: PlayerId) -> [String; 5] {
        HOME_KEYS.map(|(action, _)| players.prompt_label(player, action))
    }

    #[test]
    fn the_engines_arrow_defaults_become_tongs_keys_and_the_pad_bindings_stay() {
        let mut players = InputSettings::default_two_player();
        let before = players.player(PlayerId::P2).unwrap().bindings(GameAction::MoveUp).to_vec();
        settle(&mut players);
        assert_eq!(keys(&players, PlayerId::P1), ["W", "A", "S", "D", "SPACE"]);
        assert_eq!(keys(&players, PlayerId::P2), ["I", "J", "K", "L", "ENTER"]);
        let after = players.player(PlayerId::P2).unwrap().bindings(GameAction::MoveUp);
        assert_eq!(after[0], PlayerSource::Keyboard(KeyI));
        assert_eq!(after[1..], before[1..]);

        assert_eq!(AIM.map(|action| players.prompt_label(PlayerId::P1, action)), ["LEFT", "RIGHT", "DOWN", "UP"]);
        assert_eq!(AIM.map(|action| players.prompt_label(PlayerId::P2, action)), ["F", "H", "G", "T"]);
        assert_eq!(players.pad_prompt_label(PlayerId::P2, AIM[3]), "R-STICK UP");

        players.take_dirty();
        settle(&mut players);
        assert!(!players.is_dirty(), "a second pass has nothing to do");
    }

    #[test]
    fn a_home_key_the_other_player_holds_is_left_with_them() {
        let mut players = InputSettings::default_two_player();
        players.rebind_with_swap(PlayerId::P1, GameAction::Action1, PlayerSource::Keyboard(KeyI)).unwrap();
        settle(&mut players);
        assert_eq!(players.prompt_label(PlayerId::P1, GameAction::Action1), "I");
        assert_eq!(players.prompt_label(PlayerId::P2, GameAction::MoveUp), "U");
    }

    #[test]
    fn a_button_tong_has_no_use_for_can_aim() {
        let mut players = InputSettings::from_players(default_bindings());
        for button in [GamepadButton::B, GamepadButton::X, GamepadButton::Y] {
            players.rebind_with_swap(PlayerId::P1, AIM[3], PlayerSource::PadButton(button)).unwrap();
            assert_eq!(players.pad_prompt_label(PlayerId::P1, GameAction::Action1), "A");
        }
    }

    #[test]
    fn a_rebound_aim_leaves_its_old_key_free_for_movement() {
        let mut players = InputSettings::default_two_player();
        settle(&mut players);
        players.rebind_with_swap(PlayerId::P1, AIM[3], PlayerSource::Keyboard(KeyU)).unwrap();
        players.rebind_with_swap(PlayerId::P2, GameAction::MoveUp, PlayerSource::Keyboard(ArrowUp)).unwrap();
        players.take_dirty();
        settle(&mut players);
        assert_eq!(players.prompt_label(PlayerId::P1, AIM[3]), "U");
        assert_eq!(players.prompt_label(PlayerId::P2, GameAction::MoveUp), "UP");
        assert!(!players.is_dirty());
    }
}
