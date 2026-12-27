use serde::{Deserialize, Serialize};
use tsify_next::Tsify;
use wasm_bindgen::prelude::*;

use htmlform::HtmlForm;
use htmlform_macros::HtmlForm;

pub const NUM_COLORS: usize = 4;
pub const NUM_NUMBERS: usize = 9;
pub const NUM_CARDS: usize = NUM_COLORS * NUM_NUMBERS;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, std::fmt::Debug, Hash)]
pub enum Color {
	Shield,
	Acorn,
	Rose,
	Bell,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, std::fmt::Debug, Hash)]
#[repr(u8)]
pub enum CardNumber {
	Six,
	Seven,
	Eight,
	Nine,
	Ten,
	Boy,
	Queen,
	King,
	Ace,
}

/// The standard card struct.
/// Contains a color and a number.
#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(
	Clone,
	Copy,
	PartialEq,
	Eq,
	Serialize,
	Deserialize,
	std::fmt::Debug,
	Hash,
	PartialOrd,
	Ord,
	HtmlForm,
)]
#[cfg_attr(debug_assertions, derive(mem_dbg::MemSize))]
pub struct Card {
	pub color: u8,
	pub number: u8,
}

impl Card {
	pub fn new(color: u8, number: u8) -> Self {
		Card { color, number }
	}

	pub fn from_id(card_id: u8) -> Self {
		Card {
			color: card_id / NUM_NUMBERS as u8,
			number: card_id % NUM_NUMBERS as u8,
		}
	}

	pub fn get_id(&self) -> u8 {
		self.color * NUM_NUMBERS as u8 + self.number
	}

	pub fn is_legal(&self) -> bool {
		let col = (0..NUM_COLORS as u8).contains(&self.color);
		let num = (0..NUM_NUMBERS as u8).contains(&self.number);
		col && num
	}
}

impl Default for Card {
	fn default() -> Self {
		Card::new(4, 2)
	}
}

/// Return a Vec<Card> containing all possible cards
#[wasm_bindgen]
pub fn all_cards() -> Vec<Card> {
	(0..NUM_COLORS)
		.flat_map(|col| (0..NUM_NUMBERS).map(move |num| Card::new(col as u8, num as u8)))
		.collect()
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen]
pub fn card_from_id(id: u8) -> Card {
	Card::from_id(id)
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen]
pub fn get_card_id(card: Card) -> u8 {
	card.get_id()
}

/// A bitset containing cards info
/// There are no duplicates.
#[derive(Default, PartialEq, Eq, std::fmt::Debug, Clone, Copy, Serialize, Deserialize)]
#[cfg_attr(debug_assertions, derive(mem_dbg::MemSize))]
#[wasm_bindgen]
pub struct Cardset {
	pub(crate) list: u64,
}

#[wasm_bindgen]
impl Cardset {
	#[wasm_bindgen(constructor)]
	pub fn new(list: u64) -> Self {
		Cardset { list }
	}

	pub fn insert(&mut self, card: Card) {
		self.list |= 1u64 << card.get_id();
	}

	pub fn merge(&mut self, set: Cardset) {
		self.list |= set.list;
	}

	pub fn erase(&mut self, card: Card) {
		self.list &= !(1u64 << card.get_id());
	}

	pub fn clear(&mut self) {
		self.list = 0;
	}

	pub fn len(&self) -> usize {
		self.list.count_ones() as usize
	}

	pub fn contains(&self, card: Card) -> bool {
		self.list & (1 << card.get_id()) != 0
	}

	pub fn has_color(&self, color: u8) -> bool {
		self.list & (0x01FF << (color * 9)) != 0
	}

	pub fn only_has_color(&self, color: u8) -> bool {
		self.list & (0x01FF << (color * 9)) == self.list
	}

	pub fn count_color(&self, color: u8) -> u32 {
		(self.list & (0x01FF << (color * NUM_NUMBERS as u8))).count_ones()
	}

	pub fn count_number(&self, number: u8) -> u32 {
		(self.list & (0x0008040201 << number)).count_ones()
	}

	/// Return the cards in the set as Vec<Card>
	pub fn as_vec(&self) -> Vec<Card> {
		all_cards()
			.into_iter()
			.filter(|c| self.contains(*c))
			.collect()
	}
}

impl From<Vec<Card>> for Cardset {
	fn from(item: Vec<Card>) -> Self {
		let mut set = Cardset::new(0);
		for card in item {
			set.insert(card)
		}
		set
	}
}
