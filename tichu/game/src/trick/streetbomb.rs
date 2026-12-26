use super::consecutive::number_ranges;
use super::*;

/// At least five consecutive cards of the same color
pub struct StreetBomb;

impl TrickRule for StreetBomb {
	fn candidates(&self, cards: &Cardset) -> Vec<Trick> {
		let mut tricks = vec![];

		for color in 0..NUM_COLORS as u8 {
			for range in number_ranges(5) {
				let power = range.start;
				let street = Cardset::from(range.map(|number| Card::new(color, number)));

				if cards.contains_set(street.clone()) {
					tricks.push(Trick {
						kind: TrickKind::StreetBomb,
						power,
						cards: street,
					});
				}
			}
		}

		tricks
	}

	fn tier(&self) -> u8 {
		2
	}

	/// A longer street bomb wins regardless of its power
	fn can_beat(&self, own: &Trick, table: &Trick) -> bool {
		let is_longer = table.kind == own.kind && table.cards.len() < own.cards.len();
		is_longer || default_can_beat(own, table)
	}
}
