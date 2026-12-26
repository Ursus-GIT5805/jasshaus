use super::*;

/// A number and how many cards of it are needed
pub struct Group {
	pub number: u8,
	pub count: usize,
}

fn cards_of_number(cards: &Cardset, number: u8) -> Vec<Card> {
	if number == ONE.number {
		return cards.contains(ONE).then_some(ONE).into_iter().collect();
	}

	(0..NUM_COLORS as u8)
		.map(|color| Card::new(color, number))
		.filter(|&card| cards.contains(card))
		.collect()
}

/// Chooses cards for the given groups, in the order of the groups.
/// Missing cards are replaced by the Phoenix if it's available (except for the One).
pub fn choose_cards(groups: &[Group], cards: &Cardset) -> Option<Vec<Card>> {
	let mut jokers = cards.count_jokers();
	let mut chosen = vec![];

	for group in groups {
		let mut owned = cards_of_number(cards, group.number);
		owned.truncate(group.count);

		let missing = group.count - owned.len();
		let replaces_one = missing > 0 && group.number == ONE.number;
		if jokers < missing || replaces_one {
			return None;
		}

		jokers -= missing;
		chosen.extend(owned);
		chosen.extend(vec![PHOENIX; missing]);
	}

	Some(chosen)
}

/// Builds a trick consisting of the given groups
pub fn build_trick(
	kind: TrickKind,
	power: Power,
	groups: &[Group],
	cards: &Cardset,
) -> Option<Trick> {
	let chosen = choose_cards(groups, cards)?;

	Some(Trick {
		kind,
		power,
		cards: Cardset::from(chosen),
	})
}

/// Builds a trick consisting of only the given card
pub fn single_card(kind: TrickKind, card: Card, cards: &Cardset) -> Vec<Trick> {
	if !cards.contains(card) {
		return vec![];
	}

	vec![Trick {
		kind,
		power: 0,
		cards: Cardset::from(card),
	}]
}

pub fn without_phoenix(cards: &Cardset) -> Cardset {
	let mut out = cards.clone();
	out.erase(PHOENIX);
	out
}
