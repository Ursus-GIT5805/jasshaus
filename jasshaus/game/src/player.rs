use crate::*;

pub type PlayerID = usize;

#[derive(Clone, PartialEq, Eq, std::fmt::Debug, Default, Serialize, Deserialize)]
#[cfg_attr(debug_assertions, derive(mem_dbg::MemSize))]
#[wasm_bindgen]
pub struct Player {
	pub team_id: TeamID,
	pub hand: Cardset,

	#[wasm_bindgen(skip)]
	pub shows: Vec<Show>,
}

impl Player {
	pub fn clear_round_data(&mut self) {
		self.shows.clear();
		self.hand.clear();
	}

	pub fn get_best_show(&self, ruleset: &RuleSet) -> Option<&Show> {
		let mut show = match self.shows.first() {
			Some(s) => s,
			None => return None,
		};

		for s in self.shows.iter() {
			if ruleset.is_show_stronger(*show, *s) {
				show = s;
			}
		}

		Some(show)
	}
}
