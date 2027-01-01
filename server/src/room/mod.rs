pub mod client;

use rand::prelude::SliceRandom;

#[cfg(not(debug_assertions))]
use rand::prelude::Rng;

use std::{ops::Deref, sync::Arc};
use tokio::sync::Mutex;
use tokio::time::Duration;

use async_trait::async_trait;
use std::collections::HashMap;

use crate::socket_message::{SocketMessage::*, *};
use client::*;
use serde::{de::DeserializeOwned, *};

/// How long the clients have time to answer a ping
const PING_DURATION: Duration = Duration::from_secs(1);

#[async_trait]
pub trait ServerRoom:
	TryFrom<<Self as ServerRoom>::Setting, Error = <Self as ServerRoom>::SettingErr> + Send + 'static
{
	type Setting: Default + DeserializeOwned + Send + 'static;
	type SettingErr: std::error::Error;

	type Event: Clone + Serialize + DeserializeOwned + Send + 'static;
	type Err: std::error::Error;

	const ALLOW_SPECTATORS: bool = false;

	async fn start(&mut self, clients: &mut ClientHandler) -> Result<(), Self::Err>;

	async fn on_enter(&mut self, _clients: &mut ClientHandler, _client_id: ClientID) {}
	async fn on_leave(&mut self, _clients: &mut ClientHandler, _client_id: ClientID) {}

	async fn on_event(
		&mut self,
		clients: &mut ClientHandler,
		event: Self::Event,
		plr_id: usize,
	) -> Result<(), Self::Err>;

	fn get_player_bound(&self) -> (usize, usize);
	fn is_over(&self) -> bool;
}

#[derive(Clone, PartialEq, Eq)]
pub enum RoomState {
	Entering,
	Teaming,
	Playing,
	Ending,
}

pub struct RoomSetting {
	pub public: bool,
	pub password: Option<String>,
	pub allow_spectators: bool,
}

pub struct Room<G: ServerRoom> {
	clients: ClientHandler,

	pub setting: RoomSetting,
	game: G,
	state: RoomState,

	vote: Option<VotingType>,
}

pub type RoomRef<G> = Arc<Mutex<Room<G>>>;

pub struct Connection {
	pub conn: ConnectionRef,
	pub client_id: ClientID,
}

#[derive(thiserror::Error, Debug)]
pub enum ConnectionError {
	#[error("Room is full")]
	RoomFull,

	#[error("Given client data is invalid")]
	InvalidClientData,
}

impl<G: ServerRoom> Room<G> {
	pub fn try_new(game_setting: G::Setting, setting: RoomSetting) -> Result<Self, G::SettingErr> {
		let game = G::try_from(game_setting)?;

		let res = Room {
			clients: ClientHandler::default(),

			game,
			setting,
			state: RoomState::Entering,

			vote: None,
		};

		Ok(res)
	}

	pub async fn cleanup(&mut self) {
		let futures = self.clients.iter_mut().map(|(_, client)| client.close());

		futures::future::join_all(futures).await;
		self.clients.clear();
	}

	/// If all seats are taken, remove the clients which don't respond anymore.
	/// The room isn't locked while waiting for the responses.
	pub async fn free_inactive_seats(room: &RoomRef<G>) {
		{
			let mut lock = room.lock().await;
			if lock.get_unused_player_id().is_some() {
				return;
			}
			let ping = SocketMessage::<G::Event>::Ping;
			lock.clients.send_to_all(ping).await;
		}

		tokio::time::sleep(PING_DURATION).await;

		let mut lock = room.lock().await;
		let mut inactive_ids: Vec<ClientID> = vec![];

		for (id, client) in lock.clients.iter_mut() {
			if !client.is_active().await {
				inactive_ids.push(*id);
			}
		}

		for id in inactive_ids {
			debug!("Unregister {} due to inactivity.", id);
			lock.unregister(id).await;
		}
	}

	/// Returns a player ID, if one exists
	fn get_unused_player_id(&self) -> Option<usize> {
		let (_, num_players) = self.game.get_player_bound();

		let mut mex = vec![true; num_players];
		for (_, client) in self.clients.iter() {
			match client.player_id {
				Some(plr_id) => mex[plr_id] = false,
				None => {}
			}
		}
		mex.into_iter().position(|r| r)
	}

