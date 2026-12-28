//! Update the live jaw without rebuilding its clip machine or its collider.
use crate::types::*;
use engine_core::{players_menu::Entry, prelude::*};

impl PongGame {
    pub(crate) fn human_seats(&self) -> [bool; 2] {
        match self.settings.mode {
            GameMode::Arena => self.arena.seats.local_humans(),
            _ => [true, self.settings.mode == GameMode::TwoPlayer],
        }
    }

    pub(crate) fn open_players(&mut self, ctx: &mut GameContext, entry: Entry) {
        if let Some(players) = &mut self.wardrobe {
            players.open(ctx, entry);
        }
    }

    /// Start the chosen mode, first asking whoever is at this machine and has no code or color yet.
    pub(crate) fn start_when_players_are_ready(&mut self, ctx: &mut GameContext) {
        let humans = self.human_seats();
        if self.wardrobe.as_mut().is_none_or(|players| players.ready_to_play(ctx, humans)) {
            self.start_match(ctx);
        }
    }

    pub(crate) fn update_players(&mut self, ctx: &mut GameContext) -> bool {
        let humans = self.human_seats();
        let Some(players) = &mut self.wardrobe else {
            return false;
        };
        let update = players.update(ctx, humans);
        self.dress_tongs(ctx);
        if update.begin {
            self.start_match(ctx);
        }
        // The match waits while someone changes, but the room does not: whoever leaves now has left.
        if update.consumed && self.state == GameState::Arena {
            self.arena.seats.update(ctx.input, ctx.players, false);
        }
        update.consumed
    }
}
