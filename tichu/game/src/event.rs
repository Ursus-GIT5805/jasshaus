//! Everything about events that the client and the server have in common.
//!
//! - `check_event` decides whether a player is allowed to send an event
//! - `handle_event` applies an event to the game

use crate::*;

impl Game {
	/// Check whether the given player may send this event.
	/// The player ID inside of the event is ignored.
	pub fn check_event(&self, event: &Event, plr_id: PlayerID) -> Result<(), GameError> {
		if self.is_over() {
			return Err(GameError::WrongTime);
		}

		let is_legal = match event {
			Event::Play(trick, wish_opt, _) => return self.legal_to_play(trick, *wish_opt, plr_id),
			Event::Pass(_) => self.can_pass(plr_id),
			// Grand Tichu is only announced with DecideGrandTichu
			Event::Announce(tichu, _) => *tichu == TichuState::Tichu && self.can_announce(plr_id),
			Event::ExchangeCards(cards) => self.can_exchange(cards, plr_id),
			Event::GiveAway(target) => self.can_give_away(*target, plr_id),
			Event::DecideGrandTichu(..) => self.can_announce_gt(plr_id),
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
					self.wish(wish);
				}
			}
			Event::Pass(_) => self.pass(),
			Event::Announce(tichu, plr_id) => self.announce(tichu, plr_id),
			Event::GiveAway(target) => self.give_away(target),
			Event::DecideGrandTichu(announce, plr_id) => self.decide_grand_tichu(announce, plr_id),

			Event::StartExchange => self.start_exchange(),
			Event::ExchangeCards(cards) => self.exchange(cards, plr_id),
			Event::DidExchange(plr_id) => self.players[plr_id].has_exchanged = true,
			Event::ReceiveCards(cards) => self.receive_cards(cards, plr_id),

			Event::StartDistribution(cards) => {
				self.start_new_round();
				self.players[plr_id].cards = cards;
			}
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
