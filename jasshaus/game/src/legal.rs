use crate::*;

// Lots of implementation for checking legality of actions

#[derive(Clone, Copy, Debug, thiserror::Error)]
pub enum GameError {
	#[error("Made illegal action")]
	IllegalPlay,

	#[error("Current state doesn't allow this action")]
	InvalidTiming,

	#[error("Player is not on turn")]
	NotOnTurn,
}

// For boolean checks
impl Game {
	pub fn can_someone_announce(&self) -> bool {
		let has_team = (0..self.teams.len())
			.into_iter()
			.filter(|&id| self.can_team_announce(id))
			.any(|_| true);

		has_team
	}

	/// Return whether the given team can announce if it were on turn
	pub fn can_team_announce(&self, team: TeamID) -> bool {
		let mut iter = (0..NUM_PLAYTYPES)
			.into_iter()
			.filter(|&id| self.setting.playtype[id].allow);

		let next = if let AnnounceRule::Onetime { ref jokers, .. } = self.setting.announce {
			iter.filter(|&id| {
				let can_normal = !self.teams[team]
					.announced
					.as_ref()
					.map(|set| set.has_id(id, false))
					.unwrap_or(true);

				let can_misere = self.setting.allow_misere
					&& !self.teams[team]
						.announced
						.as_ref()
						.map(|set| set.has_id(id, true))
						.unwrap_or(true);

				let can_joker = {
					let total_jokers = jokers.len() as u32;
					let used_jokers = self.teams[team]
						.announced
						.as_ref()
						.map(|set| set.list_jokers.count_ones())
						.unwrap_or(total_jokers);

					let available_jokers = total_jokers - used_jokers;
					0 < available_jokers
				};

				can_normal || can_misere || can_joker
			})
			.next()
		} else {
			iter.next()
		};

		next.is_some()
	}

	/// Returns true when the given player can show
	pub fn can_show(&self, player_id: PlayerID) -> bool {
		let is_on_turn = self.active_player == player_id && self.is_playing();
		self.setting.allow_shows && is_on_turn && self.get_turn_index() == 0
	}

	/// Returns true when the given player can bid
	pub fn can_bid(&self, player_id: PlayerID) -> bool {
		self.is_bidding() && self.active_player == player_id
	}

	/// Return whether the given player can pass
	pub fn can_pass(&self, player_id: PlayerID) -> bool {
		if !self.setting.allow_pass {
			return false;
		}

		if self.active_player != player_id || self.is_announced() {
			return false;
		}

		let max_passes = {
			let passes = if self.setting.pass_to_same_team {
				self.get_players_of_team(self.players[player_id].team_id)
					.len()
			} else {
				self.players.len()
			};

			// If no back pass is allowed, you can pass one time less
			passes - (!self.setting.allow_back_pass as usize)
		};

		self.get_next_passed()
			.is_some_and(|passed| passed <= max_passes)
	}

	/// Returns true when the given player can announce
	pub fn can_announce(&self, player_id: PlayerID) -> bool {
		!self.is_announced() && self.get_announcing_player() == player_id
	}

	/// Returns whether the given joker_id can be used by the current team
	pub fn is_legal_joker(&self, joker: usize) -> bool {
		match self.setting.announce {
			AnnounceRule::Onetime { ref jokers, .. } => {
				if jokers.len() <= joker {
					return false;
				}

				let used = self.teams[self.get_team_of_active_player()]
					.announced
					.as_ref()
					.map(|ann| ann.has_joker(joker))
					.unwrap_or(true);

				!used
			}
			_ => false,
		}
	}

	/// Returns whether the given announcement is legal
	pub fn is_legal_announcement(&self, pt: Playtype, misere: bool, joker: Option<usize>) -> bool {
		if !self.setting.allow_misere && misere {
			return false;
		}
		if !pt.is_legal() {
			return false;
		}

		match self.setting.announce {
			AnnounceRule::Choose => {
				let id = pt.get_id();
				self.setting.playtype[id].allow && joker.is_none()
			}
			AnnounceRule::Onetime { .. } => {
				let id = pt.get_id();
				if !self.setting.playtype[id].allow {
					return false;
				}

				if let Some(index) = joker {
					self.is_legal_joker(index)
				} else {
					let team = self.get_team_of_active_player();
					let has_announced_before = self.teams[team]
						.announced
						.as_ref()
						.map(|ann| ann.has_id(id, misere))
						.unwrap_or(false);

					!has_announced_before
				}
			}
			_ => false,
		}
	}

	/// Returns true when the given card is legal to play
	pub fn is_legal_card(&self, hand: &Cardset, card: Card) -> bool {
		if !hand.contains(card) {
			return false;
		}
		let turncolor = match self.turncolor {
			Some(c) => c,
			None => return true,
		};
		let bcrd = match self.bestcard {
			Some(c) => c,
			None => return true,
		};

		// First, check all additional rules from trumpf
		if let Some(trumpf) = self.ruleset.get_active_trumpf_color() {
			let trumpf_first = turncolor == trumpf;
			let trumpf_card = card.color == trumpf;

			// Rule: you can't play a weaker trumpf than on the board
			// You can play it if you have no other choice
			if !trumpf_first && trumpf_card {
				// If the first card wasn't a trumpf and the new card is a trumpf, it must be stronger
				if self.ruleset.is_card_stronger(bcrd, card) {
					return true;
				}

				// We know it's a weaker trumpf
				let num_stronger_trumpf: usize = hand
					.as_vec()
					.into_iter()
					.filter(|c| c.color == trumpf)
					.filter(|&c| self.ruleset.is_card_stronger(bcrd, c))
					.count();

				let nothing_else = num_stronger_trumpf == 0 && hand.only_has_color(card.color);
				let can_hold = hand.has_color(turncolor);
				let can_undertrumpf = !can_hold && !self.setting.strict_undertrumpf;

				return nothing_else || can_undertrumpf;
			}

			// Rule: You are NEVER forced to play trumpf-boy
			if trumpf_first && !trumpf_card && hand.has_color(trumpf) {
				// You can play ANY card if you only possess the trumpf boy, since in this case you "must" hold trumpf
				return hand.count_color(trumpf) == 1 && hand.contains(Card::new(trumpf, 5));
			}
		}
		// Basic: You must hold the color if you can
		turncolor == card.color || !hand.has_color(turncolor)
	}
}

// Methods for checking an event
impl Game {
	pub fn check_event(&self, event: &Event, plr_id: PlayerID) -> Result<(), GameError> {
		if self.is_game_over() {
			return Err(GameError::InvalidTiming);
		}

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
		if self.active_player != plr_id {
			return Err(GameError::NotOnTurn);
		}

		if !self.is_playing() {
			return Err(GameError::InvalidTiming);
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
}
