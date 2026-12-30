//! Everything about events that the client and the server have in common.
//!
//! - `check_action` decides whether a player is allowed to do an action
//! - `handle_event` applies an event to the game

use crate::*;

impl Game {
	/// Check whether the given player may do this action
	pub fn check_action(&self, action: &Action, plr_id: PlayerID) -> Result<(), GameError> {
		if self.is_game_over() {
			return Err(GameError::WrongTime);
		}

		let is_legal = match action {
			Action::Play(trick, wish_opt) => return self.check_play(trick, *wish_opt, plr_id),
			Action::Fold => self.can_fold(plr_id),
			Action::Call(tichu) => self.can_call(*tichu, plr_id),
			Action::FinishDistribution => self.can_get_cards(plr_id),
			Action::Exchange(Some(cards)) => self.is_legal_exchange(cards, plr_id),
			// Only the server hides the cards
			Action::Exchange(None) => false,
			Action::UndoExchange => self.can_undo_exchange(plr_id),
			Action::GiveAway(target) => self.can_give_away(*target, plr_id),
		};

		if is_legal {
			Ok(())
		} else {
			Err(GameError::WrongTime)
		}
	}

	/// Apply an event without checking it.
	/// `receiver_opt` is the player who receives the event, or nothing for spectators.
	pub fn handle_event(&mut self, event: Event, receiver_opt: Option<PlayerID>) {
		match event {
			Event::Action(action, actor_id) => self.handle_action(action, actor_id),

			Event::StartPhase(Phase::Distributing) => self.start_new_round(),
			Event::StartPhase(phase) => self.phase = phase,
			Event::StartPlaying(start_player) => {
				self.start_playing();
				self.current_player = start_player;
			}

			Event::SetCards(cards, plr_id) => {
				self.players[plr_id].num_cards = cards.len();
				self.players[plr_id].cards = cards;
				self.players[plr_id].exchange.clear();
			}
			Event::AddCards(cards) => {
				if let Some(plr_id) = receiver_opt {
					self.add_cards(cards, plr_id);
				}
			}
			Event::AddCardsPrivate(num_cards, owner_id) => {
				self.players[owner_id].num_cards += num_cards
			}
			Event::ExchangeCardsReceived(cards) => {
				if let Some(plr_id) = receiver_opt {
					self.receive_cards(cards, plr_id);
				}
			}
			Event::HiddenCards(cards) => self.hidden_cards = cards,

			Event::NewGame => *self = Game::new(self.setting.clone()),
			Event::Setting(setting) => *self = Game::new(setting),
			Event::State(game, cards, exchange) => {
				*self = game;
				// For spectators, the game already contains all hands
				if let Some(plr_id) = receiver_opt {
					self.players[plr_id].cards = cards;
					self.players[plr_id].exchange = exchange;
				}
			}
		}
	}

	/// Apply an action of the given player without checking it
	pub fn handle_action(&mut self, action: Action, plr_id: PlayerID) {
		match action {
			Action::Play(trick, wish_opt) => {
				self.play_trick(trick, plr_id);
				if let Some(wish) = wish_opt {
					self.set_wish(wish);
				}
			}
			Action::Fold => self.fold(),
			Action::Call(tichu) => self.call(tichu, plr_id),
			Action::FinishDistribution => self.finish_distribution(plr_id),
			Action::Exchange(Some(cards)) => self.set_exchange(cards, plr_id),
			Action::Exchange(None) => self.players[plr_id].has_exchanged = true,
			Action::UndoExchange => self.undo_exchange(plr_id),
			Action::GiveAway(target) => self.give_trick_to(target),
		}
	}
}
