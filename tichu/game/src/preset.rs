//! Ready-made settings.
//!
//! To add a new one, write a function based on `setting_classic` and add it to `get_presets`.

use crate::*;

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Serialize)]
pub struct Preset {
	pub name: String,
	pub setting: Setting,
}

/// All presets in the order they're displayed
#[wasm_bindgen]
pub fn get_presets() -> Vec<Preset> {
	let presets = [
		("Classic 1000", setting_classic()),
		("Short 500", setting_short()),
		("No Exchange 1000", setting_no_exchange()),
		("Trichu 1000 (3 players)", setting_trichu()),
	];

	presets
		.into_iter()
		.map(|(name, setting)| Preset {
			name: name.to_string(),
			setting,
		})
		.collect()
}

/// The default rules, which all other presets are based on
pub fn setting_classic() -> Setting {
	Setting {
		num_players: 4,
		team_choosing: TeamChoosing::Periodic(2),
		end_condition: EndCondition::Points(1000),
		num_cards_gt: 8,
		skip_exchange: false,

		tichu_points: 100,
		grand_tichu_points: 200,
		fast_finish_points: 100,
	}
}

pub fn setting_short() -> Setting {
	Setting {
		end_condition: EndCondition::Points(500),
		..setting_classic()
	}
}

/// Three players without teams
pub fn setting_trichu() -> Setting {
	Setting {
		num_players: 3,
		team_choosing: TeamChoosing::None,
		fast_finish_points: 0,
		..setting_classic()
	}
}

pub fn setting_no_exchange() -> Setting {
	Setting {
		skip_exchange: true,
		..setting_classic()
	}
}
