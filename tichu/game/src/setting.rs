use serde::{Deserialize, Serialize};
use tsify_next::Tsify;
use wasm_bindgen::prelude::*;

use htmlform::*;
use htmlform_macros::*;

use crate::{
	card::{Cardset, DOG},
	preset::setting_classic,
};

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, HtmlForm)]
#[non_exhaustive]
pub enum EndCondition {
	Points(i32),
	Rounds(usize),
}

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, HtmlForm)]
#[non_exhaustive]
pub enum TeamChoosing {
	#[Form("#name": "No teams")]
	None,
	#[Form("#name": "Periodic")]
	#[Form("#desc": "Player 1 in Team 1, ... Player n in Team n, Player n+1 in Team 1")]
	Periodic(usize),
}

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, HtmlForm)]
pub struct Setting {
	// Number of players in the game
	#[Form("#name": "Number of players")]
	#[Form("#desc": "Must be divisible by the number of teams. Without teams, there is no Dog")]
	pub num_players: usize,

	#[Form("#name": "Team Choosing")]
	#[Form("#desc": "Decides how the teams are determined")]
	pub team_choosing: TeamChoosing,

	// How does the game end?
	#[Form("#name": "Ending condition")]
	#[Form("#desc": "Decide how the game is finished")]
	pub end_condition: EndCondition,

	// Number of cards a player has to decide GT
	#[Form("#name": "Grand Tichu cards")]
	#[Form("#desc": "Number of cards for deciding Grand Tichu")]
	pub num_cards_gt: usize,

	// Skip exchange?
	#[Form("#name": "Skip Exchange")]
	pub skip_exchange: bool,

	// Points to gain (or lose) on Tichu
	#[Form("#name": "Tichu points")]
	#[Form("#desc": "Points gained/lost for announcing Tichu")]
	pub tichu_points: i32,

	// Points to gain (or lose) on Grand Tichu
	#[Form("#name": "Grand Tichu points")]
	#[Form("#desc": "Points gained/lost for announcing Grand Tichu")]
	pub grand_tichu_points: i32,

	// Points to receive when one team finishes before any other team's player
	#[Form("#name": "First finish")]
	#[Form("#desc": "Points gained for a team finishing before any other")]
	pub fast_finish_points: i32,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq, Clone, Copy)]
pub enum SettingError {
	#[error("Wrong number of players")]
	WrongNumberOfPlayers,

	#[error("Players receive less cards than needed to decide Grand Tichu")]
	TooManyGTCards,

	#[error("Players receive less cards than needed for the exchange")]
	TooFewCardsToExchange,

	#[error("The team choosing is invalid")]
	InvalidTeams,

	#[error("The end condition is invalid")]
	InvalidEndCondition,
}

impl Setting {
	pub fn is_legal(&self) -> Result<(), SettingError> {
		match self.team_choosing {
			TeamChoosing::Periodic(c) => {
				if c <= 1 || self.num_players % c != 0 {
					return Err(SettingError::InvalidTeams);
				}
			}
			_ => {}
		}

		match self.end_condition {
			EndCondition::Points(p) if p <= 0 => return Err(SettingError::InvalidEndCondition),
			EndCondition::Rounds(r) if r <= 0 => return Err(SettingError::InvalidEndCondition),
			_ => {}
		}

		// Everyone needs an opponent and at least one card
		if self.num_players < 2 || self.cards_per_player() == 0 {
			return Err(SettingError::WrongNumberOfPlayers);
		}

		// Everyone gives a card to each other player
		let num_others = self.num_players - 1;
		if !self.skip_exchange && self.cards_per_player() < num_others {
			return Err(SettingError::TooFewCardsToExchange);
		}

		if self.cards_per_player() < self.num_cards_gt {
			return Err(SettingError::TooManyGTCards);
		}

		Ok(())
	}

	/// Returns false if everyone plays alone (e.g. Trichu)
	pub fn has_teams(&self) -> bool {
		self.num_teams() != self.num_players
	}

	pub fn num_teams(&self) -> usize {
		match self.team_choosing {
			TeamChoosing::None => self.num_players,
			TeamChoosing::Periodic(c) => c,
		}
	}

	/// Returns all cards used in the game. The Dog is useless without a partner.
	pub fn get_deck(&self) -> Cardset {
		let mut deck = Cardset::full();
		if !self.has_teams() {
			deck.erase(DOG);
		}
		deck
	}

	/// Returns how many cards each player receives. The remaining ones stay hidden.
	pub fn cards_per_player(&self) -> usize {
		self.get_deck().len() / self.num_players
	}
}

impl Default for Setting {
	fn default() -> Self {
		setting_classic()
	}
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen]
pub fn get_gamesettingform() -> String {
	json::stringify(Setting::form_data())
}
