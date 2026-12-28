use super::consecutive::{consecutive, consecutive_order, consecutive_phoenix_number};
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

	fn phoenix_number(&self, own: &Trick) -> u8 {
		consecutive_phoenix_number(own, 2)
	}
}
