use super::samenum::same_number;
use super::shape::without_phoenix;
use super::*;

/// All four cards of the same number
pub struct QuadBomb;

impl TrickRule for QuadBomb {
	fn candidates(&self, cards: &Cardset) -> Vec<Trick> {
		same_number(TrickKind::QuadBomb, 4, &without_phoenix(cards))
	}

	fn tier(&self) -> u8 {
		1
	}
}
