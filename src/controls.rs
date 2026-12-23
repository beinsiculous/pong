//! Which keys aim the tongs, and the bindings that must keep clear of them.
//!
//! Aim is read straight from these keys, so nothing else may be bound to one. The engine's
//! own defaults do bind the arrows, to player two's movement, and they come back with every
//! controls reset and out of older saves: `clear_aim_keys` moves such a binding to its key here.

use engine_core::prelude::*;
use KeyCode::*;

/// Each player's aim keys: left, right, down, up.
pub(crate) const AIM_KEYS: [[KeyCode; 4]; 2] =
    [[ArrowLeft, ArrowRight, ArrowDown, ArrowUp], [KeyF, KeyH, KeyG, KeyT]];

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

/// Move every action bound to an aim key onto its home key, or a spare when another action
/// holds that. Changes nothing, and dirties nothing, when no aim key is bound.
pub(crate) fn clear_aim_keys(players: &mut InputSettings) {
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
        clear_aim_keys(&mut players);
        assert_eq!(keys(&players, PlayerId::P1), ["W", "A", "S", "D", "SPACE"]);
        assert_eq!(keys(&players, PlayerId::P2), ["I", "J", "K", "L", "ENTER"]);
        let after = players.player(PlayerId::P2).unwrap().bindings(GameAction::MoveUp);
        assert_eq!(after[0], PlayerSource::Keyboard(KeyI));
        assert_eq!(after[1..], before[1..]);

        players.take_dirty();
        clear_aim_keys(&mut players);
        assert!(!players.is_dirty(), "a second pass has nothing to do");
    }

    #[test]
    fn a_home_key_the_other_player_holds_is_left_with_them() {
        let mut players = InputSettings::default_two_player();
        players.rebind_with_swap(PlayerId::P1, GameAction::Action1, PlayerSource::Keyboard(KeyI)).unwrap();
        clear_aim_keys(&mut players);
        assert_eq!(players.prompt_label(PlayerId::P1, GameAction::Action1), "I");
        assert_eq!(players.prompt_label(PlayerId::P2, GameAction::MoveUp), "U");
    }
}
