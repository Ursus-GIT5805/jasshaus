use crate::*;

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(Clone, Copy, PartialEq, Eq, std::fmt::Debug, Default, Serialize, Deserialize)]
pub enum MarriageState {
	#[default]
	None,
	PlayedOne(usize),
	PlayedBoth(usize),
}

impl Game {
	/// Returns the points the given team would get for the marriage
	fn get_marriage_gain(&self, team_id: TeamID) -> i32 {
		if !self.setting.allow_marriage || !self.does_team_get_points(team_id) {
			return 0;
		}

		let mult = if self.setting.marriage_use_multiplicator {
			self.get_multiplier()
		} else {
			1
		};

		mult * self.setting.marriage_points
	}

	/// Play the marriage for th given player
	pub fn play_marriage(&mut self, plr: PlayerID) {
		let team_id = self.players[plr].team_id;

		self.marriage = MarriageState::PlayedBoth(plr);
		self.teams[team_id].marriage_points += self.get_marriage_gain(team_id);
	}

	/// Returns true if the given team would win with the marriage
	pub fn would_marriage_win(&self, team_id: TeamID) -> bool {
		// Otherwise, the points only count after the round
		if self.setting.point_eval != PointEval::Add {
			return false;
		}

		match self.setting.end_condition {
			EndCondition::Points(maxp) => {
				maxp <= self.teams[team_id].total_points() + self.get_marriage_gain(team_id)
			}
			_ => false,
		}
	}

	/// Set a player to have the marriage
	pub fn add_marriage_to_hand(&mut self, plr: PlayerID) {
		let trumpf = match self.ruleset.get_trumpf_color() {
			Some(col) => col,
			_ => return,
		};

		let queen = Card::new(trumpf, 6);
		let king = Card::new(trumpf, 7);

		let hand = &mut self.players[plr].hand;
		hand.insert(queen);
		hand.insert(king);
	}

	/// Returns the player who can still play the marriage
	pub fn player_with_marriage(&self) -> Option<PlayerID> {
		let trumpf = match self.ruleset.get_trumpf_color() {
			Some(col) => col,
			None => return None,
		};

		let queen = Card::new(trumpf, 6);
		let king = Card::new(trumpf, 7);

		match self.marriage {
			MarriageState::None => self
				.players
				.iter()
				.position(|p| p.hand.contains(queen) && p.hand.contains(king)),
			MarriageState::PlayedOne(plr) => {
				let hand = &self.players[plr].hand;
				if hand.contains(queen) || hand.contains(king) {
					Some(plr)
				} else {
					None
				}
			}
			_ => None,
		}
	}

	/// Returns the player who played the marriage
	pub fn player_with_played_marriage(&self) -> Option<PlayerID> {
		match self.marriage {
			MarriageState::PlayedBoth(plr) => Some(plr),
			_ => None,
		}
	}

	/// Handles marriage
	pub fn play_winning_marriage(&mut self) {
		if !self.setting.allow_marriage {
			return;
		}

		let plr = match self.player_with_marriage() {
			Some(c) => c,
			None => return,
		};

		let team = self.players[plr].team_id;
		if self.would_marriage_win(team) {
			self.play_marriage(plr);
		}
	}
}
