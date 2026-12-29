//! Everything about events that the client and the server have in common.
//!
//! - `check_event` decides whether a player is allowed to send an event
//! - `handle_event` applies an event to the game

use crate::*;

impl Game {
	/// Check whether the given player may send this event.
	/// The player ID inside of the event is ignored.
	pub fn check_event(&self, event: &Event, plr_id: PlayerID) -> Result<(), GameError> {
		if self.is_game_over() {
			return Err(GameError::WrongTime);
		}

		let is_legal = match event {
			Event::Play(trick, wish_opt, _) => return self.check_play(trick, *wish_opt, plr_id),
			Event::Fold(_) => self.can_fold(plr_id),
			// Grand Tichu is only announced with GetCards
			Event::Call(tichu, _) => self.can_call(*tichu, plr_id),
			Event::ExchangeCards(cards) => self.can_exchange(cards, plr_id),
			Event::UndoExchange(_) => self.can_undo_exchange(plr_id),
			Event::GiveAway(target) => self.can_give_away(*target, plr_id),
			Event::GetCards(..) => self.can_get_cards(plr_id),
			// Everything else can only be sent by the server
			_ => false,
		};

		if is_legal {
			Ok(())
		} else {
			Err(GameError::WrongTime)
		}
	}

	/// Apply an event without checking it.
	/// `plr_id` is the player who created the event (server) or who received it (client).
	pub fn handle_event(&mut self, event: Event, plr_id: PlayerID) {
		match event {
			Event::Play(trick, wish_opt, plr_id) => {
				self.play_trick(trick, plr_id);
				if let Some(wish) = wish_opt {
					self.set_wish(wish);
				}
			}
			Event::Fold(_) => self.fold(),
			Event::Call(tichu, plr_id) => self.call(tichu, plr_id),
			Event::GiveAway(target) => self.give_trick_to(target),
			Event::GetCards(plr_id) => self.give_remaining_cards(plr_id),

			Event::StartExchange => self.start_exchange(),
			Event::ExchangeCards(cards) => self.set_exchange(cards, plr_id),
			Event::DidExchange(plr_id) => self.players[plr_id].has_exchanged = true,
			Event::UndoExchange(plr_id) => self.undo_exchange(plr_id),
			Event::ReceiveCards(cards) => self.receive_cards(cards, plr_id),

			Event::StartDistribution(cards) => {
				self.start_new_round();
				self.players[plr_id].cards = cards;
			}
			Event::HiddenCards(cards) => self.hidden_cards = cards,
			Event::AddCards(cards) => self.players[plr_id].cards.merge(&cards),
			// Only the server knows who has the One
			Event::StartPlaying(start_player) => {
				self.start_playing();
				self.current_player = start_player;
			}

			Event::NewGame => *self = Game::new(self.setting.clone()),
			Event::Setting(setting) => *self = Game::new(setting),
			Event::State(game, cards, exchange) => {
				*self = game;
				self.players[plr_id].cards = cards;
				self.players[plr_id].exchange = exchange;
			}
		}
	}
}