	/// Register a new client given the SplitSink
	pub async fn register(
		&mut self,
		client: ClientData,
		ws_tx: WsWriter,
	) -> Result<Connection, ConnectionError> {
		if !client.is_legal() {
			return Err(ConnectionError::InvalidClientData);
		}

		let plr_opt = if client.spectate {
			None
		} else {
			self.get_unused_player_id()
		};

		if !self.setting.allow_spectators && plr_opt.is_none() {
			return Err(ConnectionError::RoomFull);
		}

		let joined_clients = self
			.clients
			.iter()
			.map(|(i, client)| (client.data.clone(), *i, client.player_id))
			.collect();

		let (conn, client_id) = match self.clients.register(client.clone(), plr_opt, ws_tx) {
			Some(data) => data,
			None => return Err(ConnectionError::RoomFull),
		};

		let (_, num_players) = self.game.get_player_bound();

		self.clients
			.send_to(
				client_id,
				PlayerID::<G::Event>(client_id, plr_opt, num_players),
			)
			.await;
		self.clients
			.send_to_all_except(
				client_id,
				ClientJoined::<G::Event>(client, client_id, plr_opt),
			)
			.await;

		self.clients
			.send_to(client_id, JoinedClients::<G::Event>(joined_clients))
			.await;

		if let Some(vote) = self.vote.clone() {
			let votes = self
				.clients
				.iter()
				.filter(|(_, c)| c.vote.is_some())
				.map(|(i, c)| (c.vote.unwrap(), *i))
				.collect();
			self.clients
				.send_to(client_id, CurrentVote::<G::Event>(vote, votes))
				.await;
		}

		self.game.on_enter(&mut self.clients, client_id).await;

		if self.state == RoomState::Entering {
			let (_, up) = self.game.get_player_bound();
			let num_players = self.clients.num_players();

			if num_players == up {
				self.quit_vote().await;
				let _ = self.game.start(&mut self.clients).await;
				self.state = RoomState::Playing;
			}
		}

		let connection = Connection { conn, client_id };

		Ok(connection)
	}

	/// Unregister the client with the given id (does nothing if it's already unregistered)
	pub async fn unregister(&mut self, client_id: usize) {
		let mut client = match self.clients.remove(&client_id) {
			Some(c) => c,
			None => return,
		};

		client.close().await;

		match client.player_id {
			Some(plr_id) => self.game.on_leave(&mut self.clients, plr_id).await,
			None => {}
		}

		self.clients
			.send_to_all(ClientDisconnected::<G::Event>(client_id))
			.await;

		if self.vote.is_some() && !self.clients.is_empty() {
			self.evaluate_vote().await;
		}
	}

	/// Start a new vote
	async fn start_vote(&mut self, vote: VotingType) {
		self.vote = Some(vote.clone());
		for (_, client) in self.clients.iter_mut() {
			client.vote = None;
		}
		self.clients.send_to_all(NewVote::<G::Event>(vote)).await;
	}

	/// Quit the current vote
	async fn quit_vote(&mut self) {
		if let Some(_) = self.vote {
			self.clients
				.send_to_all(SocketMessage::<G::Event>::QuitVote)
				.await;
		}
		self.vote = None;
	}

	/// Ends the current game
	async fn end_game(&mut self) {
		if self.state != RoomState::Ending {
			debug!("End game");
			self.start_vote(VotingType::Revanche).await;
			self.state = RoomState::Ending;
		}
	}

	async fn evaluate_vote(&mut self) {
		let vote = match &self.vote {
			Some(v) => v,
			None => return,
		};

		let num_votes = self.clients.values().filter(|c| c.has_voted()).count();

		if num_votes < self.clients.num_players() {
			return;
		}

		debug!("Evaluate: {:?}", vote);

		match vote {
			VotingType::Revanche => {
				let agree: usize = self
					.clients
					.iter()
					.filter(|(_, c)| c.vote == Some(0))
					.count();
				let decline: usize = self
					.clients
					.iter()
					.filter(|(_, c)| c.vote == Some(1))
					.count();

				if agree > decline {
					let _ = self.game.start(&mut self.clients).await;
					self.state = RoomState::Playing;
				} else {
					self.cleanup().await;
				}
			}
			VotingType::Teaming => self.handle_team_choosing().await,
			_ => todo!("Not implemented yet..."),
		}

		self.quit_vote().await;
	}

