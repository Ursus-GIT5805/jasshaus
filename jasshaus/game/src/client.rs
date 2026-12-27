//! The game from the view of a single player.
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
pub enum Phase {
	Waiting,
	Announce,
	Bid,
	Play,
	RoundEnd,
	GameOver,
}

/// Something that happens once, such as a speech bubble.
/// Contains no text, since the names depend on the card skin.
#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, PartialEq, Debug, Serialize)]
pub enum Effect {
	/// The interface must be set up again
	SettingChanged,
	Passed {
		plr_id: usize,
	},
	Announced {
		plr_id: usize,
		playtype: Playtype,
		misere: bool,
		joker_opt: Option<usize>,
	},
	ActivePlaytype {
		plr_id: usize,
		playtype: Playtype,
	},
	ShowPoints {
		plr_id: usize,
		points: i32,
	},
	Shows {
		plr_id: usize,
		shows: Vec<Show>,
	},
	TableShow {
		plr_id: usize,
		points: i32,
	},
	Marriage {
		plr_id: usize,
	},
	RoundEnded,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Debug, Serialize)]
pub struct HandCard {
	pub card: Card,
	pub is_legal: bool,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Debug, Serialize)]
pub struct TrickCard {
	pub card: Card,
	pub plr_id: usize,
	pub is_best: bool,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Debug, Serialize)]
pub struct TeamView {
	pub players: Vec<usize>,
	pub points: i32,
	pub gain_points: i32,
	pub target_opt: Option<i32>,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Debug, Serialize)]
pub struct RoundView {
	pub round: usize,
	pub playtype: Playtype,
	pub active: Playtype,
	pub misere: bool,
	pub joker_opt: Option<usize>,
	pub multiplier: i32,
	pub passed: usize,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Debug, Serialize)]
pub struct PlaytypeOption {
	pub playtype: Playtype,
	pub multiplier: i32,
	pub is_legal: bool,
	pub is_misere_legal: bool,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Debug, Serialize)]
pub struct JokerOption {
	pub multiplier: i32,
	pub is_legal: bool,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub enum PointSource {
	Tricks,
	LastTrick,
	Match,
	Shows,
	Marriage,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Debug, Serialize)]
pub struct PointEntry {
	pub source: PointSource,
	pub points: i32,
}

/// How the points were evaluated with `PointEval::Difference`
#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Debug, Serialize)]
pub struct DifferenceSummary {
	pub points: i32,
	pub target: i32,
	pub bonus: i32,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Debug, Serialize)]
pub struct TeamSummary {
	pub points_before: i32,
	pub points_after: i32,
	pub difference_opt: Option<DifferenceSummary>,
	pub entries: Vec<PointEntry>,
	pub won_cards: Vec<Card>,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Debug, Serialize)]
pub struct View {
	pub phase: Phase,
	pub current_player: usize,
	pub is_on_turn: bool,

	pub hand: Vec<HandCard>,
	pub trick: Vec<TrickCard>,
	pub shows: Vec<Show>,

	pub teams: Vec<TeamView>,
	/// Team IDs, starting with the best
	pub ranking: Vec<usize>,
	pub round: RoundView,

	pub playtypes: Vec<PlaytypeOption>,
	pub jokers: Vec<JokerOption>,
	pub can_pass: bool,
	pub can_show: bool,

	pub summary_opt: Option<Vec<TeamSummary>>,
}

// ===== Client =====

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Status {
	Waiting,
	Running,
	Over,
}

/// The finished round stays visible until the player closes the summary,
/// while `GameClient::game` is already in the next one.
struct FinishedRound {
	game: Game,
	trick: Vec<TrickCard>,
	summary: Vec<TeamSummary>,
}

#[wasm_bindgen]
pub struct GameClient {
	player_id: PlayerID,
	game: Game,
	status: Status,

	/// Unlike `Game::played_cards`, it keeps a full trick until the next card
	trick: Vec<TrickCard>,
	finished_opt: Option<FinishedRound>,
}

#[wasm_bindgen]
impl GameClient {
	#[wasm_bindgen(constructor)]
	pub fn new(player_id: usize) -> Self {
		Self {
			player_id,
			game: Game::new(Setting::default()),
			status: Status::Waiting,
			trick: vec![],
			finished_opt: None,
		}
	}

