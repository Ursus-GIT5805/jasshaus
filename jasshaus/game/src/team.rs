use crate::*;

pub type TeamID = usize;

#[derive(Clone, PartialEq, Eq, std::fmt::Debug, Default, Serialize, Deserialize)]
#[wasm_bindgen]
pub struct Team {
	pub points: i32,
	pub(crate) announced: Option<Box<PlaytypeSet>>,

	// RoundData
	pub trick_points: i32,
	pub show_points: i32,
	pub marriage_points: i32,
	pub target: Option<i32>, // Used for Difference
	pub won: Cardset,
}

#[wasm_bindgen]
impl Team {
	pub fn round_points(&self) -> i32 {
		self.trick_points + self.show_points + self.marriage_points
	}

	pub fn total_points(&self) -> i32 {
		self.points + self.round_points()
	}

	pub fn clear_round_data(&mut self) {
		self.trick_points = 0;
		self.show_points = 0;
		self.marriage_points = 0;
		self.target = None;
		self.won.clear();
	}
}
