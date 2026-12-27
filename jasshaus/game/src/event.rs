//! Everything about events that the client and the server have in common.
//!
//! - `check_event` decides whether a player is allowed to send an event
//! - `handle_event` applies an event to the game

use crate::*;

#[derive(Clone, Copy, Debug, thiserror::Error)]
pub enum GameError {
	#[error("Made illegal action")]
	IllegalPlay,

	#[error("Game doesn't allow this action")]
	InvalidTiming,

	#[error("Player is not on turn")]
	NotOnTurn,
}

impl Game {
	/// Check whether the given player may send this event
	pub fn check_event(&self, event: &Event, plr_id: PlayerID) -> Result<(), GameError> {
		match event {
			Event::PlayCard(card) => self.check_card(*card, plr_id),
			Event::PlayShow(show) => self.check_show(*show, plr_id),
			Event::Announce(pt, misere) => self.check_announce(*pt, *misere, None, plr_id),
			Event::JokerAnnounce(pt, misere, joker) => {
				self.check_announce(*pt, *misere, Some(*joker), plr_id)
			}
			Event::Pass => self.check_pass(plr_id),
			Event::Bid(bid) => self.check_bid(*bid, plr_id),
			// Everything else can only be sent by the server
			_ => Err(GameError::IllegalPlay),
		}
	}

	fn check_card(&self, card: Card, plr_id: PlayerID) -> Result<(), GameError> {
		if !self.is_playing() {
			return Err(GameError::InvalidTiming);
		}
		if self.current_player != plr_id {
			return Err(GameError::NotOnTurn);
		}
		// The client could've sent a card that doesn't exist
		if !card.is_legal() || !self.is_legal_card(&self.players[plr_id].hand, card) {
			return Err(GameError::IllegalPlay);
		}
		Ok(())
	}

	fn check_show(&self, show: Show, plr_id: PlayerID) -> Result<(), GameError> {
		if !self.can_show(plr_id) {
			return Err(GameError::InvalidTiming);
		}

		let player = &self.players[plr_id];
		let has_show = player.hand.has_show(show).is_ok();
		let already_shown = player.shows.contains(&show);

		if !has_show || already_shown {
			return Err(GameError::IllegalPlay);
		}
		Ok(())
	}

	fn check_announce(
		&self,
		pt: Playtype,
		misere: bool,
		joker_opt: Option<usize>,
		plr_id: PlayerID,
	) -> Result<(), GameError> {
		if !self.can_announce(plr_id) {
			return Err(GameError::NotOnTurn);
		}
		if !self.is_legal_announcement(pt, misere, joker_opt) {
			return Err(GameError::IllegalPlay);
		}
		Ok(())
	}

	fn check_pass(&self, plr_id: PlayerID) -> Result<(), GameError> {
		if !self.can_pass(plr_id) {
			return Err(GameError::NotOnTurn);
		}
		Ok(())
	}

	fn check_bid(&self, bid: i32, plr_id: PlayerID) -> Result<(), GameError> {
		if !self.can_bid(plr_id) {
			return Err(GameError::NotOnTurn);
		}

		let team_id = self.players[plr_id].team_id;
		let target_opt = self.teams[team_id].target;
		if target_opt.is_some_and(|target| bid < target) {
			return Err(GameError::IllegalPlay);
		}
		Ok(())
	}

	/// Apply an event without checking it.
	/// `plr_id` is the player creating the event.
	pub fn handle_event(&mut self, event: Event, plr_id: PlayerID) {
		match event {
			Event::PlayCard(card) => self.play_card(card),
			Event::PlayShow(show) => self.play_show(show, plr_id),
			Event::Announce(pt, misere) => self.announce(pt, misere),
			Event::JokerAnnounce(pt, misere, joker) => self.joker_announce(pt, misere, joker),
			Event::Pass => self.pass(),
			Event::Bid(bid) => self.bid(bid),

			// The server knows all shows, so the list replaces the own ones
			Event::ShowList(showlist) => {
				for (player, shows) in self.players.iter_mut().zip(showlist) {
					player.shows = shows;
				}
			}
			Event::HasMarriage(marriage_plr) => self.add_marriage_to_hand(marriage_plr),
			Event::EverythingPlaytype(pt) => self.ruleset.set_active_playtype(pt),
			Event::NewCards(hand) => self.players[plr_id].hand = hand,

			Event::GameSetting(setting) => *self = Game::new(setting),
			Event::StartGame(announce_player) => {
				*self = Game::new(self.setting.clone());
				self.first_announcer = announce_player;
				self.current_player = announce_player;
			}
			Event::GameState(game, hand, shows) => {
				*self = game;
				self.players[plr_id].hand = hand;
				self.players[plr_id].shows = shows;
			}

			// Only informs the players
			Event::ShowPoints(..) => {}
		}
	}
}
