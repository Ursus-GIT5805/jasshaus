use crate::*;

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(Clone, PartialEq, Error, Debug, Serialize, Deserialize)]
pub enum GameError {
	#[error("Can't do during this state")]
	WrongTime,
	#[error("The wish is not legal")]
	IllegalWish,
	#[error("The current wish is unfulfilled")]
	UnfulfilledWish,
	#[error("The trick can't beat the current one")]
	TrickTooWeak,
	#[error("The cards don't form the given trick")]
	IllegalTrick,
	#[error("Player does not own the needed cards")]
	MissingCards,

	#[error("The exchange is illegal")]
	IllegalExchange,
}

impl Game {
	/// Returns true when the given player can fold
	pub fn can_fold(&self, plr_id: PlayerID) -> bool {
		if self.phase != Phase::Playing || self.current_player != plr_id {
			return false;
		}

		let trick = match &self.best_trick_opt {
			Some(best) => &best.trick,
			None => return false,
		};

		if let Some(num) = self.wished_number {
			let hand = &self.players[plr_id].cards;

			if can_fulfill(hand, trick, num) {
				return false;
			}
		}

		true
	}

	/// Checks whether the given player can choose the cards to exchange
	pub fn can_exchange(&self, plr_id: PlayerID) -> bool {
		self.phase == Phase::Exchange && !self.players[plr_id].has_exchanged
	}

	/// Checks whether the given player can take back the exchanging cards
	pub fn can_undo_exchange(&self, plr_id: PlayerID) -> bool {
		self.phase == Phase::Exchange && self.players[plr_id].has_exchanged
	}

	/// Checks whether the given player can announce Tichu
	pub fn can_call_tichu(&self, plr_id: PlayerID) -> bool {
		self.check_call(TichuState::Tichu, plr_id).is_ok()
	}

	/// Checks whether the given player can announce Grand Tichu
	pub fn can_call_grand_tichu(&self, plr_id: PlayerID) -> bool {
		self.check_call(TichuState::GrandTichu, plr_id).is_ok()
	}

	/// Checks whether the given player can announce the given state
	pub fn can_call(&self, plr_id: PlayerID) -> bool {
		self.players
			.get(plr_id)
			.map(|p| p.tichu.is_none())
			.unwrap_or(false)
	}

	/// Checks whether the given player can get the remaining cards (and call Grand Tichu)
	pub fn can_get_cards(&self, plr_id: PlayerID) -> bool {
		let finished = self
			.players
			.get(plr_id)
			.map(Player::finished)
			.unwrap_or(true);

		self.phase == Phase::Distributing && !finished
	}

	/// Checks whether the given 'plr_id' can give the cards away to 'target'.
	pub fn can_give_away(&self, target: PlayerID, plr_id: PlayerID) -> bool {
		if self.players.len() <= target {
			return false;
		}

		let tid1 = self.players[plr_id].team_id;
		let tid2 = self.players[target].team_id;

		self.phase == Phase::GiveAway && self.current_player == plr_id && tid1 != tid2
	}
}

impl Game {
	/// Check whether the given player may do this action
	pub fn check_action(&self, action: &Action, plr_id: PlayerID) -> Result<(), GameError> {
		if self.is_game_over() {
			return Err(GameError::WrongTime);
		}

		let is_legal = match action {
			Action::Play(trick, wish_opt) => return self.check_play(trick, *wish_opt, plr_id),
			Action::Fold => self.can_fold(plr_id),
			Action::Call(tichu) => return self.check_call(*tichu, plr_id),
			Action::FinishDistribution => self.can_get_cards(plr_id),
			Action::Exchange(Some(cards)) => return self.check_exchange(cards, plr_id),
			// Only the server hides the cards
			Action::Exchange(None) => false,
			Action::UndoExchange => self.can_undo_exchange(plr_id),
			Action::GiveAway(target) => self.can_give_away(*target, plr_id),
		};

		if is_legal {
			Ok(())
		} else {
			Err(GameError::WrongTime)
		}
	}

