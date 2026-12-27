//! Ready-made settings.
//!
//! To add a new one, write a function based on `base` and add it to `get_presets`.

use crate::*;

#[derive(Tsify)]
#[tsify(into_wasm_abi)]
#[derive(Clone, Debug, Serialize)]
pub struct Preset {
	pub name: String,
	pub setting: Setting,
}

/// All presets in the order they're displayed
#[wasm_bindgen]
pub fn get_presets() -> Vec<Preset> {
	let presets = [
		("Schieber 1000", setting_schieber()),
		("Molotow", setting_molotow()),
		("Coiffeur", setting_coiffeur()),
		("Chaos Schieber 1000", setting_all()),
	];

	presets
		.into_iter()
		.map(|(name, setting)| Preset {
			name: name.to_string(),
			setting,
		})
		.collect()
}

/// Common values of all presets.
/// It's not playable by itself, since no playtype is allowed.
fn base() -> Setting {
	Setting {
		num_players: 4,
		team_choosing: TeamChoosing::Periodic(2),
		end_condition: EndCondition::None,

		point_eval: PointEval::Add,
		points_only_announcer: false,
		less_points_win: false,
		point_recv_order: vec![
			PointRule::Marriage,
			PointRule::TableShow,
			PointRule::Show,
			PointRule::Play,
		],

		allow_shows: true,
		show_gives_negative: false,
		show_use_multiplicator: false,

		allow_table_shows: false,
		table_show_gives_negative: false,
		table_show_use_multiplicator: false,

		show_points_maximum: 300,

		allow_marriage: true,
		marriage_points: 20,
		marriage_use_multiplicator: false,

		announce: AnnounceRule::Choose,
		playtype: playtype_settings(|_| PlaytypeSetting {
			allow: false,
			multiplier: 1,
			passed_player_begins: false,
		}),

		strict_undertrumpf: true,
		allow_misere: false,

		match_points: 100,
		last_points: 5,

		allow_pass: true,
		allow_back_pass: false,
		pass_to_same_team: true,

		startcondition: StartingCondition::Random,
		apply_startcondition_on_revanche: false,
	}
}

/// Create the settings of all playtypes, sorted by their ID
fn playtype_settings(get_setting: impl Fn(Playtype) -> PlaytypeSetting) -> Vec<PlaytypeSetting> {
	(0..NUM_PLAYTYPES)
		.filter_map(Playtype::from_id)
		.map(get_setting)
		.collect()
}

pub fn setting_schieber() -> Setting {
	Setting {
		end_condition: EndCondition::Points(1000),
		show_use_multiplicator: true,
		playtype: playtype_settings(|pt| {
			let multiplier_opt = match pt {
				Playtype::Color(0) => Some(1),
				Playtype::Color(1) => Some(1),
				Playtype::Color(2) => Some(2),
				Playtype::Color(3) => Some(2),
				Playtype::Updown => Some(3),
				Playtype::Downup => Some(3),
				_ => None,
			};

			PlaytypeSetting {
				allow: multiplier_opt.is_some(),
				multiplier: multiplier_opt.unwrap_or(1),
				passed_player_begins: false,
			}
		}),
		startcondition: StartingCondition::Card(Card::new(0, 4)),
		..base()
	}
}

pub fn setting_molotow() -> Setting {
	Setting {
		team_choosing: TeamChoosing::None,
		end_condition: EndCondition::Rounds(12),
		less_points_win: true,
		show_gives_negative: true,
		allow_table_shows: true,
		marriage_points: -20,
		announce: AnnounceRule::Random,
		playtype: playtype_settings(|pt| PlaytypeSetting {
			allow: (pt == Playtype::Molotow),
			multiplier: 1,
			passed_player_begins: false,
		}),
		strict_undertrumpf: false,
		allow_pass: false,
		..base()
	}
}

pub fn setting_coiffeur() -> Setting {
	Setting {
		points_only_announcer: true,
		show_use_multiplicator: true,
		table_show_use_multiplicator: true,
		marriage_use_multiplicator: true,
		announce: AnnounceRule::Onetime {
			link_slalom: false,
			link_big_slalom: false,
			link_guschtimary: false,
			link_misere: false,
			jokers: vec![JokerRule { multiplier: 7 }, JokerRule { multiplier: 8 }],
		},
		playtype: playtype_settings(|pt| {
			let multiplier_opt = match pt {
				Playtype::Color(1) => Some(1),
				Playtype::Color(2) => Some(2),
				Playtype::Color(0) => Some(3),
				Playtype::Color(3) => Some(4),
				Playtype::Updown => Some(5),
				Playtype::Downup => Some(6),
				_ => None,
			};
			PlaytypeSetting {
				allow: multiplier_opt.is_some(),
				multiplier: multiplier_opt.unwrap_or(1),
				passed_player_begins: true,
			}
		}),
		allow_back_pass: true,
		pass_to_same_team: false,
		..base()
	}
}

pub fn setting_all() -> Setting {
	Setting {
		end_condition: EndCondition::Points(1000),
		allow_misere: true,
		playtype: playtype_settings(|pt| {
			let is_trumpf = matches!(pt, Playtype::Color(_) | Playtype::ColorDownup(_));
			PlaytypeSetting {
				allow: true,
				multiplier: 1,
				passed_player_begins: !is_trumpf,
			}
		}),
		startcondition: StartingCondition::Card(Card::new(0, 4)),
		..base()
	}
}
