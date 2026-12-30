use crate::setting::Setting;
use game_server::room::{client::*, *};
use game_server::socket_message::SocketMessage;

use async_trait::*;
use rand::Rng;

use crate::{legal::GameError, *};

#[derive(Clone, Eq, PartialEq)]
pub struct TichuRoom {
	starts: u32,
	/// The cards that aren't dealt yet.
	pile: Cardset,
	game: Game,
}

impl TryFrom<Setting> for TichuRoom {
	type Error = SettingError;

	fn try_from(item: Setting) -> Result<Self, Self::Error> {
		item.is_legal()?;

		let out = Self {
			starts: 0,
			pile: Cardset::new(),
			game: Game::new(item),
		};

		Ok(out)
	}
}

impl TichuRoom {
	/// Apply the action and send it to everyone
	async fn broadcast(&mut self, clients: &mut ClientHandler, action: Action, plr_id: PlayerID) {
		self.game.handle_action(action.clone(), plr_id);
		clients.ev_send_to_all(Event::Action(action, plr_id)).await;
	}

	/// Spectators and finished players can see all private information
	fn is_watcher(&self, plr_id_opt: Option<PlayerID>) -> bool {
		match plr_id_opt {
			Some(id) => self.game.has_finished(id),
			None => true, // spectator
		}
	}

	/// The current game, containing only what the client is allowed to see
	fn get_state(&self, plr_id_opt: Option<PlayerID>) -> Event {
		let game = if self.is_watcher(plr_id_opt) {
			self.game.clone()
		} else {
			self.game.public_clone()
		};

		let (hand, exchange) = match plr_id_opt {
			Some(id) => {
				let plr = &self.game.players[id];
				(plr.cards.clone(), plr.exchange.clone())
			}
			None => (Cardset::new(), vec![]), // spectator
		};

		Event::State(game, hand, exchange)
	}

	/// Watchers are clients that can see all information
	async fn send_to_watchers(&self, clients: &mut ClientHandler, event: Event) {
		let message = SocketMessage::Event(event);

		for client in clients.values_mut() {
			if self.is_watcher(client.player_id) {
				client.send(message.clone()).await;
			}
		}
	}

	/// Show the current hand of the player to the watchers
	async fn reveal_hand(&self, clients: &mut ClientHandler, plr_id: PlayerID) {
		let hand = self.game.players[plr_id].cards.clone();
		let event = Event::SetCards(hand, plr_id);
		self.send_to_watchers(clients, event).await;
	}

	async fn reveal_all_hands(&self, clients: &mut ClientHandler) {
		for plr_id in 0..self.game.players.len() {
			self.reveal_hand(clients, plr_id).await;
		}
	}
}

// Events ------

impl TichuRoom {
	/// Take random cards from the pile
	fn draw_cards(&mut self, num: usize) -> Cardset {
		let cards = self.pile.choose_k(num);
		self.pile.erase_set(&cards);
		cards
	}

	fn get_random_player(&self) -> PlayerID {
		let mut rng = rand::thread_rng();
		rng.gen_range(0..self.game.players.len())
	}

	/// Give the player random cards. The other players only get to know how many.
	async fn deal_cards(&mut self, clients: &mut ClientHandler, num: usize, plr_id: PlayerID) {
		let cards = self.draw_cards(num);
		let public_event = Event::AddCardsPrivate(cards.len(), plr_id);

		self.game.add_cards(cards.clone(), plr_id);
		clients.ev_send_to(plr_id, Event::AddCards(cards)).await;
		clients.ev_send_to_all_except(plr_id, public_event).await;
		self.reveal_hand(clients, plr_id).await;
	}

	async fn start_round(&mut self, clients: &mut ClientHandler) {
		self.game.start_new_round();
		self.pile = self.game.setting.get_deck();

		let event = Event::StartPhase(Phase::Distributing);
		clients.ev_send_to_all(event).await;

		for plr_id in 0..self.game.players.len() {
			let num_cards = self.game.setting.num_cards_gt;
			self.deal_cards(clients, num_cards, plr_id).await;
		}
	}

	async fn start_playing(&mut self, clients: &mut ClientHandler) {
		self.game.start_playing();

		// If the One is hidden, nobody has it
		if self.pile.contains(ONE) {
			self.game.current_player = self.get_random_player();
		}

		clients
			.ev_send_to_all(Event::StartPlaying(self.game.current_player))
			.await;
	}

