//! The game from the view of a single player.
//!
//! - `handle_event` takes an event from the server and returns the one-off effects
//! - `view` returns everything the website has to display
//! - `try_action` checks an action of the player before it's sent to the server
//!
//! The rules themselves are in `Game` (see event.rs), which the server uses too.

use crate::*;

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub enum ViewPhase {
	Waiting,
	Distributing,
	Exchange,
	Playing,
	GiveAway,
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
	SettingChanged,
	Bomb,
	Dog { trick: Trick },
	Called { plr_id: PlayerID, tichu: TichuState },
	Wished { plr_id: PlayerID, number: u8 },
	GotCards { plr_id: PlayerID },
	ReceivedCards { cards: Vec<ReceivedCard> },
	ReceivedDragon { plr_id: PlayerID },
	RoundEnded { trick_opt: Option<Trick> },
}

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Serialize)]
pub struct PlayerView {
	pub num_cards: usize,
	pub tichu: Option<TichuState>,

	pub is_deciding: bool,
	pub is_finished: bool,
	pub has_folded: bool,
	pub has_best_trick: bool,

	// Usually private information
	pub hand: Vec<Card>,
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

	/// The best trick, until someone wins it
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

#[wasm_bindgen]
pub struct GameClient {
	/// Spectators don't have one
	player_id_opt: Option<PlayerID>,
	game: Game,
}

#[wasm_bindgen]
impl GameClient {
	#[wasm_bindgen(constructor)]
	pub fn new(player_id_opt: Option<PlayerID>) -> Self {
		Self {
			player_id_opt,
			game: Game::new(Setting::default()),
		}
	}

	/// Handle an event from the server
	pub fn handle_event(&mut self, event: Event) -> Vec<Effect> {
		let mut effects = self.get_effects(&event);
		let is_action = matches!(event, Event::Action(..));

		self.game.handle_event(event, self.player_id_opt);

		if is_action && self.game.is_round_over() {
			let trick_opt = self.game.best_trick_opt.clone().map(|best| best.trick);
			self.game.end_round();
			effects.push(Effect::RoundEnded { trick_opt });
		}

		effects
	}

	/// Returns the event to send to the server, or nothing if the action is illegal
	pub fn try_action(&self, action: Action) -> Option<Event> {
		let plr_id = self.player_id_opt?;
		self.game.check_action(&action, plr_id).ok()?;
		Some(Event::Action(action, plr_id))
	}

	pub fn setting(&self) -> Setting {
		self.game.setting.clone()
	}

	/// Returns everything that has to be displayed
	pub fn view(&self) -> View {
		let phase = self.get_phase();
		let game_ref = &self.game;
		let players = self.get_players(phase);
		let own_view_opt = self.player_id_opt.map(|id| players[id].clone());
		let (hand, exchange) = own_view_opt
			.map(|plr| (plr.hand, plr.exchange))
			.unwrap_or_default();

		let can = |check: fn(&Game, PlayerID) -> bool| {
			// Spectators can't do anything
			self.player_id_opt.is_some_and(|id| check(game_ref, id))
		};
		// The finished round stays visible for a while, but nobody can play anymore
		let is_round_over = game_ref.is_round_over();
		let has_turn =
			!is_round_over && matches!(phase, ViewPhase::Playing | ViewPhase::GiveAway);
		let is_on_turn = has_turn && self.player_id_opt == Some(game_ref.current_player);

		View {
			phase,
			current_player_opt: has_turn.then_some(game_ref.current_player),

			hand,
			exchange,
			trick_opt: game_ref.get_best_trick(),
			wish_opt: game_ref.wished_number,

			players,
			teams: get_teams(game_ref),
			ranking: game_ref.rank_teams(),

			is_on_turn,
			can_play: phase == ViewPhase::Playing
				&& !is_round_over
				&& (is_on_turn || self.can_bomb()),
			can_fold: can(Game::can_fold),
			can_call_tichu: can(Game::can_call_tichu),
			can_call_grand_tichu: can(Game::can_call_grand_tichu),
			can_get_cards: can(Game::can_get_cards),
			can_exchange: can(Game::can_exchange),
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
}

fn get_action_effects(action: &Action, plr_id: PlayerID) -> Vec<Effect> {
	let effect = match action {
		Action::Play(_, Some(number)) => Effect::Wished {
			plr_id,
			number: *number,
		},
		// A bomb never contains the One, so there's no wish
		Action::Play(trick, _) if trick.is_bomb() => Effect::Bomb,
		Action::Play(trick, _) if trick.kind == TrickKind::Dog => Effect::Dog {
			trick: trick.clone(),
		},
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
	/// Bombs can also be played when the player isn't on turn
	fn can_bomb(&self) -> bool {
		let plr_id = match self.player_id_opt {
			Some(id) => id,
			None => return false,
		};

		let all_tricks = possible_tricks(&self.game.players[plr_id].cards);

		all_tricks
			.iter()
			.filter(|trick| trick.is_bomb())
			.any(|trick| self.game.check_play(trick, None, plr_id).is_ok())
	}

	fn get_phase(&self) -> ViewPhase {
		if self.game.is_game_over() {
			return ViewPhase::GameOver;
		}

		match self.game.phase {
			Phase::None => ViewPhase::Waiting,
			Phase::Distributing => ViewPhase::Distributing,
			Phase::Exchange => ViewPhase::Exchange,
			Phase::Playing => ViewPhase::Playing,
			Phase::GiveAway => ViewPhase::GiveAway,
		}
	}

	fn get_players(&self, phase: ViewPhase) -> Vec<PlayerView> {
		let game = &self.game;
		let best_player_opt = game.best_trick_opt.as_ref().map(|best| best.owner);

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
					has_folded: game.has_folded(id),
					has_best_trick: best_player_opt == Some(id),

					hand: get_hand(plr, phase),
					exchange: plr.exchange.clone(),
				}
			})
			.collect()
	}
}

/// The known hand sorted by number, with the special cards at the end
fn get_hand(player: &Player, phase: ViewPhase) -> Vec<Card> {
	match phase {
		ViewPhase::GameOver => return vec![],
		_ => {}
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
