pub mod card;
pub mod client;
pub mod event;
pub mod preset;
pub mod setting;

pub mod trick;

#[cfg(feature = "server")]
pub mod server;

use card::*;
use setting::*;
use trick::*;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use tsify_next::Tsify;
use wasm_bindgen::prelude::*;

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
pub enum Event {
	// Client <-> Server
	Play(Trick, Option<u8>, usize),
	Fold(usize),
	Announce(TichuState, usize),
	ExchangeCards(Vec<Card>),
	/// Take the chosen cards back, as long as someone else is still choosing
	UndoExchange(usize),
	GiveAway(usize),
	/// Call Grand Tichu, Tichu or nothing, and get the remaining cards
	GetCards(usize),

	// Server -> Client only
	AddCards(Cardset),
	StartPlaying(usize),
	StartDistribution(Cardset),
	StartExchange,
	DidExchange(usize),
	ReceiveCards(Vec<Card>),
	/// The cards nobody received, sent right before the event that ends the round
	HiddenCards(Cardset),
	NewGame,

	// The game, the player's hand, and the cards the player exchanges
	State(Game, Cardset, Vec<Card>),
	Setting(Setting),
}

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(Clone, PartialEq, Eq, Copy, Serialize, Deserialize)]
#[repr(u8)]
pub enum TichuState {
	None,
	Tichu,
	// MidTichu,
	GrandTichu,
	// HugeTichu,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(Clone, PartialEq, Eq, Copy, Serialize, Deserialize)]
#[repr(u8)]
pub enum Phase {
	None,
	Distributing,
	Exchange,
	GiveAway,
	Playing,
}

// #[derive(Tsify)]
// #[tsify(into_wasm_abi, from_wasm_abi)]
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
	pub team_id: TeamID,

	pub num_cards: usize,
	pub finished: bool,
	pub won_cards: Cardset,
	pub tichu: TichuState,
	pub has_exchanged: bool,

	// Private Information
	pub cards: Cardset,
	#[wasm_bindgen(skip)]
	pub exchange: Vec<Card>,
}

impl Player {
	pub fn new(team_id: usize) -> Self {
		Self {
			team_id,

			num_cards: 0,
			cards: Cardset::default(),
			exchange: vec![],
			finished: false,

			won_cards: Cardset::default(),
			tichu: TichuState::None,
			has_exchanged: false,
		}
	}

	pub fn has_announced(&self) -> bool {
		self.tichu != TichuState::None
	}

	pub fn clear_round_data(&mut self) {
		self.num_cards = 0;
		self.cards.clear();
		self.won_cards.clear();
		self.exchange.clear();

		self.tichu = TichuState::None;
		self.has_exchanged = false;
		self.finished = false;
	}

	pub fn finished(&self) -> bool {
		self.finished
	}
}

