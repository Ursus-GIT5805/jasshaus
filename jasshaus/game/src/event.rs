//! Everything about events that the client and the server have in common.
//!
//! - `check_event` decides whether a player is allowed to send an event
//! - `handle_event` applies an event to the game

use crate::*;

impl Game {
	/// Check whether the given player may send this event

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
				self.active_player = announce_player;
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