	/// Checks whether the given Trick (and wish) is legally playable by the plr
	pub fn check_play(
		&self,
		trick: &Trick,
		wish: Option<u8>,
		plr_id: PlayerID,
	) -> Result<(), GameError> {
		let cards = &trick.cards;
		let hand = &self.players[plr_id].cards;

		if self.phase != Phase::Playing || self.players[plr_id].finished() {
			return Err(GameError::WrongTime);
		}
		// Don't trust the client that the cards actually form this trick
		if !parse_all_tricks(cards.clone()).contains(trick) {
			return Err(GameError::IllegalTrick);
		}
		if !self.players[plr_id].cards.contains_set(cards.clone()) {
			println!("Player doesn't not have the cards!");
			return Err(GameError::MissingCards);
		}
		if let Some(num) = wish {
			let in_range = (1..NUMBER_END as u8).contains(&num);

			if !cards.contains(ONE) || !in_range {
				return Err(GameError::IllegalWish);
			}
		}

		if plr_id != self.current_player {
			// Only bombs can be played out of turn, if a trick was already played
			if !trick.is_bomb() || self.best_trick_opt.is_none() {
				return Err(GameError::WrongTime);
			}
		}

		let best = match &self.best_trick_opt {
			Some(best) => &best.trick,
			None => {
				// no best trick, so there might be a wish
				let res = if let Some(wish) = self.wished_number {
					cards.count_number(wish) != 0 || hand.count_number(wish) == 0
				} else {
					true
				};

				if res {
					return Ok(());
				} else {
					return Err(GameError::UnfulfilledWish);
				}
			}
		};

		// Check if the wish is considered. It doesn't matter for bombs played out of turn.
		if let Some(wish) = self.wished_number {
			let must_fulfill = plr_id == self.current_player && can_fulfill(hand, best, wish);

			if must_fulfill && cards.count_number(wish) == 0 {
				return Err(GameError::UnfulfilledWish);
			}
		}

		if trick.can_beat(best) {
			Ok(())
		} else {
			Err(GameError::TrickTooWeak)
		}
	}

	pub fn check_call(&self, tichu: TichuState, plr_id: PlayerID) -> Result<(), GameError> {
		let num_cards = self.players.get(plr_id).map(|p| p.num_cards).unwrap_or(0);

		let is_legal = match tichu {
			TichuState::Tichu => {
				let phase_condition = match self.phase {
					Phase::Distributing | Phase::Exchange => true,
					Phase::Playing => {
						num_cards == self.cards_per_player() && self.first_finished.is_none()
					}
					_ => false,
				};

				phase_condition
			}
			TichuState::GrandTichu => {
				let phase_condition = match self.phase {
					Phase::Distributing => num_cards == self.setting.num_cards_gt,
					_ => false,
				};

				phase_condition
			}
		};

		if is_legal && !self.has_called(plr_id) {
			Ok(())
		} else {
			return Err(GameError::WrongTime);
		}
	}

	/// Checks whether the given player can legally exchange the given cards
	pub fn check_exchange(&self, cards: &[Card], plr_id: PlayerID) -> Result<(), GameError> {
		if !self.can_exchange(plr_id) {
			return Err(GameError::WrongTime);
		}

		// A Cardset can't contain illegal cards, so this must be checked first
		if !cards.iter().all(Card::is_legal) {
			return Err(GameError::IllegalExchange);
		}

		let plr = &self.players[plr_id];

		let set = Cardset::from(cards.iter().copied());

		// Each other player gets a card
		let num_others = self.players.len() - 1;
		let is_complete = cards.len() == num_others && set.len() == cards.len();

		let player_has_cards = plr.cards.contains_set(set);

		let good = is_complete && player_has_cards;

		if good {
			Ok(())
		} else {
			Err(GameError::IllegalExchange)
		}
	}
}