	/// Handle an event from the server
	pub fn handle_event(&mut self, event: Event) -> Vec<Effect> {
		if let Event::PlayCard(card) = event {
			return self.handle_card(card);
		}

		let effects = self.get_effects(&event);
		let new_status_opt = match event {
			Event::GameSetting(_) => Some(Status::Waiting),
			Event::StartGame(_) | Event::GameState(..) => Some(Status::Running),
			_ => None,
		};

		self.game.handle_event(event, self.player_id);

		if let Some(status) = new_status_opt {
			self.status = status;
			self.trick = self.get_current_trick();
			self.finished_opt = None;
			self.check_already_over();
		}

		effects
	}

	/// Returns the event to send to the server, or nothing if the action is illegal
	pub fn try_action(&mut self, action: Event) -> Option<Event> {
		if self.status != Status::Running || self.finished_opt.is_some() {
			return None;
		}

		self.game.check_event(&action, self.player_id).ok()?;

		// The server doesn't confirm shows, so remember them here
		if let Event::PlayShow(show) = action {
			self.game.play_show(show, self.player_id);
		}

		Some(action)
	}

	pub fn setting(&self) -> Setting {
		self.game.setting.clone()
	}

	/// Continue with the next round
	pub fn close_summary(&mut self) {
		self.finished_opt = None;
	}

	/// Returns everything that has to be displayed
	pub fn view(&self) -> View {
		let phase = self.get_phase();
		let game = self.get_visible_game();

		let is_active = matches!(phase, Phase::Announce | Phase::Bid | Phase::Play);
		let is_on_turn = is_active && game.current_player == self.player_id;

		View {
			phase,
			current_player: game.current_player,
			is_on_turn,

			hand: self.get_hand(phase, is_on_turn),
			trick: self.get_visible_trick(),
			shows: game.players[self.player_id].shows.clone(),

			teams: get_teams(game),
			ranking: game.rank_teams(),
			round: get_round(game),

			playtypes: get_playtypes(game),
			jokers: get_jokers(game),
			can_pass: is_on_turn && game.can_pass(self.player_id),
			can_show: is_on_turn && game.can_show(self.player_id),

			summary_opt: self
				.finished_opt
				.as_ref()
				.map(|round| round.summary.clone()),
		}
	}
}

// Events ------

impl GameClient {
	fn handle_card(&mut self, card: Card) -> Vec<Effect> {
		let plr_id = self.game.current_player;
		let is_best = self.game.would_be_best_card(card);
		let had_marriage = self.game.player_with_played_marriage().is_some();

		if self.game.has_turn_just_started() {
			self.trick.clear();
		}
		if is_best {
			self.trick.iter_mut().for_each(|c| c.is_best = false);
		}
		self.trick.push(TrickCard {
			card,
			plr_id,
			is_best,
		});

		self.game
			.handle_event(Event::PlayCard(card), self.player_id);

		let mut effects = vec![];

		let table_points = self.get_table_show_points();
		if table_points != 0 {
			effects.push(Effect::TableShow {
				plr_id: self.game.current_player,
				points: table_points,
			});
		}

		if let Some(plr_id) = self.game.player_with_played_marriage() {
			if !had_marriage {
				effects.push(Effect::Marriage { plr_id });
			}
		}

		if self.game.is_game_over() || self.game.is_round_over() {
			self.finish_round();
			effects.push(Effect::RoundEnded);
		}

		effects
	}

	/// After joining, the game could've already ended
	fn check_already_over(&mut self) {
		if self.status != Status::Running || !self.game.is_game_over() {
			return;
		}

		// The server doesn't add the points of an unfinished round
		if self.game.cards_played > 0 {
			self.game.finish_round();
		}
		self.status = Status::Over;
	}

	fn finish_round(&mut self) {
		let finished_game = self.game.clone();
		self.game.finish_round();

		let summary = get_summary(&finished_game, &self.game);

		// Must be checked before the new round resets the played cards
		if self.game.is_game_over() {
			self.status = Status::Over;
		}
		self.game.start_new_round(vec![]);

		self.finished_opt = Some(FinishedRound {
			game: finished_game,
			trick: std::mem::take(&mut self.trick),
			summary,
		});
	}

