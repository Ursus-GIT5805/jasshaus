//! The game from the view of a single player, or of a spectator (who has no player ID).
//!
//! - `handle_event` takes an event from the server and returns the one-off effects
//! - `view` returns everything the website has to display
//! - `try_action` checks an action of the player before it's sent to the server
//!
//! The rules themselves are in `Game` (see event.rs), which the server uses too.

use crate::*;

// ===== What the website gets =====

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub enum ViewPhase {
	Waiting,
	Distributing,
	Exchange,
	Playing,
	GiveAway,
	RoundEnd,
	GameOver,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Serialize)]
pub struct ReceivedCard {
	pub plr_id: PlayerID,
	pub card: Card,
}

/// Something that happens once, such as a speech bubble
#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Serialize)]
pub enum Effect {
	/// The interface must be set up again
	SettingChanged,
	/// Someone played a bomb
	Bomb,
	Dog,
	Called {
		plr_id: PlayerID,
		tichu: TichuState,
	},
	Wished {
		plr_id: PlayerID,
		number: u8,
	},
	GotCards {
		plr_id: PlayerID,
	},
	ReceivedCards {
		cards: Vec<ReceivedCard>,
	},
	ReceivedDragon {
		plr_id: PlayerID,
	},
	RoundEnded,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Serialize)]
pub struct PlayerView {
	pub num_cards: usize,
	pub tichu: Option<TichuState>,
	/// The others wait for a decision of this player
	pub is_deciding: bool,
	pub is_finished: bool,
	pub has_folded: bool,
	pub has_best_trick: bool,

	/// Empty if the cards aren't known. Spectators know the cards of everyone.
	pub hand: Vec<Card>,
	/// The cards the player committed to exchange, which aren't in `hand`
	pub exchange: Vec<Card>,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Serialize)]
pub struct TeamView {
	pub players: Vec<PlayerID>,
	pub points: i32,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Serialize)]
pub struct View {
	pub phase: ViewPhase,
	pub current_player_opt: Option<PlayerID>,

	/// The own cards, always empty for spectators
	pub hand: Vec<Card>,
	/// The cards the player committed to exchange, starting with the one for the next player
	pub exchange: Vec<Card>,
	/// The last played trick, it stays visible after someone won it
	pub trick_opt: Option<Trick>,
	pub wish_opt: Option<u8>,

	pub players: Vec<PlayerView>,
	pub teams: Vec<TeamView>,
	/// Team IDs, starting with the best
	pub ranking: Vec<TeamID>,

	pub is_on_turn: bool,
	pub can_play: bool,
	pub can_fold: bool,
	pub can_call_tichu: bool,
	pub can_call_grand_tichu: bool,
	/// The player has to call Grand Tichu, Tichu or nothing
	pub can_get_cards: bool,
	pub can_exchange: bool,
	pub must_give_away: bool,
}

// ===== Client =====

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Status {
	Waiting,
	Running,
	Over,
}

/// The finished round stays visible until `close_round`,
/// while `GameClient::game` is already in the next one.
struct FinishedRound {
	game: Game,
	trick_opt: Option<Trick>,
}

#[wasm_bindgen]
pub struct GameClient {
	/// Spectators don't have one
	player_id_opt: Option<PlayerID>,
	game: Game,
	status: Status,

	trick_opt: Option<Trick>,
	finished_opt: Option<FinishedRound>,
}

#[wasm_bindgen]
impl GameClient {
	#[wasm_bindgen(constructor)]
	pub fn new(player_id_opt: Option<PlayerID>) -> Self {
		Self {
			player_id_opt,
			game: Game::new(Setting::default()),
			status: Status::Waiting,
			trick_opt: None,
			finished_opt: None,
		}
	}

	/// Handle an event from the server
	pub fn handle_event(&mut self, event: Event) -> Vec<Effect> {
		let mut effects = self.get_effects(&event);
		let can_end_round = matches!(
			event,
			Event::Action(Action::Play(..) | Action::Fold | Action::GiveAway(_), _)
		);
		let new_status_opt = match event {
			Event::Setting(_) => Some(Status::Waiting),
			Event::NewGame | Event::State(..) => Some(Status::Running),
			_ => None,
		};

		self.update_table(&event);
		self.game.handle_event(event, self.player_id_opt);

		if let Some(status) = new_status_opt {
			self.reset(status);
		}
		if can_end_round && self.game.is_round_over() {
			self.finish_round();
			effects.push(Effect::RoundEnded);
		}

		effects
	}

