use super::shape::*;
use super::*;

/// A triplet and a pair, where the triplet determines the power
pub struct Fullhouse;

fn fullhouse_groups(triplet: u8, pair: u8) -> [Group; 2] {
	[
		Group {
			number: triplet,
			count: 3,
		},
		Group {
			number: pair,
			count: 2,
		},
	]
}

impl TrickRule for Fullhouse {
	fn candidates(&self, cards: &Cardset) -> Vec<Trick> {
		let mut tricks = vec![];

		for triplet in 0..NUMBER_END as u8 {
			for pair in 0..NUMBER_END as u8 {
				if triplet == pair {
					continue;
				}

				let groups = fullhouse_groups(triplet, pair);
				tricks.extend(build_trick(TrickKind::Fullhouse, triplet, &groups, cards));
			}
		}

		tricks
	}

	/// The first three cards are the triplet
	fn display_order(&self, own: &Trick) -> Vec<Card> {
		let cards = own.cards.as_nonspecial_vec();
		let pair_card = match cards.iter().find(|card| card.number != own.power) {
			Some(card) => card,
			None => return own.cards.as_vec(),
		};

		let groups = fullhouse_groups(own.power, pair_card.number);
		choose_cards(&groups, &own.cards).unwrap_or_default()
	}

	fn phoenix_number(&self, own: &Trick) -> u8 {
		let cards = self.display_order(own);
		let is_in_triplet = cards.iter().take(3).any(|&card| card == PHOENIX);
		if is_in_triplet {
			return own.power;
		}

		// In the pair, the Phoenix is always the last card
		cards.get(3).map_or(own.power, |card| card.number)
	}
}
