use serde::{Deserialize, Serialize};
use tsify_next::Tsify;
use wasm_bindgen::prelude::*;

use htmlform::*;
use htmlform_macros::*;

use crate::{card::NUM_CARDS, preset::setting_classic};

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, HtmlForm)]
pub enum EndCondition {
	Points(i32),
}

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, HtmlForm)]
pub struct Setting {
	// Number of players in the game
	#[Form("#name": "Number of players")]
	pub num_players: usize,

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

/// Number of cards each player receives
// TODO actually calculate depending on deck size
pub const CARDS_PER_PLAYER: usize = 14;

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum LegalityError {
	TooFewPlayers,
	TooManyPlayers,
	TooManyGTCards,
}

impl Setting {
	pub fn is_legal(&self) -> Result<(), LegalityError> {
		let max_players = NUM_CARDS / CARDS_PER_PLAYER;

		// Both teams need a player
		if self.num_players < 2 {
			return Err(LegalityError::TooFewPlayers);
		}
		if max_players < self.num_players {
			return Err(LegalityError::TooManyPlayers);
		}
		if CARDS_PER_PLAYER < self.num_cards_gt {
			return Err(LegalityError::TooManyGTCards);
		}

		Ok(())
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
