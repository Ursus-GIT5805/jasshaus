use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, std::fmt::Debug, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ClientData {
	pub name: String,

	/// The client only wants to watch, even if there's a free seat
	#[serde(default)]
	pub spectate: bool,
}

impl ClientData {
	pub fn is_legal(&self) -> bool {
		!self.name.is_empty()
	}
}

#[derive(Clone, PartialEq, std::fmt::Debug, Serialize, Deserialize)]
pub enum RTCSignal {
	Offer,
	Answer,
	ICECandidate,
}

#[derive(Clone, PartialEq, std::fmt::Debug, Serialize, Deserialize)]
#[non_exhaustive]
pub enum VotingType {
	Kick(usize),
	StartGame,
	Teaming,
	Revanche,
}

impl VotingType {
	/// Must match the options in voting.ts
	pub fn num_options(&self) -> usize {
		match self {
			VotingType::Revanche => 2,
			_ => 0, // not implemented yet
		}
	}
}

#[derive(Clone, PartialEq, std::fmt::Debug, Serialize, Deserialize)]
#[non_exhaustive]
pub enum SocketMessage<T> {
	Event(T), // Contains a Game Event

	Vote(usize, usize),
	NewVote(VotingType),
	CurrentVote(VotingType, Vec<(usize, usize)>),
	QuitVote,

	RtcStart(usize),
	RtcSignaling(String, RTCSignal, usize),

	Introduction(ClientData),

	ClientJoined(ClientData, usize, Option<usize>),
	ClientDisconnected(usize),
	JoinedClients(Vec<(ClientData, usize, Option<usize>)>),

	PlayerID(usize, Option<usize>, usize),
	ChatMessage(String, usize),

	PlayerOrder(Vec<(usize, usize)>),

	StartMating,
	Mate(usize),

	Ping,
	Pong,
}
