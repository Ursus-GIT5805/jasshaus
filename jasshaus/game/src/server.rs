use async_trait::async_trait;
use game_server::socket_message::SocketMessage;

use rand::prelude::SliceRandom;
use rand::Rng;

use crate::*;
use game_server::room::{client::*, *};
use Event::*;

#[derive(Clone)]
pub struct JassRoom {
	starts: u32,
	game: Game,
}

impl TryFrom<Setting> for JassRoom {
	type Error = GameSettingError;

	fn try_from(item: Setting) -> Result<Self, Self::Error> {
		item.is_legal()?;

		let res = Self {
			starts: 0,
			game: Game::new(item),
		};

		Ok(res)
	}
}

// Random choices ------

impl JassRoom {
	fn get_first_announceplayer(&self) -> usize {
		match self.game.setting.startcondition {
			StartingCondition::Card(card) => self
				.game
				.players
				.iter()
				.position(|plr| plr.hand.contains(card))
				.unwrap_or(0),
			StartingCondition::Random => {
				let mut rng = rand::thread_rng();
				rng.gen_range(0..self.game.players.len())
			}
		}
	}

	fn get_random_hands(&self) -> Vec<Cardset> {
		let mut cards = all_cards();
		let mut rng = rand::thread_rng();
		cards.shuffle(&mut rng);

		let plrs = self.game.players.len();
		let cards_per_player = cards.len() / plrs;
		let mut hands = vec![Cardset::default(); plrs];

		// Some cards are left over if they can't be split evenly
		let num_cards = self.game.num_dealt_cards();
		for (i, card) in cards.into_iter().take(num_cards).enumerate() {
			hands[i / cards_per_player].insert(card);
		}

		hands
	}

	// TODO also randomly decide joker
	fn get_random_announcement(&self) -> Event {
		let setting = &self.game.setting;
		let playtypes: Vec<Playtype> = setting
			.playtype
			.iter()
			.enumerate()
			.filter(|(_, pt)| pt.allow)
			.filter_map(|(id, _)| Playtype::from_id(id))
			.collect();

		let mut rng = rand::thread_rng();
		let playtype = *playtypes.choose(&mut rng).unwrap_or(&Playtype::Updown);
		let misere = setting.allow_misere && rng.gen_bool(0.5);

		Announce(playtype, misere)
	}

	fn get_random_active_playtype(&self) -> Playtype {
		let choices = [
			Playtype::Updown,
			Playtype::Downup,
			Playtype::Color(0),
			Playtype::Color(1),
			Playtype::Color(2),
			Playtype::Color(3),
		];

		let mut rng = rand::thread_rng();
		*choices.choose(&mut rng).unwrap_or(&Playtype::Updown)
	}
}

// Events ------

impl JassRoom {
	/// Apply the event and send it to everyone
	async fn broadcast(&mut self, clients: &mut ClientHandler, event: Event, plr_id: PlayerID) {
		self.game.handle_event(event.clone(), plr_id);
		clients.ev_send_to_all(event).await;
	}

	fn deal_cards(&mut self) {
		let hands = self.get_random_hands();
		self.game.hand_out_cards(hands);
	}

	/// Start the round with the cards that were dealt before
	async fn start_round(&mut self, clients: &mut ClientHandler) {
		for (_, client) in clients.iter_mut() {
			let Some(plr_id) = client.player_id else {
				continue;
			};
			let ev = SocketMessage::Event(NewCards(self.game.players[plr_id].hand));
			client.send(ev).await;
		}

		let is_random = self.game.setting.announce == AnnounceRule::Random;
		if is_random && !self.game.is_game_over() {
			let event = self.get_random_announcement();
			let plr_id = self.game.active_player;
			self.announce(clients, event, plr_id).await;
		}
	}

	async fn play_card(&mut self, clients: &mut ClientHandler, card: Card, plr_id: PlayerID) {
		if self.game.get_turn_index() == 0 {
			self.send_show_points(clients, plr_id).await;
		}

		let had_marriage = self.game.player_with_played_marriage().is_some();
		self.game.handle_event(PlayCard(card), plr_id);

		// If the marriage ends the game, the clients must know who has it before the card
		if let Some(marriage_plr) = self.game.player_with_played_marriage() {
			if !had_marriage && self.game.is_game_over() {
				clients.ev_send_to_all(HasMarriage(marriage_plr)).await;
			}
		}

		// The clients need all shows before the card which ends the first turn
		if self.game.get_turn_index() == 1
			&& self.game.has_turn_just_started()
			&& self.game.setting.allow_shows
		{
			let players = self.game.players.iter();
			let shows: Vec<Vec<Show>> = players.map(|plr| plr.shows.clone()).collect();
			clients.ev_send_to_all(ShowList(shows)).await;
		}

		clients.ev_send_to_all(PlayCard(card)).await;

		let is_everything = self.game.ruleset.playtype == Playtype::Everything;
		if is_everything && self.game.has_turn_just_started() && !self.game.is_round_over() {
			let event = EverythingPlaytype(self.get_random_active_playtype());
			self.broadcast(clients, event, plr_id).await;
		}

		if self.game.is_round_over() && !self.game.is_game_over() {
			self.game.finish_round();
			self.deal_cards();
			self.start_round(clients).await;
		}
	}