	/// Effects of all events except PlayCard. Must be called before the event is applied.
	fn get_effects(&self, event: &Event) -> Vec<Effect> {
		let effect = match event {
			Event::GameSetting(_) | Event::GameState(..) => Effect::SettingChanged,
			Event::Pass => Effect::Passed {
				plr_id: self.game.current_player,
			},
			Event::Announce(pt, misere) => Effect::Announced {
				plr_id: self.game.get_announcing_player(),
				playtype: *pt,
				misere: *misere,
				joker_opt: None,
			},
			Event::JokerAnnounce(pt, misere, joker) => Effect::Announced {
				plr_id: self.game.get_announcing_player(),
				playtype: *pt,
				misere: *misere,
				joker_opt: Some(*joker),
			},
			Event::EverythingPlaytype(pt) => Effect::ActivePlaytype {
				plr_id: self.game.current_player,
				playtype: *pt,
			},
			Event::ShowPoints(points, plr_id) => Effect::ShowPoints {
				plr_id: *plr_id,
				points: *points,
			},
			Event::ShowList(showlist) => return get_show_effects(showlist),
			_ => return vec![],
		};

		vec![effect]
	}

	/// Points of the table shows, if the trick was just completed
	fn get_table_show_points(&self) -> i32 {
		if !self.game.setting.allow_table_shows || !self.game.has_turn_just_started() {
			return 0;
		}

		let cards: Vec<Card> = self.trick.iter().map(|c| c.card).collect();
		let shows = Cardset::from(cards).get_shows();

		shows
			.into_iter()
			.map(|show| self.game.ruleset.get_show_value(show))
			.sum()
	}

	/// Rebuild the trick from the game, needed after (re)connecting
	fn get_current_trick(&self) -> Vec<TrickCard> {
		let begin_player = self.game.get_turn_starter();
		let num_players = self.game.players.len();

		self.game
			.played_cards
			.iter()
			.enumerate()
			.map(|(i, card)| TrickCard {
				card: *card,
				plr_id: (begin_player + i) % num_players,
				is_best: self.game.bestcard == Some(*card),
			})
			.collect()
	}
}

// View ------

impl GameClient {
	fn get_visible_game(&self) -> &Game {
		match &self.finished_opt {
			Some(round) => &round.game,
			None => &self.game,
		}
	}

	fn get_visible_trick(&self) -> Vec<TrickCard> {
		match &self.finished_opt {
			Some(round) => round.trick.clone(),
			None => self.trick.clone(),
		}
	}

	fn get_phase(&self) -> Phase {
		if self.finished_opt.is_some() {
			return Phase::RoundEnd;
		}

		match self.status {
			Status::Waiting => Phase::Waiting,
			Status::Over => Phase::GameOver,
			Status::Running if !self.game.is_announced() => Phase::Announce,
			Status::Running if self.game.is_bidding() => Phase::Bid,
			Status::Running => Phase::Play,
		}
	}

	fn get_hand(&self, phase: Phase, is_on_turn: bool) -> Vec<HandCard> {
		if phase == Phase::GameOver {
			return vec![];
		}

		let game = self.get_visible_game();
		let hand = game.players[self.player_id].hand;

		hand.as_vec()
			.into_iter()
			.map(|card| {
				// While announcing or biding, no card should appear as illegal
				let is_legal = phase != Phase::Play || game.is_legal_card(&hand, card);
				HandCard {
					card,
					is_legal: is_on_turn && is_legal,
				}
			})
			.collect()
	}
}

fn get_show_effects(showlist: &[Vec<Show>]) -> Vec<Effect> {
	showlist
		.iter()
		.enumerate()
		.filter(|(_, shows)| !shows.is_empty())
		.map(|(plr_id, shows)| Effect::Shows {
			plr_id,
			shows: shows.clone(),
		})
		.collect()
}

fn get_teams(game: &Game) -> Vec<TeamView> {
	game.teams
		.iter()
		.enumerate()
		.map(|(team_id, team)| TeamView {
			players: game.get_players_of_team(team_id),
			points: team.points,
			gain_points: team.gain_points(),
			target_opt: team.target,
		})
		.collect()
}

