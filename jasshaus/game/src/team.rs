use crate::*;

pub type TeamID = usize;

#[derive(Clone, PartialEq, Eq, std::fmt::Debug, Default, Serialize, Deserialize)]
#[wasm_bindgen]
pub struct Team {
	pub points: i32,
	pub won_points: i32,
	pub show_points: i32,
	pub marriage_points: i32,
	pub target: Option<i32>, // Used for Difference
	pub won: Cardset,
	pub(crate) announced: Option<Box<PlaytypeSet>>,
}

#[wasm_bindgen]
impl Team {
	pub fn gain_points(&self) -> i32 {
		self.won_points + self.show_points + self.marriage_points
	}

	pub fn cur_points(&self) -> i32 {
		self.points + self.gain_points()
	}

	pub fn clear_round_data(&mut self) {
		self.won_points = 0;
		self.show_points = 0;
		self.marriage_points = 0;
		self.target = None;
		self.won.clear();
	}
}
