use super::shape::single_card;
use super::*;

/// Passes the lead to the partner
pub struct Dog;

impl TrickRule for Dog {
	fn candidates(&self, cards: &Cardset) -> Vec<Trick> {
		single_card(TrickKind::Dog, DOG, cards)
	}

	fn can_beat(&self, _own: &Trick, _table: &Trick) -> bool {
		false
	}

	fn on_play(&self, game: &mut Game, _trick: Trick, plr_id: PlayerID) {
		game.pass_lead_to_teammate(plr_id);
	}
}