	/// Returns the event to send to the server, or nothing if the action is illegal
	pub fn try_action(&self, action: Action) -> Option<Event> {
		if !self.can_act() {
			return None;
		}

		let plr_id = self.player_id_opt?;
		self.game.check_action(&action, plr_id).ok()?;
		Some(Event::Action(action, plr_id))
	}

	/// Returns the legal tricks which use exactly the given cards, starting with the strongest
	pub fn get_legal_tricks(&self, cards: Vec<Card>) -> Vec<Trick> {
		if !self.can_act() {
			return vec![];
		}

		let mut tricks = parse_all_tricks(Cardset::from(cards));
		tricks.retain(|trick| self.is_legal_trick(trick));
		tricks.sort_by_key(|trick| (trick.rule().tier(), trick.power));
		tricks.reverse();
		tricks
	}

	pub fn setting(&self) -> Setting {
		self.game.setting.clone()
	}

	/// Continue with the next round
	pub fn close_round(&mut self) {
		self.finished_opt = None;
	}

	/// Returns everything that has to be displayed
	pub fn view(&self) -> View {
		let phase = self.get_phase();
		let game = self.get_visible_game();
		let players = self.get_players(phase);
		let own_view_opt = self.player_id_opt.map(|id| players[id].clone());
		let (hand, exchange) = own_view_opt
			.map(|plr| (plr.hand, plr.exchange))
			.unwrap_or_default();

		let can = |check: fn(&Game, PlayerID) -> bool| {
			// Spectators can't do anything
			self.player_id_opt.is_some_and(|id| check(game, id))
		};
		let has_turn = matches!(phase, ViewPhase::Playing | ViewPhase::GiveAway);
		let is_on_turn = has_turn && self.player_id_opt == Some(game.current_player);

		View {
			phase,
			current_player_opt: has_turn.then_some(game.current_player),

			hand,
			exchange,
			trick_opt: self.get_visible_trick(),
			wish_opt: game.wished_number,

			players,
			teams: get_teams(game),
			ranking: game.rank_teams(),

			is_on_turn,
			can_play: phase == ViewPhase::Playing && (is_on_turn || self.can_bomb()),
			can_fold: can(Game::can_fold),
			can_call_tichu: can(Game::can_call_tichu),
			can_call_grand_tichu: can(Game::can_call_grand_tichu),
			can_get_cards: self.can_act() && can(Game::can_get_cards),
			can_exchange: phase == ViewPhase::Exchange
				&& can(|game, id| !game.players[id].has_exchanged),
			must_give_away: phase == ViewPhase::GiveAway && is_on_turn,
		}
	}
}

// Events ------

impl GameClient {
	/// Must be called before the event is applied
	fn get_effects(&self, event: &Event) -> Vec<Effect> {
		let effect = match event {
			Event::Action(action, plr_id) => return get_action_effects(action, *plr_id),
			Event::Setting(_) | Event::State(..) => Effect::SettingChanged,
			Event::ExchangeCardsReceived(cards) => Effect::ReceivedCards {
				cards: self.get_received_cards(cards),
			},
			_ => return vec![],
		};

		vec![effect]
	}

	/// The first card is from the next player, the second from the one after, etc.
	fn get_received_cards(&self, cards: &[Card]) -> Vec<ReceivedCard> {
		let Some(own_id) = self.player_id_opt else {
			return vec![];
		};
		let num_players = self.game.players.len();

		cards
			.iter()
			.enumerate()
			.map(|(i, card)| ReceivedCard {
				plr_id: (own_id + i + 1) % num_players,
				card: *card,
			})
			.collect()
	}

	/// Keep track of what `Game` doesn't remember
	fn update_table(&mut self, event: &Event) {
		match event {
			Event::Action(Action::Play(trick, _), _) => {
				// The power of a single Phoenix depends on the card below
				let table_opt = self.game.best_trick.as_ref();
				let power = trick.rule().played_power(trick, table_opt);
				self.trick_opt = Some(Trick {
					power,
					..trick.clone()
				});
			}
			Event::Action(Action::GiveAway(_), _) | Event::StartPhase(Phase::Distributing) => {
				self.trick_opt = None
			}
			_ => {}
		}
	}

	fn reset(&mut self, status: Status) {
		self.status = status;
		self.trick_opt = self.game.best_trick.clone();
		self.finished_opt = None;

		// After joining, the game could've already ended
		if self.game.is_game_over() {
			self.status = Status::Over;
		}
	}

