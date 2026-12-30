use crate::*;

#[tsify_next::declare]
pub type TeamID = usize;

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(Clone, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct Team {
	pub points: i32,
}
