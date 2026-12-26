use super::shape::single_card;
use super::*;
use crate::Phase;

/// The highest single card, but the won cards must be given to an opponent
pub struct Dragon;

impl TrickRule for Dragon {
	fn candidates(&self, cards: &Cardset) -> Vec<Trick> {
		single_card(TrickKind::Dragon, DRAGON, cards)
	}

	fn can_beat(&self, _own: &Trick, table: &Trick) -> bool {
		matches!(table.kind, TrickKind::Single | TrickKind::Phoenix)
	}

	fn must_be_won(&self) -> bool {
		true
	}

	/// The cards are collected in `Game::give_away`
	fn on_win(&self, game: &mut Game) {
		game.phase = Phase::GiveAway;
	}
}
