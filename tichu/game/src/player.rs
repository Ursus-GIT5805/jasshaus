use crate::*;

#[tsify_next::declare]
pub type PlayerID = usize;

#[wasm_bindgen(getter_with_clone)]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
	pub team_id: TeamID,

	pub num_cards: usize,
	pub finished: bool,
	pub won_cards: Cardset,
	pub tichu: Option<TichuState>,
	pub has_exchanged: bool,

	// Private Information
	pub cards: Cardset,
	#[wasm_bindgen(skip)]
	pub exchange: Vec<Card>,
}

impl Player {
	pub fn new(team_id: TeamID) -> Self {
		Self {
			team_id,

			num_cards: 0,
			cards: Cardset::default(),
			exchange: vec![],
			finished: false,

			won_cards: Cardset::default(),
			tichu: None,
			has_exchanged: false,
		}
	}

	pub fn has_called(&self) -> bool {
        self.tichu.is_some()
	}

	pub fn clear_round_data(&mut self) {
		self.num_cards = 0;
		self.cards.clear();
		self.won_cards.clear();
		self.exchange.clear();

		self.tichu = None;
		self.has_exchanged = false;
		self.finished = false;
	}

	pub fn finished(&self) -> bool {
		self.finished
	}
}
