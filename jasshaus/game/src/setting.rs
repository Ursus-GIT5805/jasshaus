use crate::{card::*, preset::setting_schieber, ruleset::*};

use mem_dbg::MemSize;
use serde::{Deserialize, Serialize};
use tsify_next::Tsify;
use wasm_bindgen::prelude::*;

use htmlform::*;
use htmlform_macros::*;

pub const JOKER_LIMIT: usize = 8;

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(PartialEq, Eq, std::fmt::Debug, Clone, Copy, Serialize, Deserialize)]
#[non_exhaustive]
#[derive(HtmlForm)]
#[cfg_attr(debug_assertions, derive(MemSize))]
pub enum StartingCondition {
	#[Form("#name": "Zufällig")]
	Random,
	#[Form("#name": "Karte")]
	#[Form("#type": "Card")]
	Card(Card),
}

#[derive(PartialEq, Eq, std::fmt::Debug, Clone, Copy, Serialize, Deserialize)]
#[wasm_bindgen]
#[non_exhaustive]
#[derive(HtmlForm)]
#[cfg_attr(debug_assertions, derive(MemSize))]
pub enum PointRule {
	#[Form("#name": "Stich")]
	Play,
	#[Form("#name": "Weis")]
	Show,
	#[Form("#name": "Stöck")]
	Marriage,
	#[Form("#name": "Tischweis")]
	TableShow,
}

pub const NUM_POINT_SOURCES: usize = 4;

/// Rules of how teams are chosen
#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(PartialEq, Eq, std::fmt::Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
#[derive(HtmlForm)]
#[cfg_attr(debug_assertions, derive(MemSize))]
pub enum TeamChoosing {
	#[Form("#name": "Keine Teams")]
	None, // There are no teams, everyone vs everyone
	#[Form("#name": "Periodisch")]
	#[Form("#desc": "Personen werden im gegenuhrzeigersinn bis n periodisch nummeriert.")]
	Periodic(usize), // Creates n teams, where player_id=(pid) has team (pid%n)
	                 // #[Form("#name": "Block")]
	                 // #[Form("#desc": "Immer n spieler nacheinander werden gruppiert.")]
	                 // Blocks(usize), // Creates blocks of n players each
}

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(PartialEq, Eq, std::fmt::Debug, Clone, Copy, Serialize, Deserialize)]
#[non_exhaustive]
#[derive(HtmlForm)]
#[cfg_attr(debug_assertions, derive(MemSize))]
pub enum EndCondition {
	#[Form("#name": "Auf Punkte")]
	Points(i32),
	#[Form("#name": "Auf Runden")]
	Rounds(i32),
	#[Form("#name": "Kein")]
	None,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(PartialEq, Eq, std::fmt::Debug, Clone, Copy, Serialize, Deserialize)]