fn get_round(game: &Game) -> RoundView {
	// There's no multiplier without a playtype
	let multiplier = if game.is_announced() {
		game.get_multiplier()
	} else {
		1
	};

	RoundView {
		round: game.round,
		playtype: game.ruleset.playtype,
		active: game.ruleset.active,
		misere: game.ruleset.misere,
		joker_opt: game.joker,
		multiplier,
		passed: game.passed,
	}
}

fn get_playtypes(game: &Game) -> Vec<PlaytypeOption> {
	game.setting
		.playtype
		.iter()
		.enumerate()
		.filter(|(_, setting)| setting.allow)
		.filter_map(|(id, setting)| {
			let playtype = Playtype::from_id(id)?;
			Some(PlaytypeOption {
				playtype,
				multiplier: setting.multiplier,
				is_legal: game.is_legal_announcement(playtype, false, None),
				is_misere_legal: game.is_legal_announcement(playtype, true, None),
			})
		})
		.collect()
}

fn get_jokers(game: &Game) -> Vec<JokerOption> {
	let AnnounceRule::Onetime { jokers, .. } = &game.setting.announce else {
		return vec![];
	};

	jokers
		.iter()
		.enumerate()
		.map(|(id, joker)| JokerOption {
			multiplier: joker.multiplier,
			is_legal: game.is_legal_joker(id),
		})
		.collect()
}

/// Compare the game before and after `update_round_results`,
/// so the points don't have to be evaluated a second time.
fn get_summary(before: &Game, after: &Game) -> Vec<TeamSummary> {
	before
		.teams
		.iter()
		.zip(&after.teams)
		.enumerate()
		.map(|(team_id, (team_before, team_after))| TeamSummary {
			points_before: team_before.points,
			points_after: team_after.points,
			difference_opt: get_difference(before, after, team_id),
			entries: get_point_entries(before, team_id),
			won_cards: team_before.won.as_vec(),
		})
		.collect()
}

fn get_difference(before: &Game, after: &Game, team_id: TeamID) -> Option<DifferenceSummary> {
	let PointEval::Difference {
		include_shows,
		include_marriage,
		..
	} = before.setting.point_eval
	else {
		return None;
	};

	let team = &before.teams[team_id];
	let show_points = (include_shows as i32) * team.show_points;
	let marriage_points = (include_marriage as i32) * team.marriage_points;

	let points = team.won_points + show_points + marriage_points;
	let separate_points = team.gain_points() - points;
	let target = team.target.unwrap_or(0);

	// Everything that isn't explained by the difference must be the bonus
	let total_gain = after.teams[team_id].points - team.points;
	let bonus = total_gain - separate_points - (points - target).abs();

	Some(DifferenceSummary {
		points,
		target,
		bonus,
	})
}

/// Split the points of a team by where they come from
fn get_point_entries(game: &Game, team_id: TeamID) -> Vec<PointEntry> {
	let announce_team = game.players[game.get_announcing_player()].team_id;
	if game.setting.points_only_announcer && team_id != announce_team {
		return vec![];
	}

	let last_team = game.get_team_of_active_player();
	let has_match = game.teams[last_team].won.len() == game.num_dealt_cards();

	// On misere, the next team gets the points
	let receiving_team = (last_team + game.ruleset.misere as usize) % game.teams.len();
	let is_receiving = team_id == receiving_team;

	// TODO: If the game ends early, Game::end_round is skipped and these weren't given
	let multiplier = game.get_multiplier();
	let last_points = (is_receiving as i32) * game.setting.last_points * multiplier;
	let match_points =
		((is_receiving && has_match) as i32) * game.setting.match_points * multiplier;

	let team = &game.teams[team_id];
	let trick_points = team.won_points - last_points - match_points;

	let entries = vec![
		(PointSource::Tricks, trick_points),
		(PointSource::LastTrick, last_points),
		(PointSource::Match, match_points),
		(PointSource::Shows, team.show_points),
		(PointSource::Marriage, team.marriage_points),
	];

	entries
		.into_iter()
		.filter(|(_, points)| *points != 0)
		.map(|(source, points)| PointEntry { source, points })
		.collect()
}