	async fn handle_vote(&mut self, vote: usize, client_id: usize) {
		let num_options = self.vote.as_ref().map_or(0, VotingType::num_options);
		if num_options <= vote {
			return;
		}

		match self.clients.get_mut(&client_id) {
			Some(client) => {
				if !client.can_vote() {
					return;
				}
				client.vote = Some(vote);
			}
			None => return,
		}

		self.clients
			.send_to_all_except(client_id, Vote::<G::Event>(vote, client_id))
			.await;

		self.evaluate_vote().await;
	}

	async fn handle_team_choosing(&mut self) {
		if self.state != RoomState::Teaming {
			return;
		}
		let (_, num_players) = self.game.get_player_bound();

		// TODO Correctly handle team choosing
		// TODO This is merely shuffling, actually handle the requests
		let players = {
			let mut rng = rand::thread_rng();
			let mut v: Vec<usize> = (0..num_players).collect();
			v.shuffle(&mut rng);
			v
		};

		let order = self
			.clients
			.iter()
			.map(|(i, _)| *i)
			.enumerate()
			.map(|(i, cid)| (cid, players[i]))
			.collect();

		self.clients
			.send_to_all(PlayerOrder::<G::Event>(order))
			.await;
		let _ = self.game.start(&mut self.clients).await;
	}

	pub fn is_full(&self) -> bool {
		if self.setting.allow_spectators {
			self.clients.len() == MAX_CLIENTS
		} else {
			self.clients.num_players() == self.game.get_player_bound().1
		}
	}

	/// Returns true if the game is over and no new one was started
	pub fn has_ended(&self) -> bool {
		self.state == RoomState::Ending
	}

	pub fn should_close(&self) -> bool {
		self.clients.num_players() == 0
	}

	async fn handle_event(&mut self, ev: G::Event, plr_id: usize) {
		if let Err(e) = self.game.on_event(&mut self.clients, ev, plr_id).await {
			error!("Player [{}] Event error: {}", plr_id, e);
			return;
		}

		if self.game.is_over() {
			self.end_game().await;
		}
	}

	pub async fn handle_input(&mut self, input: SocketMessage<G::Event>, client_id: usize) {
		let plr_id_opt = match self.clients.get(&client_id) {
			Some(client) => client.player_id,
			None => return,
		};

		// Everyone can chat
		match &input {
			ChatMessage(text, _) => {
				self.clients
					.send_to_all(ChatMessage::<G::Event>(text.clone(), client_id))
					.await;
			}
			_ => {}
		}

		let plr_id = match plr_id_opt {
			Some(id) => id,
			None => return, // Spectators can't do more
		};

		match input {
			Event(ev) => self.handle_event(ev, plr_id).await,
			RtcStart(_) => {
				self.clients
					.send_to_all_except(client_id, RtcStart::<G::Event>(client_id))
					.await
			}
			RtcSignaling(s, signal, recv) => {
				self.clients
					.send_to(recv, RtcSignaling::<G::Event>(s, signal, client_id))
					.await
			}
			Vote(opt, _) => self.handle_vote(opt, client_id).await,
			_ => {
				error!("Invalid header!");
			}
		}
	}
}

pub type RoomID = u32;

#[derive(Serialize, Deserialize, Debug)]
pub enum ServerRequest {
	CloseRoom(RoomID),

	ListRooms,
	CleanUnused,

	SaveToFile(String),
	LoadFromFile(String),
}

#[derive(Serialize, Deserialize)]
pub enum ServerAnswer {
	Successful,
	Unsuccessful,
	RoomList(Vec<RoomIndex>),
}

pub struct RoomManager<G: ServerRoom> {
	#[cfg(debug_assertions)]
	room_next: u32,