#[non_exhaustive]
#[derive(HtmlForm)]
#[cfg_attr(debug_assertions, derive(MemSize))]
pub enum PointEval {
	#[Form("#name": "Punkte Addieren")]
	Add,
	#[Form("#name": "Differenz nehmen")]
	Difference {
		#[Form("#name": "Weise berücksichtigen")]
		include_shows: bool,
		#[Form("#name": "Stöck berücksichtigen")]
		include_marriage: bool,

		#[Form("#name": "Nulldifferenz Extrapunkte")]
		zero_diff_points: i32,
		#[Form("#name": "Stich benötigt")]
		#[Form("#desc": "Entscheiden, ob mindestens ein Stich für die Extrapunkte benötigt wird.")]
		needs_win: bool,
	},
}

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(PartialEq, Eq, std::fmt::Debug, Clone, Copy, Serialize, Deserialize)]
#[non_exhaustive]
#[derive(HtmlForm)]
#[cfg_attr(debug_assertions, derive(MemSize))]
pub struct JokerRule {
	#[Form("#name": "Mulitplikator")]
	pub multiplier: i32,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(PartialEq, Eq, std::fmt::Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
#[derive(HtmlForm)]
#[cfg_attr(debug_assertions, derive(MemSize))]
pub enum AnnounceRule {
	#[Form("#name": "Manuelle Ansage")]
	Choose,
	#[Form("#name": "Zufällig")]
	Random,
	#[Form("#name": "Einmal Trumpf")]
	#[Form("#desc": "Jeder Trumpf kann nur einmal angesagt werden. Kann nichts mehr angesagt werden, endet das Spiel.")]
	Onetime {
		#[Form("#name": "Einmal Slalom")]
		#[Form("#desc": "Entweder Slalom Obenabe oder Slalom Undeufe")]
		link_slalom: bool,
		#[Form("#name": "Einmal Riesenslalom")]
		link_big_slalom: bool,
		#[Form("#name": "Einmal Guschti/Mary")]
		link_guschtimary: bool,
		#[Form("#name": "Misere berücksichtigen")]
		#[Form("#desc": "Soll eine Ansage auch den Misère davon verbieten?")]
		link_misere: bool,

		#[Form("#name": "Jokers")]
		jokers: Vec<JokerRule>,
	},
}

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(PartialEq, Eq, std::fmt::Debug, Clone, Copy, Serialize, Deserialize)]
#[non_exhaustive]
#[derive(HtmlForm)]
#[cfg_attr(debug_assertions, derive(MemSize))]
pub struct PlaytypeSetting {
	#[Form("#name": "Erlauben")]
	pub allow: bool,
	#[Form("#name": "Multiplikator")]
	pub multiplier: i32,
	#[Form("#name": "Zugeschobener Spieler beginnt")]
	pub passed_player_begins: bool,
}

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(PartialEq, Eq, std::fmt::Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
#[derive(HtmlForm)]
#[cfg_attr(debug_assertions, derive(MemSize))]
pub struct Setting {
	#[Form("#name": "Anzahl Spieler")]
	pub num_players: usize,
	#[Form("#name": "Teams")]
	pub team_choosing: TeamChoosing,
	#[Form("#name": "Ziel")]
	pub end_condition: EndCondition,
	#[Form("#name": "Punkteauswertung")]
	#[Form("#desc": "Wie werden die Punkte ausgewertet?")]
	pub point_eval: PointEval,

	#[Form("#name": "Punkte nur für Ansager")]
	#[Form("#desc": "Werden die Punkte nur für die ansagende Partei ausgewertet?")]
	pub points_only_announcer: bool,

	#[Form("#name": "Wenig Punkte")]
	#[Form("#desc": "Entscheiden, ob das Ziel ist, möglichst wenig Punkte zu erzielen.")]
	pub less_points_win: bool,
	#[Form("#name": "Punkteregelung")]
	#[Form("#desc": "Reihenfolge der Punkteverrechnung. Zuoberst wird zuerst verrechnet.")]
	pub point_recv_order: Vec<PointRule>,

	#[Form("#name": "Weise erlauben")]
	pub allow_shows: bool,
	#[Form("#name": "Weise geben Negativpunkte")]
	pub show_gives_negative: bool,
	#[Form("#name": "Weisen berücksichtigt Multiplikator")]
	pub show_use_multiplicator: bool,

	#[Form("#name": "Tischweise erlauben")]
	pub allow_table_shows: bool,
	#[Form("#name": "Tischweise geben Negativpunkte")]
	pub table_show_gives_negative: bool,
	#[Form("#name": "Tischweise berücksichtigen Multiplikator")]
	pub table_show_use_multiplicator: bool,

	#[Form("#name": "Maximale Weispunkte")]
	pub show_points_maximum: i32,

	#[Form("#name": "Stöck erlauben")]
	pub allow_marriage: bool,
	#[Form("#name": "Stöckpunkte")]
	pub marriage_points: i32,
	#[Form("#name": "Stöck berücksichtigt Multiplikator")]
	pub marriage_use_multiplicator: bool,

	#[Form("#name": "Ansage")]
	pub announce: AnnounceRule,
	#[Form("#name": "Trumpfeinstellungen")]
	pub playtype: Vec<PlaytypeSetting>,

	#[Form("#name": "Strikte Untertrumpfregel")]
	#[Form("#desc": "Entscheiden, ob man nie untertrumpfen darf (ausser man hat keine andere Wahll)")]
	pub strict_undertrumpf: bool,
	#[Form("#name": "Misère erlauben")]
	pub allow_misere: bool,

	#[Form("#name": "Matchpunkte")]
	pub match_points: i32,
	#[Form("#name": "Punkte des letzten Stichs")]
	pub last_points: i32,

	#[Form("#name": "Schieben erlauben")]
	pub allow_pass: bool,
	#[Form("#name": "Zurückschieben erlauben")]
	pub allow_back_pass: bool,
	#[Form("#name": "Zum gleichen Team schieben")]
	#[Form("#desc": "Entscheiden, falls zum gleichen Team, oder zum nächsten Spieler geschoben wird.")]
	pub pass_to_same_team: bool,

	#[Form("#name": "Beginnender Spieler")]
	#[Form("#desc": "Entscheiden, wie der beginnende Spieler bestimmt wird.")]
	pub startcondition: StartingCondition,
	#[Form("#name": "Diese Regel bei Revanche anwenden")]
	pub apply_startcondition_on_revanche: bool,
}

impl Setting {
	/// Returns whether you need to bid with this setting
	pub fn must_bid(&self) -> bool {
		match self.point_eval {
			PointEval::Difference { .. } => true,
			_ => false,
		}
	}

	/// Returns the number of allowed playtypes
	pub fn num_allowed(&self) -> usize {
		self.playtype.iter().map(|p| p.allow as usize).sum()
	}

	pub fn is_legal(&self) -> Result<(), GameSettingError> {
		// Otherwise, the game would be over before it starts
		let has_illegal_goal = match self.end_condition {
			EndCondition::Points(goal) | EndCondition::Rounds(goal) => goal < 1,
			EndCondition::None => false,
		};
		let has_illegal_card = match self.startcondition {
			StartingCondition::Card(card) => !card.is_legal(),
			StartingCondition::Random => false,
		};
		let has_too_many_jokers = match self.announce {
			AnnounceRule::Onetime { ref jokers, .. } => JOKER_LIMIT < jokers.len(),
			_ => false,
		};

		if has_illegal_goal {
			return Err(GameSettingError::IllegalGoal);
		}
		if self.num_players == 0 {
			return Err(GameSettingError::NoPlayers);
		}
		if self.num_players > NUM_CARDS {
			return Err(GameSettingError::TooManyPlayers);
		}
		if self.team_choosing == TeamChoosing::Periodic(0) {
			return Err(GameSettingError::NoTeams);
		}
		if self.playtype.len() != NUM_PLAYTYPES {
			return Err(GameSettingError::IncorrectAmountPlaytypes);
		}
		if self.num_allowed() == 0 {
			return Err(GameSettingError::NoPlaytypesAllowed);
		}
		if self.point_recv_order.len() != NUM_POINT_SOURCES {
			return Err(GameSettingError::IncorrectAmountPointOrder);
		}
		if has_illegal_card {
			return Err(GameSettingError::IllegalStartingCard);
		}
		if has_too_many_jokers {
			return Err(GameSettingError::TooManyJokers);
		}

		Ok(())
	}
}

impl Default for Setting {
	fn default() -> Self {
		setting_schieber()
	}
}

/// The messages are displayed on the website
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum GameSettingError {
	#[error("Das Ziel muss mindestens 1 sein")]
	IllegalGoal,
	#[error("Es braucht mindestens eine Person")]
	NoPlayers,
	#[error("Es hat zu viele Personen")]
	TooManyPlayers,
	#[error("Es braucht mindestens ein Team")]
	NoTeams,
	#[error("Es ist kein Trumpf erlaubt")]
	NoPlaytypesAllowed,
	#[error("Die Anzahl der Trumpfeinstellungen ist falsch")]
	IncorrectAmountPlaytypes,
	#[error("Die Punkteregelung ist unvollständig")]
	IncorrectAmountPointOrder,
	#[error("Die Startkarte existiert nicht")]
	IllegalStartingCard,
	#[error("Es sind höchstens {} Joker erlaubt", JOKER_LIMIT)]
	TooManyJokers,
}

#[wasm_bindgen]
/// Return whether the given setting is legal
pub fn legal_setting(setting: &Setting) -> bool {
	setting.is_legal().is_ok()
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen]
pub fn must_bid(setting: &Setting) -> bool {
	setting.must_bid()
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen]
pub fn get_gamesettingform() -> String {
	json::stringify(Setting::form_data())
}