	/// Broadcast an action which could end the round
	async fn play(&mut self, clients: &mut ClientHandler, action: Action, plr_id: PlayerID) {
		self.game.handle_action(action.clone(), plr_id);
		let is_round_over = self.game.is_round_over();

		// The clients need the hidden cards to count the points once the round ends
		if is_round_over && !self.pile.is_empty() {
			self.game.hidden_cards = self.pile.clone();
			let hidden_event = Event::HiddenCards(self.pile.clone());
			clients.ev_send_to_all(hidden_event).await;
		}
		clients.ev_send_to_all(Event::Action(action, plr_id)).await;

		if !is_round_over {
			// The player just finished. The clients remove the cards that are played afterwards.
			if self.is_watcher(Some(plr_id)) {
				self.reveal_all_hands(clients).await;
			}
			return;
		}

		self.game.end_round();
		if !self.game.is_goal_reached() {
			self.start_round(clients).await;
		}
	}

	async fn exchange(&mut self, clients: &mut ClientHandler, action: Action, plr_id: PlayerID) {
		self.game.handle_action(action.clone(), plr_id);

		// The cards stay secret, so the other players only get to know that they were chosen
		let private_event = Event::Action(action, plr_id);
		let public_event = Event::Action(Action::Exchange(None), plr_id);
		clients.ev_send_to(plr_id, private_event.clone()).await;
		clients.ev_send_to_all_except(plr_id, public_event).await;
		self.send_to_watchers(clients, private_event).await;

		if !self.game.is_exchange_over() {
			return;
		}

		let num_players = self.game.players.len();
		let matrix = self.game.exchange_matrix();

		for id in 0..num_players {
			let received: Vec<Card> = (1..num_players)
				.map(|i| matrix[(id + i) % num_players][id])
				.collect();

			let event = Event::ExchangeCardsReceived(received);
			clients.ev_send_to(id, event).await;
		}

		self.game.apply_exchange();
		self.reveal_all_hands(clients).await;
		self.start_playing(clients).await;
	}

	/// Give the player the remaining cards and tell everyone that they have decided
	async fn finish_distribution(&mut self, clients: &mut ClientHandler, plr_id: PlayerID) {
		let num_cards = self.game.cards_per_player() - self.game.setting.num_cards_gt;
		self.deal_cards(clients, num_cards, plr_id).await;

		let action = Action::FinishDistribution;
		self.broadcast(clients, action, plr_id).await;

		if !self.game.is_distribution_over() {
			return;
		}

		if self.game.setting.skip_exchange {
			self.start_playing(clients).await;
		} else {
			self.game.phase = Phase::Exchange;
			let event = Event::StartPhase(Phase::Exchange);
			clients.ev_send_to_all(event).await;
		}
	}
}

#[async_trait]
impl ServerRoom for TichuRoom {
	type Setting = Setting;
	type Event = Event;
	type Err = GameError;

	async fn start(&mut self, clients: &mut ClientHandler) -> Result<(), Self::Err> {
		self.game = Game::new(self.game.setting.clone());
		self.starts += 1;

		clients.ev_send_to_all(Event::NewGame).await;
		self.start_round(clients).await;

		Ok(())
	}

	async fn on_enter(&mut self, clients: &mut ClientHandler, client_id: ClientID) {
		let event = if self.starts > 0 {
			self.get_state(clients.get_player_id(client_id))
		} else {
			Event::Setting(self.game.setting.clone())
		};

		clients
			.send_to(client_id, SocketMessage::Event(event))
			.await;
	}

	async fn on_leave(&mut self, _clients: &mut ClientHandler, _plr_id: PlayerID) {}

	async fn on_event(
		&mut self,
		clients: &mut ClientHandler,
		event: Event,
		plr_id: PlayerID,
	) -> Result<(), Self::Err> {
		if self.starts == 0 {
			return Ok(());
		}

		// Only server can send non actions
		let Event::Action(action, _) = event else {
			return Err(GameError::WrongTime);
		};

		self.game.check_action(&action, plr_id)?;

		match action {
			Action::Play(..) | Action::Fold | Action::GiveAway(_) => {
				self.play(clients, action, plr_id).await
			}
			Action::Call(_) | Action::UndoExchange => self.broadcast(clients, action, plr_id).await,
			Action::Exchange(_) => self.exchange(clients, action, plr_id).await,
			Action::FinishDistribution => self.finish_distribution(clients, plr_id).await,
		}

		Ok(())
	}

	fn get_player_bound(&self) -> (usize, usize) {
		let n = self.game.setting.num_players;
		(n, n)
	}

	fn is_over(&self) -> bool {
		self.game.is_game_over()
	}
}
