use super::consecutive::{consecutive, consecutive_order};
use super::*;

/// At least two consecutive pairs
pub struct Stairs;

impl TrickRule for Stairs {
	fn candidates(&self, cards: &Cardset) -> Vec<Trick> {
		consecutive(TrickKind::Stairs, 2, 2, cards)
	}

	fn display_order(&self, own: &Trick) -> Vec<Card> {
		consecutive_order(own, 2)
	}
}
