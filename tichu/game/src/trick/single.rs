use super::samenum::same_number;
use super::shape::without_phoenix;
use super::*;

/// A single card (except for the Dog, Dragon, and Phoenix)
pub struct Single;

impl TrickRule for Single {
	fn candidates(&self, cards: &Cardset) -> Vec<Trick> {
		same_number(TrickKind::Single, 1, &without_phoenix(cards))
	}

	fn can_beat(&self, own: &Trick, table: &Trick) -> bool {
		let beats_phoenix = table.kind == TrickKind::Phoenix && table.power < own.power;
		beats_phoenix || default_can_beat(own, table)
	}
}
