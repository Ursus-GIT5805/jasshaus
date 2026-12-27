use crate::*;

#[derive(Tsify)]
#[tsify(into_wasm_abi, from_wasm_abi)]
#[derive(Clone, Copy, PartialEq, Eq, std::fmt::Debug, Default, Serialize, Deserialize)]
pub enum MarriageState {
	#[default]
	None,
	PlayedOne(usize),
	PlayedBoth(usize),
}
