use crate::setting::Setting;
use game_server::room::{client::*, *};

use async_trait::*;
use rand::Rng;

use crate::*;

use Event::*;

#[derive(Clone, Eq, PartialEq)]
pub struct TichuRoom {
	starts: u32,
	/// The cards that aren't dealt yet. After dealing, only the hidden cards are left.
	pile: Cardset,
	game: Game,
}

impl TryFrom<Setting> for TichuRoom {
	type Error = ();

	fn try_from(item: Setting) -> Result<Self, Self::Error> {
		if item.is_legal().is_err() {
			return Err(());
		}

		let out = Self {
			starts: 0,
			pile: Cardset::new(),
			game: Game::new(item),
		};

		Ok(out)
	}
}

// Events ------

impl TichuRoom {
	/// Apply the event and send it to everyone
	async fn broadcast(&mut self, clients: &mut ClientHandler, event: Event, plr_id: PlayerID) {
		self.game.handle_event(event.clone(), plr_id);
		clients.ev_send_to_all(event).await;
	}

	/// Take random cards from the pile
	fn draw_cards(&mut self, num: usize) -> Cardset {
		let cards = self.pile.choose_k(num);
		self.pile.erase_set(&cards);
		cards
	}

	fn get_random_player(&self) -> usize {
		let mut rng = rand::thread_rng();
		rng.gen_range(0..self.game.players.len())
	}

	async fn start_round(&mut self, clients: &mut ClientHandler) {
		self.game.start_new_round();
		self.pile = self.game.setting.get_deck();

		for plr_id in 0..self.game.players.len() {
			let cards = self.draw_cards(self.game.setting.num_cards_gt);
			self.game.players[plr_id].cards = cards.clone();
			clients.ev_send_to(plr_id, StartDistribution(cards)).await;
		}
	}

	async fn start_playing(&mut self, clients: &mut ClientHandler) {
		self.game.start_playing();

		// If the One is hidden, nobody has it
		if self.pile.contains(ONE) {
			self.game.current_player = self.get_random_player();
		}

		clients
			.ev_send_to_all(StartPlaying(self.game.current_player))
			.await;
	}

	/// Broadcast an event which could end the round
	async fn play(&mut self, clients: &mut ClientHandler, event: Event, plr_id: PlayerID) {
		self.game.handle_event(event.clone(), plr_id);
		let is_round_over = self.game.should_round_end();

		// The clients need the hidden cards to count the points once the round ends
		if is_round_over && !self.pile.is_empty() {
			let hidden_event = HiddenCards(self.pile.clone());
			self.broadcast(clients, hidden_event, plr_id).await;
		}
		clients.ev_send_to_all(event).await;

		if !is_round_over {
			return;
		}

		self.game.end_round();
		if !self.game.should_game_end() {
			self.start_round(clients).await;
		}
	}

	async fn exchange(&mut self, clients: &mut ClientHandler, cards: Vec<Card>, plr_id: PlayerID) {
		// The cards stay secret, so the others only get to know that they were chosen
		self.game.handle_event(ExchangeCards(cards), plr_id);
		clients.ev_send_to_all(DidExchange(plr_id)).await;

		if !self.game.should_end_exchange() {
			return;
		}

		let num_players = self.game.players.len();
		let matrix = self.game.get_exchange_matrix();

		for id in 0..num_players {
			let received: Vec<Card> = (1..num_players)
				.map(|i| matrix[(id + i) % num_players][id])
				.collect();

			clients.ev_send_to(id, ReceiveCards(received)).await;
		}

		self.game.handle_exchange();
		self.start_playing(clients).await;
	}

	/// Give the player the remaining cards and tell everyone what they called
	async fn get_cards(&mut self, clients: &mut ClientHandler, plr_id: PlayerID) {
		let num_cards = self.game.cards_per_player() - self.game.setting.num_cards_gt;
		let cards = self.draw_cards(num_cards);

		self.game.handle_event(AddCards(cards.clone()), plr_id);
		clients.ev_send_to(plr_id, AddCards(cards)).await;

		let event = GetCards(plr_id);
		self.broadcast(clients, event, plr_id).await;

		if !self.game.should_start_exchange() {
			return;
		}

		if self.game.setting.skip_exchange {
			self.start_playing(clients).await;
		} else {
			self.broadcast(clients, StartExchange, plr_id).await;
		}
	}
}

#[async_trait]
impl ServerRoom<Event> for TichuRoom {
	type Err = GameError;

	async fn start(&mut self, clients: &mut ClientHandler) -> Result<(), Self::Err> {
		self.game = Game::new(self.game.setting.clone());
		self.starts += 1;

		clients.ev_send_to_all(NewGame).await;
		self.start_round(clients).await;

		Ok(())
	}

	async fn on_enter(&mut self, clients: &mut ClientHandler, plr_id: usize) {
		if self.starts > 0 {
			let plr = &self.game.players[plr_id];
			let hand = plr.cards.clone();
			let exchange = plr.exchange.clone();

			let ev = State(self.game.public_clone(), hand, exchange);
			clients.ev_send_to(plr_id, ev).await;
		} else {
			clients
				.ev_send_to(plr_id, Setting(self.game.setting.clone()))
				.await;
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

		// Never use the player ID inside of the event, since the client could've sent anything
		match event {
			Play(trick, wish_opt, _) => {
				let event = Play(trick, wish_opt, plr_id);
				self.play(clients, event, plr_id).await
			}
			Fold(_) => self.play(clients, Fold(plr_id), plr_id).await,
			GiveAway(target) => self.play(clients, GiveAway(target), plr_id).await,
			Announce(tichu, _) => {
				let event = Announce(tichu, plr_id);
				self.broadcast(clients, event, plr_id).await
			}

			ExchangeCards(cards) => self.exchange(clients, cards, plr_id).await,
			UndoExchange(_) => {
				let event = UndoExchange(plr_id);
				self.broadcast(clients, event, plr_id).await
			}
			GetCards(_) => self.get_cards(clients, plr_id).await,
			_ => {}
		}

		Ok(())
	}

	fn get_player_bound(&self) -> (usize, usize) {
		let n = self.game.setting.num_players;
		(n, n)
	}
	fn should_end(&self) -> bool {
		self.game.is_over()
	}
}
