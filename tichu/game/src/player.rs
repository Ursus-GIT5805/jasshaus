use crate::*;

pub type PlayerID = usize;

#[wasm_bindgen(getter_with_clone)]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
	pub team_id: TeamID,

	pub num_cards: usize,
	pub finished: bool,
	pub won_cards: Cardset,
	pub tichu: TichuState,
	pub has_exchanged: bool,

	// Private Information
	pub cards: Cardset,
	#[wasm_bindgen(skip)]
	pub exchange: Vec<Card>,
}

impl Player {
	pub fn new(team_id: usize) -> Self {
		Self {
			team_id,

			num_cards: 0,
			cards: Cardset::default(),
			exchange: vec![],
			finished: false,

			won_cards: Cardset::default(),
			tichu: TichuState::None,
			has_exchanged: false,
		}
	}

	pub fn has_called(&self) -> bool {
		self.tichu != TichuState::None
	}

	pub fn clear_round_data(&mut self) {
		self.num_cards = 0;
		self.cards.clear();
		self.won_cards.clear();
		self.exchange.clear();

		self.tichu = TichuState::None;
		self.has_exchanged = false;
		self.finished = false;
	}

	pub fn finished(&self) -> bool {
		self.finished
	}
}
