//! Every type of trick is described in its own file by implementing `TrickRule`.
//!
//! To add a new type of trick:
//! 1. Create a file with a unit struct implementing `TrickRule`
//! 2. Add it to `register_tricks!` below

// Helpers for building tricks
mod consecutive;
mod samenum;
mod shape;

use std::cmp::{Ordering, Reverse};

use serde::{Deserialize, Serialize};
use tsify_next::Tsify;
use wasm_bindgen::prelude::*;

use crate::card::*;
use crate::{BestTrick, Game, PlayerID};

type Power = u8;

/// The rules of a type of trick.
/// Everything with a body is a default and can be overridden.
pub trait TrickRule {
	/// Returns one trick per shape that can be built from the given cards
	/// (i.e. not every combination of colors)
	fn candidates(&self, cards: &Cardset) -> Vec<Trick>;

	/// A trick of a higher tier always beats a trick of a lower one.
	/// Everything above 0 is a bomb.
	fn tier(&self) -> u8 {
		0
	}

	fn can_beat(&self, own: &Trick, table: &Trick) -> bool {
		default_can_beat(own, table)
	}

	/// The power of the trick once it lies on the table
	fn played_power(&self, own: &Trick, _table_opt: Option<&Trick>) -> Power {
		own.power
	}

	/// The cards in the order they should be displayed
	fn display_order(&self, own: &Trick) -> Vec<Card> {
		own.cards.as_vec()
	}

	/// The number the Phoenix stands for, if the trick contains it
	fn phoenix_number(&self, own: &Trick) -> u8 {
		own.power
	}

	/// Whether the round can't end while this trick lies on the table
	fn must_be_won(&self) -> bool {
		false
	}

	/// Called when the trick is played, after the cards left the player's hand
	fn on_play(&self, game: &mut Game, trick: Trick, plr_id: PlayerID) {
		let best = BestTrick {
			owner: plr_id,
			trick,
		};

		game.best_trick_opt = Some(best);
		game.advance_player();
	}

	/// Called when nobody has beaten the trick
	fn on_win(&self, game: &mut Game) {
		game.collect_trick();
	}
}

/// Compares the tier first, then the power of tricks with the same kind and length
fn default_can_beat(own: &Trick, table: &Trick) -> bool {
	let tier_diff = own.rule().tier().cmp(&table.rule().tier());

	match tier_diff {
		Ordering::Greater => true,
		Ordering::Less => false,
		Ordering::Equal => {
			let same_kind = own.kind == table.kind;
			let same_length = own.cards.len() == table.cards.len();
			let stronger = table.power < own.power;

			same_kind && same_length && stronger
		}
	}
}

// ---

macro_rules! register_tricks {
	($($module:ident :: $kind:ident),* $(,)?) => {
		$(mod $module;)*

		#[derive(Tsify)]
		#[tsify(into_wasm_abi, from_wasm_abi)]
		#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
		pub enum TrickKind {
			$($kind),*
		}

		impl TrickKind {
			pub const ALL: &'static [TrickKind] = &[$(TrickKind::$kind),*];

			pub(crate) fn rule(&self) -> &'static dyn TrickRule {
				match self {
					$(TrickKind::$kind => &$module::$kind),*
				}
			}
		}
	};
}

// Macro defines TrickKind!
register_tricks! {
	single::Single,
	double::Double,
	triple::Triple,
	fullhouse::Fullhouse,
	street::Street,
	stairs::Stairs,
	quadbomb::QuadBomb,
	streetbomb::StreetBomb,
	dog::Dog,
	dragon::Dragon,
	phoenix::Phoenix,
}

// ---

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Trick {
	pub kind: TrickKind,
	pub power: u8,
	pub cards: Cardset,
}

impl Trick {
	pub(crate) fn rule(&self) -> &'static dyn TrickRule {
		self.kind.rule()
	}

	/// Returns whether this trick can beat the given trick
	pub fn can_beat(&self, table: &Trick) -> bool {
		self.rule().can_beat(self, table)
	}

	/// Returns whether this trick is a bomb
	pub fn is_bomb(&self) -> bool {
		self.rule().tier() > 0
	}
}

// ---

/// Returns the tricks which can be built from the given cards (one per shape)
pub fn possible_tricks(cards: &Cardset) -> Vec<Trick> {
	TrickKind::ALL
		.iter()
		.flat_map(|kind| kind.rule().candidates(cards))
		.collect()
}

/// Returns all tricks which use exactly the given cards, starting with the strongest
#[wasm_bindgen]
pub fn parse_all_tricks(item: Cardset) -> Vec<Trick> {
	let mut tricks = possible_tricks(&item);
	tricks.retain(|trick| trick.cards.len() == item.len());
	tricks.sort_by_key(|trick| Reverse((trick.rule().tier(), trick.power)));
	tricks
}

#[wasm_bindgen]
pub fn parse_trick(item: Vec<Card>) -> Option<Trick> {
	let cardset = Cardset::from(item);
	Trick::try_from(cardset).ok()
}

#[wasm_bindgen]
pub fn is_bomb(trick: Trick) -> bool {
	trick.is_bomb()
}

/// Returns the cards of the trick in the order they should be displayed
#[wasm_bindgen]
pub fn get_display_cards(trick: Trick) -> Vec<Card> {
	trick.rule().display_order(&trick)
}

/// Returns the number the Phoenix stands for, or nothing if the trick doesn't contain it.
/// If it's played alone, it's the number of the card below.
#[wasm_bindgen]
pub fn get_phoenix_number(trick: Trick) -> Option<u8> {
	let has_phoenix = trick.cards.contains(PHOENIX);
	has_phoenix.then(|| trick.rule().phoenix_number(&trick))
}

/// Returns whether the given cardset can fulfill the wish, considering it must beat the given trick
pub fn can_fulfill(cardset: &Cardset, table: &Trick, number: u8) -> bool {
	possible_tricks(cardset)
		.iter()
		.filter(|trick| trick.cards.count_number(number) > 0)
		.any(|trick| trick.can_beat(table))
}

/// Returns true if the given list of cards contains a bomb
#[wasm_bindgen]
pub fn contains_bomb(cards: Vec<Card>) -> bool {
	let cardset = Cardset::from(cards);
	possible_tricks(&cardset).iter().any(Trick::is_bomb)
}

// ---

impl TryFrom<Cardset> for Trick {
	type Error = ();

	/// Fails if the cards form no trick or if they are ambiguous
	fn try_from(value: Cardset) -> Result<Self, Self::Error> {
		let v = parse_all_tricks(value);

		if v.len() == 1 {
			Ok(v[0].clone())
		} else {
			Err(())
		}
	}
}

impl Into<Cardset> for Trick {
	fn into(self) -> Cardset {
		self.cards
	}
}

impl TryFrom<Card> for Trick {
	type Error = ();
	fn try_from(value: Card) -> Result<Self, Self::Error> {
		Self::try_from(Cardset::from(value))
	}
}