	/// Tell everyone the points of the player's best show
	async fn send_show_points(&self, clients: &mut ClientHandler, plr_id: PlayerID) {
		let shows = self.game.players[plr_id].shows.iter();
		let points = shows
			.map(|show| self.game.ruleset.get_show_value(*show))
			.max()
			.unwrap_or(0);

		if 0 < points {
			clients.ev_send_to_all(ShowPoints(points, plr_id)).await;
		}
	}

	async fn announce(&mut self, clients: &mut ClientHandler, event: Event, plr_id: PlayerID) {
		self.broadcast(clients, event, plr_id).await;

		if let Some(marriage_plr) = self.get_winning_marriage_player() {
			clients.ev_send_to_all(HasMarriage(marriage_plr)).await;
		}
	}

	/// Returns the player whose marriage would win the game
	fn get_winning_marriage_player(&self) -> Option<PlayerID> {
		let plr_id = self.game.player_with_marriage()?;
		let team_id = self.game.players[plr_id].team_id;

		self.game.would_marriage_win(team_id).then_some(plr_id)
	}

	/// The others already got to know the winning marriage at the announcement
	async fn resend_marriage(&self, clients: &mut ClientHandler, plr_id: PlayerID) {
		// Later on, the marriage could be unknown to the others
		if self.game.get_turn_index() > 0 {
			return;
		}

		if let Some(marriage_plr) = self.get_winning_marriage_player() {
			// The own hand is known, and one of the cards could already be played
			if marriage_plr != plr_id {
				clients.ev_send_to(plr_id, HasMarriage(marriage_plr)).await;
			}
		}
	}
}

#[async_trait]
impl ServerRoom for JassRoom {
	type Setting = Setting;
	type SettingErr = GameSettingError;
	type Event = Event;
	type Err = GameError;

	async fn start(&mut self, clients: &mut ClientHandler) -> Result<(), Self::Err> {
		let ranking = self.game.rank_teams();
		self.game = Game::new(self.game.setting.clone());

		// The starting card can only be found after dealing
		self.deal_cards();

		let apply_startcondition =
			self.starts == 0 || self.game.setting.apply_startcondition_on_revanche;

		let annplr = if apply_startcondition {
			self.get_first_announceplayer()
		} else {
			let mut rng = rand::thread_rng();
			let worst_tid = ranking.last().unwrap_or(&0);

			*self
				.game
				.get_players_of_team(*worst_tid)
				.choose(&mut rng)
				.unwrap_or(&0)
		};

		self.game.first_announcer = annplr;
		self.game.active_player = self.game.first_announcer;
		self.starts += 1;

		clients
			.ev_send_to_all(StartGame(self.game.first_announcer))
			.await;
		self.start_round(clients).await;
		Ok(())
	}

	async fn on_enter(&mut self, clients: &mut ClientHandler, client_id: ClientID) {
		// There's no view for spectators yet
		let Some(plr_id) = clients.get_player_id(client_id) else {
			return;
		};

		if self.starts > 0 {
			let game = self.game.public_clone();
			let hand = self.game.players[plr_id].hand;
			let shows = self.game.players[plr_id].shows.clone();
			clients
				.ev_send_to(plr_id, GameState(game, hand, shows))
				.await;
			self.resend_marriage(clients, plr_id).await;
		} else {
			let setting = self.game.setting.clone();
			clients.ev_send_to(plr_id, GameSetting(setting)).await;
		}
	}
	async fn on_leave(&mut self, _clients: &mut ClientHandler, _plr_id: usize) {}

	async fn on_event(
		&mut self,
		clients: &mut ClientHandler,
		event: Event,
		plr_id: usize,
	) -> Result<(), Self::Err> {
		if self.starts == 0 {
			return Ok(());
		}

		self.game.check_event(&event, plr_id)?;

		match event {
			PlayCard(card) => self.play_card(clients, card, plr_id).await,
			Announce(..) | JokerAnnounce(..) => self.announce(clients, event, plr_id).await,
			// Shows stay secret until the first turn ends
			PlayShow(_) => self.game.handle_event(event, plr_id),
			_ => self.broadcast(clients, event, plr_id).await,
		}

		Ok(())
	}

	fn get_player_bound(&self) -> (usize, usize) {
		let n = self.game.setting.num_players;
		(1, n)
	}
	fn is_over(&self) -> bool {
		self.game.is_game_over()
	}
}