	rooms: HashMap<RoomID, RoomRef<G>>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct RoomIndex {
	pub players: Vec<String>,
	pub id: String,
	pub max_players: usize,
}

impl RoomIndex {
	fn new<G: ServerRoom>(id: String, item: &Room<G>) -> Self {
		let names: Vec<_> = item
			.clients
			.values()
			.filter(|client| !client.is_spectating())
			.map(|client| client.data.name.clone())
			.collect();

		Self {
			id,
			players: names,
			max_players: item.game.get_player_bound().1,
		}
	}
}

impl<G: ServerRoom> RoomManager<G> {
	pub fn new() -> Self {
		Self {
			#[cfg(debug_assertions)]
			room_next: 0u32,
			rooms: HashMap::new(),
		}
	}

	/// Create a room, or return the reason for the user why it's not possible
	pub fn create_room(
		&mut self,
		game_setting: G::Setting,
		setting: RoomSetting,
	) -> Result<(RoomID, RoomRef<G>), String> {
		let room = Room::<G>::try_new(game_setting, setting).map_err(|e| e.to_string())?;
		let roomref = Arc::from(Mutex::from(room));

		#[cfg(debug_assertions)]
		let id: RoomID = {
			let id = self.room_next;
			if self.rooms.contains_key(&id) {
				return Err(String::from("The room ID is already used"));
			}
			self.room_next += 1;
			id
		};

		#[cfg(not(debug_assertions))]
		let id: RoomID = {
			let mut rng = rand::thread_rng();
			let mut id = rng.gen();

			let mut attempt = 0;
			while self.rooms.contains_key(&id) {
				attempt += 1;
				id = rng.gen();

				if 100 <= attempt {
					return Err(String::from("No free room ID found"));
				}
			}

			id
		};

		self.rooms.insert(id.clone(), roomref.clone());

		debug!("Create room {}", id);
		Ok((id, roomref))
	}

	pub async fn maintain_room(&mut self, id: &RoomID) {
		let close = match self.rooms.get(id) {
			Some(room) => {
				let mut rlock = room.lock().await;
				if rlock.should_close() {
					rlock.cleanup().await;
					true
				} else {
					false
				}
			}
			None => false,
		};

		debug!("Close room {}", id);
		if close {
			self.rooms.remove(id);
		}
	}

	pub async fn maintain(&mut self) {
		let rooms_futures = self.rooms.iter().map(|(id, room)| async move {
			let mut rlock = room.lock().await;
			if rlock.should_close() {
				rlock.cleanup().await;
				Some(id.clone())
			} else {
				None
			}
		});

		let rooms = futures::future::join_all(rooms_futures).await;

		let to_close = rooms
			.into_iter()
			.filter(|c| c.is_some())
			.map(|c| c.unwrap());

		for id in to_close {
			self.rooms.remove(&id);
		}
	}

	pub async fn index_rooms(&self) -> Vec<RoomIndex> {
		let iter = self.rooms.iter().map(|(id, room)| async move {
			let rlock = room.lock().await;

			if !rlock.is_full() {
				let index = RoomIndex::new(format!("{:08X}", id), rlock.deref());
				Some(index)
			} else {
				None
			}
		});

		let results = futures::future::join_all(iter).await;
		let indices = results.into_iter().filter_map(|x| x).take(32).collect();

		indices
	}

	pub fn get_room(&self, id: &RoomID) -> Option<RoomRef<G>> {
		match self.rooms.get(id) {
			Some(c) => Some(c.clone()),
			None => None,
		}
	}

	pub async fn process_request(&mut self, req: ServerRequest) -> ServerAnswer {
		match req {
			ServerRequest::CloseRoom(room_id) => match self.rooms.remove(&room_id) {
				Some(room) => {
					let mut lock = room.lock().await;
					lock.cleanup().await;
					ServerAnswer::Successful
				}
				None => ServerAnswer::Unsuccessful,
			},
			ServerRequest::CleanUnused => {
				self.maintain().await;
				ServerAnswer::Successful
			}
			ServerRequest::ListRooms => {
				let futures = self.rooms.iter().map(|(id, room)| async move {
					let lock = room.lock().await;
					RoomIndex::new(format!("{:08X}", id), lock.deref())
				});

				let results = futures::future::join_all(futures).await;
				ServerAnswer::RoomList(results)
			}
			_ => todo!(),
		}
	}
}
