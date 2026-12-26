use super::samenum::same_number;
use super::*;

/// Two cards with the same number
pub struct Double;

impl TrickRule for Double {
	fn candidates(&self, cards: &Cardset) -> Vec<Trick> {
		same_number(TrickKind::Double, 2, cards)
	}
}