pub type PlayerID = usize;
pub type TeamID = usize;

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(Clone, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct Team {
	pub points: i32,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[wasm_bindgen(getter_with_clone)]
pub struct Game {
	pub phase: Phase,
	pub wished_number: Option<u8>,
	best_trick: Option<Trick>,
	played_cards: Cardset,
	/// The cards nobody received. It's empty until the round ends.
	hidden_cards: Cardset,

	pub first_finished: Option<usize>,
	pub best_player: usize,
	pub current_player: usize,

	pub setting: Setting,

	pub players: Vec<Player>,
	pub teams: Vec<Team>,
	pub round_index: usize,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(Clone, PartialEq, Error, Debug, Serialize, Deserialize)]
pub enum GameError {
	#[error("Can't do during this state")]
	WrongTime,
	#[error("The wish is not legal")]
	IllegalWish,
	#[error("The current wish is unfulfilled")]
	UnfulfilledWish,
	#[error("The trick can't beat the current one")]
	TrickTooWeak,
	#[error("The cards don't form the given trick")]
	IllegalTrick,
	#[error("Player does not own the needed cards")]
	MissingCards,
}

// #[wasm_bindgen]
impl Game {
	pub fn new(setting: Setting) -> Self {
		let num_teams = setting.num_teams();
		let teamid_of = |plr_id: PlayerID| match setting.team_choosing {
			TeamChoosing::None => plr_id,
			TeamChoosing::Periodic(n) => plr_id % n,
		};

		let players = (0..setting.num_players)
			.map(teamid_of)
			.map(Player::new)
			.collect();

		Self {
			phase: Phase::None,
			wished_number: None,
			best_trick: None,
			played_cards: Cardset::default(),
			hidden_cards: Cardset::default(),

			first_finished: None,
			best_player: 0,
			current_player: 0,

			setting,

			players,
			teams: vec![Team::default(); num_teams],
			round_index: 0,
		}
	}

	pub fn clear_turn_data(&mut self) {
		self.best_trick = None;
		self.played_cards.clear();
	}

	pub fn clear_round_data(&mut self) {
		self.clear_turn_data();

		self.hidden_cards.clear();
		self.phase = Phase::Distributing;
		self.first_finished = None;
		self.wished_number = None;
	}

	/// Start a new round, where everyone has the cards to decide Grand Tichu.
	/// This does not evaluate the results from the current round (see `end_round`).
	pub fn start_new_round(&mut self) {
		for plr in self.players.iter_mut() {
			plr.clear_round_data();
			plr.num_cards = self.setting.num_cards_gt;
		}

		self.clear_round_data();
	}

	/// Start exchanging cards
	pub fn start_exchange(&mut self) {
		self.phase = Phase::Exchange;
	}

	/// Returns true when it's time to start exchanging, i.e. everyone got the remaining cards
	pub fn should_start_exchange(&self) -> bool {
		self.phase == Phase::Distributing && self.players.iter().all(|plr| plr.finished())
	}

	/// Returns true when it's time to evaluate the exchange
	pub fn should_end_exchange(&self) -> bool {
		self.phase == Phase::Exchange && self.players.iter().all(|p| p.has_exchanged)
	}

	/// Ends the round and handles the points
	pub fn end_round(&mut self) {
		if self.best_trick.is_some() {
			self.take_cards();
		}

		// Give won cards of unfinished players to the player that finished first
		if let Some(first_plr) = self.first_finished {
			let mut gain = Cardset::new();

			let unfinished = self.players.iter_mut().filter(|plr| !plr.finished());

			for plr in unfinished {
				gain.merge(&plr.won_cards);
				plr.won_cards.clear();
			}

			self.players[first_plr].won_cards.merge(&gain);
		}

		// Give hand cards of unfinished players (who are all in the same team) to the next team.
		// The client doesn't know these hands, but they're exactly the dealt cards nobody has won.
		if let Some(plr_id) = self.players.iter().position(|plr| !plr.finished()) {
			let next_team = (self.players[plr_id].team_id + 1) % self.teams.len();
			let receiver = self.get_players_of_team(next_team)[0];

			let mut hands = self.setting.get_deck();
			hands.erase_set(&self.hidden_cards);
			for plr in self.players.iter() {
				hands.erase_set(&plr.won_cards);
			}

			self.players[receiver].won_cards.merge(&hands);
		}

		// Add points to the team
		for plr in self.players.iter() {
			let team_id = plr.team_id;
			let points = plr.won_cards.count_points();
			self.teams[team_id].points += points;
		}

		self.round_index += 1;
	}

	/// Return the next player in the player's team
	fn next_player_of_team(&self, plr: usize) -> usize {
		let team_id = self.players[plr].team_id;
		let plrs = self.get_players_of_team(team_id);
		let idx = plrs.iter().position(|&id| id == plr).unwrap_or(0);

		plrs[(idx + 1) % plrs.len()]
	}

	/// Takes the current cards and gives them to the `last_player`
	/// (i.e. give the cards to the player with the best trick)
	fn take_cards(&mut self) {
		let rule = match &self.best_trick {
			Some(trick) => trick.rule(),
			None => return,
		};

		rule.on_win(self);
	}

	/// Proceed to the next player that will act next
	fn proceed_to_next_player(&mut self) {
		let num_players = self.players.len();
		let end = self.best_player;
		let mut cur = (self.current_player + 1) % num_players;

		while self.players[cur].finished() && cur != end {
			cur = (cur + 1) % num_players;
		}

		self.current_player = cur;
	}

	fn handle_finish(&mut self, plr_id: usize) {
		self.players[plr_id].finished = true;

		if self.first_finished.is_none() {
			self.handle_tichu(plr_id);
		}

		let teams = self.teams.len();
		let mut num_plrs = vec![0; teams];
		let mut finished_plrs = vec![0; teams];

		for plr in self.players.iter() {
			num_plrs[plr.team_id] += 1;
			finished_plrs[plr.team_id] += plr.finished() as i32;
		}

		let num_finished_teams = num_plrs
			.iter()
			.zip(finished_plrs.iter())
			.filter(|(&total, &finished)| total == finished)
			.count();

		let num_at_least_one = finished_plrs.iter().filter(|&x| *x != 0).count();

		println!("Finish ratio: {} {}", num_finished_teams, num_at_least_one);

		// One team finished and no other player of another team did!
		let is_fast_finish = num_finished_teams == 1 && num_at_least_one == 1;
		if self.setting.has_teams() && is_fast_finish {
			// Give extra points for finishing fast
			let team_id = self.players[plr_id].team_id;
			self.teams[team_id].points += self.setting.fast_finish_points;
		}
	}

	/// Play the trick
	/// This will not check if the trick is legal to play!
	pub fn play_trick(&mut self, trick: Trick, plr_id: usize) {
		let cards = trick.cards.clone();
		let rule = trick.rule();
		let power = rule.played_power(&trick, self.best_trick.as_ref());

		self.played_cards.merge(&cards);
		self.best_player = plr_id;
		self.current_player = plr_id;

		let plr = &mut self.players[plr_id];
		plr.num_cards -= cards.len();
		plr.cards.erase_set(&cards);

		// See if wish is fulfilled
		if let Some(wish) = self.wished_number {
			if cards.count_number(wish) > 0 {
				self.wished_number = None;
			}
		}

		// Check if player finished
		if self.players[plr_id].num_cards == 0 {
			self.handle_finish(plr_id);
		}

		let played_trick = Trick { power, ..trick };
		rule.on_play(self, played_trick, plr_id);
	}

	/// Wish for a number
	/// This will not check for legality!
	pub fn wish(&mut self, wish: u8) {
		self.wished_number = Some(wish);
	}

	/// Make the current player fold
	/// This will not check for legality!
	pub fn fold(&mut self) {
		self.proceed_to_next_player();

		if self.current_player == self.best_player {
			self.take_cards();
		}
	}

	/// Returns true when the given player can pass
	pub fn can_fold(&self, plr_id: usize) -> bool {
		if self.phase != Phase::Playing || self.current_player != plr_id {
			return false;
		}

		let trick = match &self.best_trick {
			Some(tr) => tr,
			None => return false,
		};

		if let Some(num) = self.wished_number {
			let hand = &self.players[plr_id].cards;

			if can_fulfill(hand, trick, num) {
				return false;
			}
		}

		true
	}

	/// Start playing
	pub fn start_playing(&mut self) {
		self.phase = Phase::Playing;
		for plr in self.players.iter_mut() {
			plr.finished = false;
		}

		self.current_player = self
			.players
			.iter()
			.position(|plr| plr.cards.contains(ONE))
			.unwrap_or(0);

		self.best_player = self.current_player;
	}

	fn handle_tichu(&mut self, plr_id: usize) {
		self.first_finished = Some(plr_id);

		for (id, plr) in self.players.iter().enumerate() {
			let points = match plr.tichu {
				TichuState::Tichu => self.setting.tichu_points,
				TichuState::GrandTichu => self.setting.grand_tichu_points,
				_ => continue,
			};
			let sign = if id == plr_id { 1 } else { -1 };

			self.teams[plr.team_id].points += sign * points;
		}
	}

	/// Handles the exchange
	pub fn handle_exchange(&mut self) {
		let num_players = self.players.len();
		let matrix = self.get_exchange_matrix();

		for (id, plr) in self.players.iter_mut().enumerate() {
			for &card in matrix[id].iter() {
				if card.is_legal() {
					plr.cards.erase(card);
				}
			}
			for sender in (0..num_players).filter(|&sid| sid != id) {
				plr.cards.insert(matrix[sender][id]);
			}

			plr.exchange.clear();
		}
	}

	/// Replace the exchanged cards of the player with the received ones
	pub fn receive_cards(&mut self, cards: Vec<Card>, plr_id: usize) {
		let plr = &mut self.players[plr_id];

		for card in std::mem::take(&mut plr.exchange) {
			plr.cards.erase(card);
		}
		plr.cards.merge(&Cardset::from(cards));
	}

	/// The player calls Grand Tichu, Tichu or nothing, and gets the remaining cards
	/// This will not check if it's a legal move!
	pub fn get_cards(&mut self, plr_id: usize) {
		self.players[plr_id].finished = true;
		self.players[plr_id].num_cards = self.cards_per_player();
	}

	/// Announce a Tichu (GT or normal)
	/// This will not check if it's a legal move!
	pub fn announce(&mut self, tichu: TichuState, plr_id: usize) {
		self.players[plr_id].tichu = tichu;

		// Immediately subtract points if someone already finished
		if self.first_finished.is_some() {
			let points = match tichu {
				TichuState::Tichu => self.setting.tichu_points,
				TichuState::GrandTichu => self.setting.grand_tichu_points,
				_ => 0,
			};

			let team_id = self.players[plr_id].team_id;
			self.teams[team_id].points -= points;
		}
	}

	/// Gives away the current cards to the given player
	/// If the current phase is not Phase::GiveAway, this does nothing
	pub fn give_away(&mut self, plr_id: usize) {
		if self.phase == Phase::GiveAway {
			self.players[plr_id].won_cards.merge(&self.played_cards);
			self.played_cards.clear();
			self.best_trick = None;

			self.phase = Phase::Playing;

			if self.players[self.current_player].finished() {
				self.proceed_to_next_player();
			}
		}
	}

	/// Sets the exchanging cards of a player
	/// This will not check if it's a legal move!
	pub fn exchange(&mut self, cards: Vec<Card>, plr_id: usize) {
		self.players[plr_id].exchange = cards;
		self.players[plr_id].has_exchanged = true;
	}

	/// Takes back the exchanging cards of a player
	/// This will not check if it's a legal move!
	pub fn undo_exchange(&mut self, plr_id: PlayerID) {
		self.players[plr_id].exchange.clear();
		self.players[plr_id].has_exchanged = false;
	}

	/// Checks whether the given Trick (and wish) is legally playable by the plr
	pub fn legal_to_play(
		&self,
		trick: &Trick,
		wish: Option<u8>,
		plr_id: usize,
	) -> Result<(), GameError> {
		let cards = &trick.cards;
		let hand = &self.players[plr_id].cards;

		if self.phase != Phase::Playing || self.players[plr_id].finished() {
			return Err(GameError::WrongTime);
		}
		// Don't trust the client that the cards actually form this trick
		if !parse_all_tricks(cards.clone()).contains(trick) {
			return Err(GameError::IllegalTrick);
		}
		if !self.players[plr_id].cards.contains_set(cards.clone()) {
			println!("Player doesn't not have the cards!");
			return Err(GameError::MissingCards);
		}
		if let Some(num) = wish {
			let in_range = (1..NUMBER_END as u8).contains(&num);

			if !cards.contains(ONE) || !in_range {
				return Err(GameError::IllegalWish);
			}
		}

		if plr_id != self.current_player {
			// Only bombs can be played out of turn, if a trick was already played
			if !trick.is_bomb() || self.best_trick.is_none() {
				return Err(GameError::WrongTime);
			}
		}

		let best = match &self.best_trick {
			Some(trick) => trick,
			None => {
				// no best trick, so there might be a wish
				let res = if let Some(wish) = self.wished_number {
					cards.count_number(wish) != 0 || hand.count_number(wish) == 0
				} else {
					true
				};

				if res {
					return Ok(());
				} else {
					return Err(GameError::UnfulfilledWish);
				}
			}
		};

		// Check if the wish is considered. It doesn't matter for bombs played out of turn.
		if let Some(wish) = self.wished_number {
			let must_fulfill = plr_id == self.current_player && can_fulfill(hand, best, wish);

			if must_fulfill && cards.count_number(wish) == 0 {
				return Err(GameError::UnfulfilledWish);
			}
		}

		if trick.can_beat(best) {
			Ok(())
		} else {
			Err(GameError::TrickTooWeak)
		}
	}

	/// Checks whether the given player can legally exchange the given cards
	pub fn can_exchange(&self, cards: &[Card], plr_id: usize) -> bool {
		let plr = &self.players[plr_id];
		let is_time = self.phase == Phase::Exchange && !plr.has_exchanged;

		if !is_time || cards.iter().any(|card| !card.is_legal()) {
			return false;
		}

		// Each other player gets a different card
		let num_others = self.players.len() - 1;
		let set = Cardset::from(cards.iter().copied());
		let is_complete = cards.len() == num_others && set.len() == num_others;

		is_complete && plr.cards.contains_set(set)
	}

	/// Checks whether the given player can take back the exchanging cards
	pub fn can_undo_exchange(&self, plr_id: PlayerID) -> bool {
		self.phase == Phase::Exchange && self.players[plr_id].has_exchanged
	}

	pub fn has_announced(&self, plr_id: usize) -> bool {
		self.players
			.get(plr_id)
			.map(Player::has_announced)
			.unwrap_or(false)
	}

	/// Checks whether the given player can announce Tichu
	pub fn can_announce_tichu(&self, plr_id: usize) -> bool {
		let num_cards = self.players.get(plr_id).map(|p| p.num_cards).unwrap_or(0);
		let has_announced = self.has_announced(plr_id);

		let phase_condition = match self.phase {
			Phase::Distributing | Phase::Exchange => true,
			Phase::Playing => num_cards == self.cards_per_player(),
			_ => false,
		};

		!has_announced && phase_condition
	}

	/// Checks whether the given player can announce Grand Tichu
	pub fn can_announce_grand_tichu(&self, plr_id: usize) -> bool {
		let num_cards = self.players.get(plr_id).map(|p| p.num_cards).unwrap_or(0);
		let has_announced = self.has_announced(plr_id);

		let phase_condition = match self.phase {
			Phase::Distributing => num_cards == self.setting.num_cards_gt,
			_ => false,
		};

		!has_announced && phase_condition
	}

	/// Checks whether the given player can announce the given state
	pub fn can_announce(&self, state: TichuState, plr_id: usize) -> bool {
		match state {
			TichuState::Tichu => self.can_announce_tichu(plr_id),
			TichuState::GrandTichu => self.can_announce_grand_tichu(plr_id),
			_ => false,
		}
	}

	/// Checks whether the given player can get the remaining cards (and call Grand Tichu)
	pub fn can_get_cards(&self, plr_id: usize) -> bool {
		let finished = self
			.players
			.get(plr_id)
			.map(Player::finished)
			.unwrap_or(true);

		self.phase == Phase::Distributing && !finished
	}

	/// Checks whether the given 'plr_id' can give the cards away to 'target'.
	pub fn can_give_away(&self, target: usize, plr_id: usize) -> bool {
		if self.players.len() <= target {
			return false;
		}

		let tid1 = self.players[plr_id].team_id;
		let tid2 = self.players[target].team_id;

		self.phase == Phase::GiveAway && self.current_player == plr_id && tid1 != tid2
	}

	/// Returns the player IDs of the given team ID.
	pub fn get_players_of_team(&self, team_id: usize) -> Vec<usize> {
		self.players
			.iter()
			.enumerate()
			.filter(|(_, plr)| plr.team_id == team_id)
			.map(|(idx, _)| idx)
			.collect()
	}

	/// Returns the number of finished players
	pub fn num_finished_players(&self) -> usize {
		self.players.iter().filter(|p| p.finished()).count()
	}

	/// Returns the number of unfinished players
	pub fn num_unfinished_players(&self) -> usize {
		self.players.len() - self.num_finished_players()
	}

	/// Returns the number of unfinished teams
	pub fn num_unfinished_teams(&self) -> usize {
		let mut finished = vec![true; self.teams.len()];

		for plr in self.players.iter() {
			finished[plr.team_id] = finished[plr.team_id] && plr.finished();
		}

		finished.iter().filter(|&b| !b).count()
	}

	pub fn has_folded(&self, plr_id: PlayerID) -> bool {
		if self.best_trick.is_none() {
			return false;
		}

		let n = self.players.len();

		let idx_curplr = (self.current_player + n - self.best_player) % n;
		let idx_plr = (plr_id + n - self.best_player) % n;

		0 < idx_plr && idx_plr < idx_curplr
	}

	/// Returns true if the round should end
	pub fn should_round_end(&self) -> bool {
		let must_be_won = match &self.best_trick {
			Some(trick) => trick.rule().must_be_won(),
			None => false,
		};

		self.phase == Phase::Playing && !must_be_won && self.num_unfinished_teams() <= 1
	}

	/// Returns true if the game should end
	pub fn should_game_end(&self) -> bool {
		match self.setting.end_condition {
			EndCondition::Points(points) => {
				let mx = self
					.teams
					.iter()
					.map(|team| team.points)
					.max()
					.unwrap_or(i32::MIN);

				let num_best = self.teams.iter().filter(|team| team.points == mx).count();

				points <= mx && num_best == 1
			}
			EndCondition::Rounds(n) => self.round_index >= n,
		}
	}

	/// Returns true if the last round has ended.
	/// The points alone aren't enough, since a Tichu already counts during the round.
	pub fn is_over(&self) -> bool {
		self.should_round_end() && self.should_game_end()
	}

	/// Return an ordered list of team IDs starting with the best team
	pub fn rank_teams(&self) -> Vec<usize> {
		let mut v: Vec<_> = (0..self.teams.len()).collect();
		v.sort_by_key(|&id| self.teams[id].points);
		v.reverse();
		v
	}

	/// Returns how many cards a player receives
	pub fn cards_per_player(&self) -> usize {
		self.setting.cards_per_player()
	}

	/// Clone the gamestate with only public information
	pub fn public_clone(&self) -> Self {
		let mut state = self.clone();

		for plr in state.players.iter_mut() {
			plr.cards.clear();
			plr.exchange.clear();
		}

		state
	}

	/// Returns the best trick on the table
	/// Returns None if no trick was played yet.
	pub fn get_best_trick(&self) -> Option<Trick> {
		self.best_trick.clone()
	}
}

// Methods used by the hooks in `TrickRule`
impl Game {
	/// Gives the played cards to the `last_player`, who leads next
	fn collect_trick(&mut self) {
		self.current_player = self.best_player;
		let plr = &mut self.players[self.best_player];
		plr.won_cards.merge(&self.played_cards);

		self.played_cards.clear();
		self.best_trick = None;

		if self.players[self.best_player].finished() {
			self.proceed_to_next_player();
		}
	}

	/// Lets the next player of the same team lead
	fn pass_lead_to_partner(&mut self, plr_id: PlayerID) {
		let next = self.next_player_of_team(plr_id);
		self.current_player = next;
		self.best_player = next;

		if self.players[next].finished() {
			self.proceed_to_next_player();
		}
	}
}

impl Game {
	/// Return a 2D vector with v{i,j} = the card player i gives to player j
	pub fn get_exchange_matrix(&self) -> Vec<Vec<Card>> {
		let num_players = self.players.len();
		let mut cards = vec![vec![Card::new(5, 5); num_players]; num_players];

		// Determine which players receive which cards
		for (id, plr) in self.players.iter().enumerate() {
			for (i, &card) in plr.exchange.iter().enumerate() {
				let push_plr = (id + i + 1) % num_players;
				cards[id][push_plr] = card;
			}
		}

		cards
	}
}
