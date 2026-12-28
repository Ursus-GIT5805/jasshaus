use std::ops::Range;

use super::shape::*;
use super::*;

/// Returns all ranges of numbers with at least the given length
pub fn number_ranges(min_len: u8) -> Vec<Range<u8>> {
	let end = NUMBER_END as u8;

	(0..end)
		.flat_map(|start| (start + min_len..=end).map(move |stop| start..stop))
		.collect()
}

fn range_to_groups(range: Range<u8>, count: usize) -> Vec<Group> {
	range.map(|number| Group { number, count }).collect()
}

/// Returns the tricks consisting of at least `min_len` consecutive numbers with `count` cards each
pub fn consecutive(kind: TrickKind, count: usize, min_len: u8, cards: &Cardset) -> Vec<Trick> {
	number_ranges(min_len)
		.into_iter()
		.filter_map(|range| {
			let power = range.start;
			let groups = range_to_groups(range, count);
			build_trick(kind, power, &groups, cards)
		})
		.collect()
}

/// Orders the cards by number, with the Phoenix at the position it replaces
pub fn consecutive_order(trick: &Trick, count: usize) -> Vec<Card> {
	let len = (trick.cards.len() / count) as u8;
	let groups = range_to_groups(trick.power..trick.power + len, count);
	choose_cards(&groups, &trick.cards).unwrap_or_default()
}

/// The number the Phoenix replaces, determined by its position
pub fn consecutive_phoenix_number(trick: &Trick, count: usize) -> u8 {
	let cards = consecutive_order(trick, count);
	let position = cards.iter().position(|&card| card == PHOENIX).unwrap_or(0);
	let group_index = position / count;

	trick.power + group_index as u8
}
