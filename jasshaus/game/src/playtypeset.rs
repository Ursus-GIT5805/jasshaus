use crate::*;

/// A simple bitset containing playtypes
#[derive(Clone, PartialEq, Eq, std::fmt::Debug, Default, Serialize, Deserialize)]
// #[cfg_attr(debug_assertions, derive(mem_dbg::MemSize))]
#[wasm_bindgen]
pub struct PlaytypeSet {
	pub(crate) list: u32,
	pub(crate) list_misere: u32,
	pub(crate) list_jokers: u8,
}

impl PlaytypeSet {
	pub fn new() -> Self {
		Self {
			list: 0,
			list_misere: 0,
			list_jokers: 0,
		}
	}

	pub fn set(&mut self, index: usize, misere: bool, val: bool) {
		if misere {
			if val {
				self.list_misere |= 1 << index;
			} else {
				self.list_misere &= !(1 << index);
			}
		} else {
			if val {
				self.list |= 1 << index;
			} else {
				self.list &= !(1 << index);
			}
		}
	}

	pub fn insert(&mut self, pt: Playtype, misere: bool) {
		let index = pt.get_id();

		self.set(index, misere, true);
	}

	pub fn insert_joker(&mut self, index: usize) {
		self.list_jokers |= 1 << index;
	}

	pub fn has_joker(&self, index: usize) -> bool {
		(self.list_jokers >> index) & 1 == 1
	}

	pub fn has(&self, pt: Playtype, misere: bool) -> bool {
		self.has_id(pt.get_id(), misere)
	}

	pub fn has_id(&self, id: usize, misere: bool) -> bool {
		if misere {
			(self.list_misere >> id) & 1 == 1
		} else {
			(self.list >> id) & 1 == 1
		}
	}

	/// If one of pt1 or pt2 is in the set, insert both
	pub fn link(&mut self, pt1: Playtype, pt2: Playtype, misere: bool) {
		let has = self.has(pt1, misere) || self.has(pt2, misere);

		if has {
			self.insert(pt1, misere);
			self.insert(pt2, misere);
		}
	}

	pub fn link_misere(&mut self) {
		self.list_misere |= self.list;
		self.list |= self.list_misere;
	}

	pub fn clear(&mut self) {
		self.list = 0;
		self.list_misere = 0;
		self.list_jokers = 0;
	}
}
