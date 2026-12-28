pub mod client;
pub mod event;
pub mod preset;
// pub mod bot;

macro_rules! use_mod {
	($name:ident) => {
		pub mod $name;
		pub use $name::*;
	};
}

use_mod!(card); // Cards
use_mod!(show); // Show

use_mod!(ruleset); // Rules of a round
use_mod!(setting); // Setting of a Game

use_mod!(player); // Definition of a player
use_mod!(playtypeset); // used by team.rs
use_mod!(team); // Definition of a team

// Implementing the systems
use_mod!(marriage);
use_mod!(legal);

// Only include this if we want to compile the server
#[cfg(feature = "server")]
pub mod server;

use serde::{Deserialize, Serialize};
use tsify_next::Tsify;
use wasm_bindgen::prelude::*;

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(Clone, PartialEq, std::fmt::Debug, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Event {
	PlayCard(Card),
	PlayShow(Show),

	Announce(Playtype, bool),
	JokerAnnounce(Playtype, bool, usize),
	Pass,

	ShowPoints(i32, usize),
	ShowList(Vec<Vec<Show>>),
	HasMarriage(usize),

	GameState(Game, Cardset, Vec<Show>),
	GameSetting(Setting),
	EverythingPlaytype(Playtype),

	NewCards(Cardset),
	StartGame(usize),

	Bid(i32),
}

#[derive(Clone, PartialEq, Eq, std::fmt::Debug, Serialize, Deserialize)]
#[wasm_bindgen(getter_with_clone)]
pub struct Game {
	// History
	pub passed: usize,
	pub cards_played: usize,
	pub played_cards: Vec<Card>,
	pub best_player: PlayerID,

	pub turncolor: Option<u8>,
	pub bestcard: Option<Card>,

	/// Set by `add_final_points`. If the last trick already ends the game, they aren't given.
	pub has_final_points: bool,

	pub marriage: MarriageState,
	pub last_bid_player: Option<PlayerID>,

	pub players: Vec<Player>,
	pub teams: Vec<Team>,

	pub joker: Option<usize>,
	pub ruleset: RuleSet,
	pub first_announcer: PlayerID,
	pub active_player: PlayerID,

	pub round: usize,

	pub setting: Setting,
}

// #[wasm_bindgen]
impl Game {
	// #[wasm_bindgen(constructor)]
	pub fn new(setting: Setting) -> Self {
		let mut plrs = vec![Player::default(); setting.num_players];

		let num_teams = match setting.team_choosing {
			TeamChoosing::None => {
				for (id, plr) in plrs.iter_mut().enumerate() {
					plr.team_id = id;
				}
				setting.num_players
			}
			TeamChoosing::Periodic(n) => {
				for (id, plr) in plrs.iter_mut().enumerate() {
					plr.team_id = id % n;
				}
				std::cmp::min(n, setting.num_players)
			}
		};

		let teams = vec![Team::default(); num_teams];

		let mut game = Game {
			round: 0,
			cards_played: 0,
			played_cards: vec![],
			best_player: 0,
			turncolor: None,
			bestcard: None,
			has_final_points: false,
			marriage: MarriageState::None,
			last_bid_player: None,

			players: plrs,
			teams,

			joker: None,
			ruleset: RuleSet::default(),

			first_announcer: 0,
			active_player: 0,

			passed: 0,

			setting,
		};

		match game.setting.announce {
			AnnounceRule::Onetime { .. } => {
				for team in game.teams.iter_mut() {
					let pset = PlaytypeSet::new();
					team.announced = Some(Box::from(pset));
				}
			}
			_ => {}
		}

		game
	}

	// Events ------

	fn clear_round_data(&mut self) {
		self.teams.iter_mut().for_each(Team::clear_round_data);
		self.players.iter_mut().for_each(Player::clear_round_data);
		self.clear_turn_data();

		self.ruleset = RuleSet::default();
		self.joker = None;
		self.last_bid_player = None;
		self.has_final_points = false;
		self.cards_played = 0;
		self.passed = 0;
		self.marriage = MarriageState::None;
	}

	/// Determine and set the next announce_player
	pub fn update_first_announcer(&mut self) {
		for i in 1..self.players.len() {
			let nplr = (self.first_announcer + i) % self.players.len();
			let team = self.players[nplr].team_id;

			if self.can_team_announce(team) {
				self.first_announcer = nplr;
				break;
			}
		}
	}

	/// Add the points of the current round and restart with an empty one.
	/// Afterwards, only the new cards are missing.
	pub fn finish_round(&mut self) {
		match self.setting.point_eval {
			PointEval::Add => {
				for team in self.teams.iter_mut() {
					team.points += team.round_points();
				}
			}
			PointEval::Difference {
				include_shows,
				include_marriage,
				zero_diff_points,
				needs_win,
			} => {
				for team in self.teams.iter_mut() {
					let points = {
						let mut p = team.trick_points;

						if include_shows {
							p += team.show_points;
						} else {
							team.points += team.show_points;
						}

						if include_marriage {
							p += team.marriage_points;
						} else {
							team.points += team.marriage_points;
						}

						p
					};

					let target = team.target.unwrap_or(0);
					let diff = (points - target).abs();

					let has_win = team.won.len() > 0 || !needs_win;

					let gain = if diff == 0 && has_win {
						zero_diff_points
					} else {
						diff
					};

					team.points += gain;
				}
			}
		}

		self.clear_round_data();

		// Rotate to the next player who must announce
		self.round += 1;
		self.update_first_announcer();
		self.active_player = self.first_announcer;
	}

	/// Give each player their cards for the new round
	pub fn hand_out_cards(&mut self, cards: Vec<Cardset>) {
		let hands = cards.into_iter().enumerate().take(self.players.len());

		for (i, hand) in hands {
			self.players[i].hand = hand;
		}
	}

	pub fn does_team_get_points(&self, team_id: TeamID) -> bool {
		let announcing_team = self
			.players
			.get(self.get_announcing_player())
			.map(|p| p.team_id)
			.unwrap_or(usize::MAX);

		!self.setting.points_only_announcer || team_id == announcing_team
	}

	/// Returns the player with the best show
	pub fn get_player_with_best_show(&self) -> Option<PlayerID> {
		let mut bestshow: Option<Show> = None;
		let mut plr_id = 0;

		let start_player = self.get_round_starter();
		for i in 0..self.players.len() {
			// Begin with the player that began the first turn, since they win if the shows are equal
			let idx = (start_player + i) % self.players.len();

			let show = match self.players[idx].get_best_show(&self.ruleset) {
				Some(s) => s,
				None => continue,
			};

			let is_better = match bestshow {
				Some(s) => self.ruleset.is_show_stronger(s, *show),
				None => true,
			};

			if is_better {
				bestshow = Some(*show);
				plr_id = idx;
			}
		}

		match bestshow {
			Some(_) => Some(plr_id),
			None => None,
		}
	}

	/// Determines the best show and gives point to the respective team
	pub fn add_show_points(&mut self) {
		if self.get_turn_index() > 1 {
			return;
		}

		let team_id = match self.get_player_with_best_show() {
			Some(plr) => self.players[plr].team_id,
			None => return,
		};

		let should_add_points = self.does_team_get_points(team_id);

		// Handle shows
		for plr in 0..self.players.len() {
			if self.players[plr].team_id != team_id {
				self.players[plr].shows.clear();
				continue;
			} else if !should_add_points {
				continue;
			}

			for show in self.players[plr].shows.iter() {
				let sp = {
					let mut val = std::cmp::min(
						self.ruleset.get_show_value(*show),
						self.setting.show_points_maximum,
					);

					if self.setting.show_gives_negative {
						val = -val;
					}
					val
				};

				let mult = self
					.setting
					.show_use_multiplicator
					.then(|| self.get_multiplier())
					.unwrap_or(1);

				self.teams[team_id].show_points += mult * sp;
			}
		}
	}

	// Handle events at the end of a round
	fn add_final_points(&mut self) {
		self.has_final_points = true;

		// The team which won the last turn
		let last_team = self.players[self.active_player].team_id;
		self.add_trick_points(last_team, self.setting.last_points);

		if let Playtype::Molotow = self.ruleset.playtype {
			// It's important to add the points of eights if no trumpf has been decided
			match self.ruleset.get_active_trumpf_color() {
				Some(_) => {}
				_ => {
					for tid in 0..self.teams.len() {
						let num = self.teams[tid].won.count_number(2) as i32;
						self.add_trick_points(tid, num * 8);
					}
				}
			}
		}

		// When this team won ALL cards: Extra points!
		if self.teams[last_team].won.len() == self.num_dealt_cards() {
			self.add_trick_points(last_team, self.setting.match_points);
		}
	}

	fn clear_turn_data(&mut self) {
		self.played_cards.clear();
		self.bestcard = None;
		self.turncolor = None;
	}

	fn distribute_points(&mut self, best_team: TeamID, trick_points: i32) {
		for rule in self.setting.point_recv_order.clone() {
			if self.is_goal_reached() {
				break;
			}
			match rule {
				PointRule::Play => self.add_trick_points(best_team, trick_points),
				PointRule::Show => self.add_show_points(),
				PointRule::Marriage => self.play_winning_marriage(),
				PointRule::TableShow => self.add_table_show_points(),
			}
		}
	}

	// Handle events at the end of a turn
	fn end_turn(&mut self) {
		let trick_points = self
			.played_cards
			.iter()
			.map(|&card| self.ruleset.get_card_value(card))
			.sum();

		let best_team = self.players[self.best_player].team_id;

		self.active_player = self.best_player;
		self.teams[best_team]
			.won
			.merge(Cardset::from(self.played_cards.clone()));

		self.distribute_points(best_team, trick_points);
		self.clear_turn_data();

		if !self.is_goal_reached() {
			if self.is_round_over() {
				self.add_final_points();
			} else {
				self.update_active_ruletype();
			}
		}
	}

	fn handle_molotow(&mut self, card: Card) {
		if let Some(_) = self.ruleset.get_active_trumpf_color() {
			return;
		}

		let turncolor = match self.turncolor {
			Some(c) => c,
			None => return,
		};

		// Switch the active Playtype, only if it's the first color not kept
		if card.color == turncolor {
			return;
		}

		let trumpf = card.color;
		for tid in 0..self.teams.len() {
			// When a teams has the nine: extra (14-0) points
			if self.teams[tid].won.contains(Card::new(trumpf, 3)) {
				self.add_trick_points(tid, 14);
			}
			// When a team has the trumpf boy extra (20-2) = 18 points
			if self.teams[tid].won.contains(Card::new(trumpf, 5)) {
				self.add_trick_points(tid, 18);
			}
		}

		// Switch to trumpf
		self.ruleset.active = Playtype::Color(trumpf);
	}

	/// Returns the points the given team gets for the table shows in the given trick
	pub fn get_table_show_points(&self, trick: Vec<Card>, team_id: TeamID) -> i32 {
		if !self.setting.allow_table_shows || !self.does_team_get_points(team_id) {
			return 0;
		}

		let mut points = 0;
		for show in Cardset::from(trick).get_shows() {
			let value = self.ruleset.get_show_value(show);
			points += std::cmp::min(value, self.setting.show_points_maximum);
		}

		if self.setting.table_show_gives_negative {
			points = -points;
		}
		if self.setting.table_show_use_multiplicator {
			points *= self.get_multiplier();
		}
		points
	}

	fn add_table_show_points(&mut self) {
		let team_id = self.players[self.best_player].team_id;
		let points = self.get_table_show_points(self.played_cards.clone(), team_id);
		self.teams[team_id].show_points += points;
	}

	// Action functions ------

	pub fn play_card(&mut self, card: Card) {
		if let Playtype::Molotow = self.ruleset.playtype {
			self.handle_molotow(card);
		}

		let newbest = match self.bestcard {
			Some(bcrd) => self.ruleset.is_card_stronger(bcrd, card),
			None => {
				self.turncolor = Some(card.color);
				true
			}
		};

		if newbest {
			self.best_player = self.active_player;
			self.bestcard = Some(card);
		}

		// Play the card
		self.played_cards.push(card);
		self.cards_played += 1;
		self.players[self.active_player].hand.erase(card);

		// Rules regaring trumpf
		if let Some(trumpf) = self.ruleset.get_active_trumpf_color() {
			// If the given card is a trumpf queen or king, handle marriage
			if self.setting.allow_marriage
				&& card.color == trumpf
				&& (card.number == 6 || card.number == 7)
				&& Playtype::Everything != self.ruleset.playtype
			{
				let plr = self.active_player;

				match self.marriage {
					MarriageState::None => self.marriage = MarriageState::PlayedOne(plr),
					MarriageState::PlayedOne(p) => {
						if p == plr {
							self.play_marriage(p);
						}
					}
					_ => {}
				}
			}
		}

		if self.cards_played % self.players.len() == 0 {
			// All players played!
			self.end_turn();
		} else if self.is_game_over() {
			// self.end_game();
		} else {
			// Increment to next player
			self.active_player = (self.active_player + 1) % self.players.len();
		}
	}

	pub fn play_show(&mut self, show: Show, plr_id: PlayerID) {
		if self.setting.allow_shows {
			self.players[plr_id].shows.push(show);
		}
	}

	/// Updates the current active playtype (such as slalom)
	pub fn update_active_ruletype(&mut self) {
		self.ruleset.active = match self.ruleset.playtype {
			Playtype::SlalomUpdown => {
				if self.get_turn_index() & 1 == 0 {
					Playtype::Updown
				} else {
					Playtype::Downup
				}
			}
			Playtype::SlalomDownup => {
				if self.get_turn_index() & 1 == 0 {
					Playtype::Downup
				} else {
					Playtype::Updown
				}
			}
			Playtype::Guschti => {
				if self.get_turn_index() < 4 {
					Playtype::Updown
				} else {
					Playtype::Downup
				}
			}
			Playtype::Mary => {
				if self.get_turn_index() < 4 {
					Playtype::Downup
				} else {
					Playtype::Updown
				}
			}
			Playtype::BigSlalomUpdown => {
				if (self.get_turn_index() / 3) & 1 == 1 {
					Playtype::Downup
				} else {
					Playtype::Updown
				}
			}
			Playtype::BigSlalomDownup => {
				if (self.get_turn_index() / 3) & 1 == 1 {
					Playtype::Updown
				} else {
					Playtype::Downup
				}
			}
			// These playtypes are handled externally
			Playtype::Everything => Playtype::Updown,
			Playtype::Molotow => self.ruleset.active,
			x => x,
		};
	}

	/// Returns the value of `passed` after the next pass.
	/// Skips the players whose team can't announce anymore.
	fn get_next_passed(&self) -> Option<usize> {
		for i in 1..=self.players.len() {
			let passed = self.passed + i;
			let plr_id = self.get_player_after_passes(passed);

			if self.can_team_announce(self.players[plr_id].team_id) {
				return Some(passed);
			}
		}
		None
	}

	pub fn pass(&mut self) {
		if let Some(passes) = self.get_next_passed() {
			self.passed = passes;
			self.active_player = self.get_announcing_player();
		}
	}

	fn internal_announce(&mut self, pt: Playtype, misere: bool, joker: Option<usize>) {
		let ann_team = self.get_team_of_active_player();

		// Update which playtypes were announced
		self.ruleset = RuleSet::new(pt, misere);
		self.active_player = self.get_round_starter();

		if let Some(set) = self.teams[ann_team].announced.as_mut() {
			match joker {
				Some(index) => set.insert_joker(index),
				None => set.insert(pt, misere),
			}

			if let AnnounceRule::Onetime {
				link_slalom,
				link_big_slalom,
				link_guschtimary,
				link_misere,
				..
			} = self.setting.announce
			{
				if link_slalom {
					set.link(Playtype::SlalomUpdown, Playtype::SlalomDownup, misere);
				}
				if link_big_slalom {
					set.link(Playtype::BigSlalomUpdown, Playtype::BigSlalomDownup, misere);
				}
				if link_guschtimary {
					set.link(Playtype::Guschti, Playtype::Mary, misere);
				}

				if link_misere {
					set.link_misere();
				}
			}
		}

		self.joker = joker;

		// Update active playtype
		if let Playtype::Molotow = pt {
			self.ruleset.active = Playtype::Updown;
		}
		self.update_active_ruletype();

		// Start biding if necessary
		if self.setting.must_bid() {
			let plr = self.get_round_starter();
			self.last_bid_player = Some(plr);
		}
	}

	pub fn announce(&mut self, pt: Playtype, misere: bool) {
		self.internal_announce(pt, misere, None);
	}

	pub fn joker_announce(&mut self, pt: Playtype, misere: bool, joker: usize) {
		self.internal_announce(pt, misere, Some(joker));
	}

	fn get_next_player_in_team(&self, player_id: PlayerID) -> PlayerID {
		let team = self.players[player_id].team_id;
		let plrs = self.get_players_of_team(team);

		let idx = plrs
			.iter()
			.position(|&x| x == self.active_player)
			.unwrap_or(0);
		let next_idx = (idx + 1) % plrs.len();

		plrs[next_idx]
	}

	fn proceed_bid(&mut self) {
		let team = self.players[self.active_player].team_id;
		let next_team = (team + 1) % self.teams.len();

		let start_player = self.get_round_starter();

		let mod_class = self.players.len();
		let mod_sub = mod_class - start_player;

		let next_player = {
			let plrs = self.get_players_of_team(next_team);

			let next = plrs
				.into_iter()
				.map(|id| (id + mod_sub) % mod_class)
				.min()
				.unwrap_or(0);

			let plr_id = (next + start_player) % mod_class;
			plr_id
		};

		self.last_bid_player = if next_player != start_player {
			self.active_player = next_player;
			Some(next_player)
		} else {
			self.active_player = start_player;
			None
		};
	}

	pub fn bid(&mut self, bid: i32) {
		if self.last_bid_player.is_none() {
			return;
		}

		let team = self.get_team_of_active_player();
		let is_same = self.teams[team].target == Some(bid);
		let next = self.get_next_player_in_team(self.active_player);

		if !is_same {
			self.last_bid_player = Some(self.active_player);
			self.teams[team].target = Some(bid);
			self.active_player = next;
		}

		let last_plr = self.last_bid_player.unwrap_or(0);

		if last_plr == next {
			self.proceed_bid();
		} else {
			self.active_player = next;
		}
	}

	/// Return whether something is announced the current turn
	pub fn is_announced(&self) -> bool {
		self.ruleset.playtype != Playtype::None
	}

	pub fn is_bidding(&self) -> bool {
		self.last_bid_player.is_some()
	}

	pub fn is_playing(&self) -> bool {
		self.is_announced() && !self.is_bidding()
	}

	/// Returns the number of currently played cards in the turn
	pub fn num_played_cards(&self) -> usize {
		self.played_cards.len()
	}

	/// Get the current turn count
	pub fn get_turn_index(&self) -> usize {
		self.cards_played / self.players.len()
	}

	pub fn get_multiplier(&self) -> i32 {
		let joker = match self.joker {
			Some(joker) => joker,
			None => {
				let id = self.ruleset.playtype.get_id();
				return self.setting.playtype[id].multiplier;
			}
		};

		if let AnnounceRule::Onetime { ref jokers, .. } = self.setting.announce {
			jokers[joker].multiplier
		} else {
			unreachable!()
		}
	}

	/// Add points to a given team, automatically handling misere and multiplicator
	fn add_trick_points(&mut self, team_id: TeamID, points: i32) {
		let real_team_id = if self.ruleset.misere {
			(team_id + 1) % self.teams.len()
		} else {
			team_id
		};

		if self.does_team_get_points(real_team_id) {
			self.teams[real_team_id].trick_points += points * self.get_multiplier();
		}
	}

	/// Returns the number of cards that got distributed
	pub fn num_dealt_cards(&self) -> usize {
		NUM_CARDS - (NUM_CARDS % self.players.len())
	}

	/// Returns true if the round ended
	pub fn is_round_over(&self) -> bool {
		self.cards_played == self.num_dealt_cards()
	}

	/// Returns true if a turn just started
	pub fn has_turn_just_started(&self) -> bool {
		self.turncolor.is_none()
	}

	/// Returns true if the end condition is fulfilled, so nobody gets points anymore
	pub fn is_goal_reached(&self) -> bool {
		match self.setting.end_condition {
			EndCondition::Points(maxp) => match self.setting.point_eval {
				PointEval::Add => self.teams.iter().any(|team| maxp <= team.total_points()),
				_ => self.teams.iter().any(|team| maxp <= team.points),
			},
			EndCondition::Rounds(r) => r as usize <= self.round,
			EndCondition::None => false,
		}
	}

	/// Returns true if the game should end now
	pub fn is_game_over(&self) -> bool {
		let is_last_round_over = self.is_round_over() && !self.can_someone_announce();
		self.is_goal_reached() || is_last_round_over
	}

	/// Get the player who began the current turn
	pub fn get_turn_starter(&self) -> PlayerID {
		(self.active_player + self.players.len() - self.num_played_cards()) % self.players.len()
	}

	/// Get the player who started the very first turn
	pub fn get_round_starter(&self) -> PlayerID {
		let id = self.ruleset.playtype.get_id();
		if self.setting.playtype[id].passed_player_begins {
			return self.get_announcing_player();
		}

		self.first_announcer
	}

	/// Returns the player_id in the given team_id
	pub fn get_players_of_team(&self, team_id: TeamID) -> Vec<PlayerID> {
		self.players
			.iter()
			.enumerate()
			.filter(|(_, plr)| plr.team_id == team_id)
			.map(|(i, _)| i)
			.collect()
	}

	/// Return for each team, which cards they got
	pub fn cards_per_team(&self) -> Vec<Cardset> {
		self.teams.iter().map(|team| team.won).collect()
	}

	/// The player who should announce now/or has announced.
	/// It takes passing into account!
	pub fn get_announcing_player(&self) -> PlayerID {
		self.get_player_after_passes(self.passed)
	}

	/// The player who should announce after the given number of passes
	fn get_player_after_passes(&self, passed: usize) -> PlayerID {
		if self.setting.pass_to_same_team {
			let team = self.players[self.first_announcer].team_id;
			let plrs = self.get_players_of_team(team);
			let pos = plrs
				.iter()
				.position(|&plr| plr == self.first_announcer)
				.unwrap_or(0);

			plrs[(pos + passed) % plrs.len()]
		} else {
			(self.first_announcer + passed) % self.players.len()
		}
	}

	/// Returns true when the given card would beat the current best card
	pub fn would_be_best_card(&self, card: Card) -> bool {
		let bcrd = match self.bestcard {
			Some(c) => c,
			None => return true,
		};

		// On Molotow, if updown is active, it could also be better
		if self.ruleset.playtype == Playtype::Molotow && self.ruleset.active == Playtype::Updown {
			if bcrd.color != card.color {
				return true;
			}
		}

		self.ruleset.is_card_stronger(bcrd, card)
	}

	/// Returns the team of the currently active player
	pub fn get_team_of_active_player(&self) -> TeamID {
		// no check as current_player should be bounded
		self.players[self.active_player].team_id
	}

	/// Returns the currently best team
	pub fn get_winner_team(&self) -> TeamID {
		self.rank_teams()[0]
	}

	/// Rank the teams from best to worst, starting with the best
	pub fn rank_teams(&self) -> Vec<TeamID> {
		let mut v: Vec<_> = self
			.teams
			.iter()
			.enumerate()
			.map(|(i, t)| (t.total_points(), i))
			.collect();

		v.sort();
		if !self.setting.less_points_win {
			v.reverse();
		}

		v.iter().map(|(_, i)| *i).collect()
	}

	/// Clone the game state, but only with publicly known values
	pub fn public_clone(&self) -> Self {
		let mut out = self.clone();

		for plr in out.players.iter_mut() {
			plr.hand.clear();
			plr.shows.clear();
		}

		out
	}
}
