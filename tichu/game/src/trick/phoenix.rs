use super::shape::single_card;
use super::*;

pub struct Phoenix;

impl TrickRule for Phoenix {
	fn candidates(&self, cards: &Cardset) -> Vec<Trick> {
		single_card(TrickKind::Phoenix, PHOENIX, cards)
	}

	fn can_beat(&self, _own: &Trick, table: &Trick) -> bool {
		table.kind == TrickKind::Single
	}

	fn played_power(&self, own: &Trick, table_opt: Option<&Trick>) -> Power {
		table_opt.map_or(own.power, |table| table.power)
	}
}
