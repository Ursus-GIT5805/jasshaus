use super::shape::*;
use super::*;

/// Returns the tricks consisting of `count` cards with the same number
pub fn same_number(kind: TrickKind, count: usize, cards: &Cardset) -> Vec<Trick> {
	(0..NUMBER_END as u8)
		.filter_map(|number| build_trick(kind, number, &[Group { number, count }], cards))
		.collect()
}
