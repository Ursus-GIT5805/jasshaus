use super::consecutive::{consecutive, consecutive_order, consecutive_phoenix_number};
use super::*;

/// At least five consecutive cards
pub struct Street;

fn is_single_colored(trick: &Trick) -> bool {
	let cards = trick.cards.as_vec();
	let color = cards[0].color;
	cards.iter().all(|card| card.color == color)
}

impl TrickRule for Street {
	fn candidates(&self, cards: &Cardset) -> Vec<Trick> {
		let mut tricks = consecutive(TrickKind::Street, 1, 5, cards);
		// Those are street bombs
		tricks.retain(|trick| !is_single_colored(trick));
		tricks
	}

	fn display_order(&self, own: &Trick) -> Vec<Card> {
		consecutive_order(own, 1)
	}

	fn phoenix_number(&self, own: &Trick) -> u8 {
		consecutive_phoenix_number(own, 1)
	}
}