	fn finish_round(&mut self) {
		self.game.end_round();

		if self.game.is_goal_reached() {
			self.status = Status::Over;
		}

		self.finished_opt = Some(FinishedRound {
			game: self.game.clone(),
			trick_opt: self.trick_opt.clone(),
		});
	}
}

fn get_action_effects(action: &Action, plr_id: PlayerID) -> Vec<Effect> {
	let effect = match action {
		Action::Play(_, Some(number)) => Effect::Wished {
			plr_id,
			number: *number,
		},
		// A bomb never contains the One, so there's no wish
		Action::Play(trick, _) if trick.is_bomb() => Effect::Bomb,
		Action::Play(trick, _) if trick.kind == TrickKind::Dog => Effect::Dog,
		Action::FinishDistribution => Effect::GotCards { plr_id },
		Action::Call(tichu) => Effect::Called {
			plr_id,
			tichu: *tichu,
		},
		Action::GiveAway(target) => Effect::ReceivedDragon { plr_id: *target },
		_ => return vec![],
	};

	vec![effect]
}

// View ------

impl GameClient {
	fn can_act(&self) -> bool {
		self.status == Status::Running && self.finished_opt.is_none()
	}

	fn is_legal_trick(&self, trick: &Trick) -> bool {
		self.player_id_opt
			.is_some_and(|id| self.game.check_play(trick, None, id).is_ok())
	}

	/// Bombs can also be played when the player isn't on turn
	fn can_bomb(&self) -> bool {
		let Some(own_id) = self.player_id_opt else {
			return false;
		};

		possible_tricks(&self.game.players[own_id].cards)
			.iter()
			.filter(|trick| trick.is_bomb())
			.any(|trick| self.is_legal_trick(trick))
	}

	fn get_visible_game(&self) -> &Game {
		match &self.finished_opt {
			Some(round) => &round.game,
			None => &self.game,
		}
	}

	fn get_visible_trick(&self) -> Option<Trick> {
		match &self.finished_opt {
			Some(round) => round.trick_opt.clone(),
			None => self.trick_opt.clone(),
		}
	}

	fn get_phase(&self) -> ViewPhase {
		if self.finished_opt.is_some() {
			return ViewPhase::RoundEnd;
		}

		match self.status {
			Status::Waiting => ViewPhase::Waiting,
			Status::Over => ViewPhase::GameOver,
			Status::Running => match self.game.phase {
				Phase::None => ViewPhase::Waiting,
				Phase::Distributing => ViewPhase::Distributing,
				Phase::Exchange => ViewPhase::Exchange,
				Phase::Playing => ViewPhase::Playing,
				Phase::GiveAway => ViewPhase::GiveAway,
			},
		}
	}

	/// The known hand sorted by number, with the special cards at the end
	fn get_hand(&self, player: &Player, phase: ViewPhase) -> Vec<Card> {
		if phase == ViewPhase::GameOver {
			return vec![];
		}

		let mut cards = player.cards.clone();
		// They're still in the hand until everyone has exchanged
		for card in player.exchange.iter() {
			cards.erase(*card);
		}

		let mut hand = cards.as_vec();
		hand.sort_by_key(|card| (card.color == SPECIAL_COLOR, card.number));
		hand
	}

	fn get_players(&self, phase: ViewPhase) -> Vec<PlayerView> {
		let game = self.get_visible_game();
		let is_visible_trick_best = game.best_trick.is_some();

		game.players
			.iter()
			.enumerate()
			.map(|(id, plr)| {
				// While distributing, `finished` means that the player has decided
				let is_deciding = match phase {
					ViewPhase::Distributing => !plr.finished,
					ViewPhase::Exchange => !plr.has_exchanged,
					_ => false,
				};
				let is_before_playing =
					matches!(phase, ViewPhase::Distributing | ViewPhase::Exchange);
				let is_finished = plr.finished && !is_before_playing;

				PlayerView {
					num_cards: plr.num_cards,
					tichu: plr.tichu,
					is_deciding,
					is_finished,
					has_folded: self.game.has_folded(id),
					has_best_trick: is_visible_trick_best && game.best_player == id,

					hand: self.get_hand(plr, phase),
					exchange: plr.exchange.clone(),
				}
			})
			.collect()
	}
}

fn get_teams(game: &Game) -> Vec<TeamView> {
	game.teams
		.iter()
		.enumerate()
		.map(|(team_id, team)| TeamView {
			players: game.players_of_team(team_id),
			points: team.points,
		})
		.collect()
}
