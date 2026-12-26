use super::samenum::same_number;
use super::*;

/// Three cards with the same number
pub struct Triple;

impl TrickRule for Triple {
	fn candidates(&self, cards: &Cardset) -> Vec<Trick> {
		same_number(TrickKind::Triple, 3, cards)
	}
}
