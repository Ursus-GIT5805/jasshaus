use async_trait::async_trait;
use axum::extract::ws::{Message, WebSocket};
use futures::stream::SplitSink;
use futures::SinkExt;
use serde::Serialize;

use std::collections::HashMap;
use std::ops::{Deref, DerefMut};
use tokio::time::{timeout, Duration, Instant};

use crate::socket_message::*;

use std::sync::Arc;
use tokio::sync::{Mutex, Notify};

pub type ClientID = usize;
pub type WsWriter = SplitSink<WebSocket, Message>;
pub type ConnectionRef = Arc<Mutex<Connection>>;

pub const MAX_CLIENTS: usize = 64;

/// How long sending a message may take before the client gets disconnected
const SEND_DURATION: Duration = Duration::from_secs(3);

/// How long a client counts as active after its last message
const ACTIVE_DURATION: Duration = Duration::from_secs(2);

pub struct Connection {
	pub ws: WsWriter,
	pub last_response: Instant,

	/// Nothing is sent anymore, since the client already missed a message
	is_stalled: bool,
	/// Notified once the connection stalls
	pub on_stall: Arc<Notify>,
}

impl Connection {
	pub fn new(ws_tx: WsWriter) -> Self {
		Self {
			ws: ws_tx,
			last_response: Instant::now(),

			is_stalled: false,
			on_stall: Arc::default(),
		}
	}

	fn stall(&mut self) {
		error!("Connection stalled!");
		self.is_stalled = true;
		self.on_stall.notify_one();
	}
}

#[async_trait]
trait ClientConnection {
	async fn send(&mut self, data: Message);
	async fn close(&mut self);
	async fn last_response(&self) -> Instant;
}

#[async_trait]
impl ClientConnection for ConnectionRef {
	async fn send(&mut self, data: Message) {
		let mut conn = self.lock().await;
		if conn.is_stalled {
			return;
		}

		let result = timeout(SEND_DURATION, conn.ws.send(data)).await;
		match result {
			Ok(Ok(_)) => {}
			Ok(Err(e)) => {
				error!("Error sending data socket: {}", e)
			}
			Err(_) => conn.stall(),
		}
	}

	async fn close(&mut self) {
		let mut conn = self.lock().await;
		if conn.is_stalled {
			return;
		}

		let result = timeout(SEND_DURATION, conn.ws.close()).await;
		match result {
			Ok(Ok(_)) => {}
			Ok(Err(e)) => {
				error!("Could not close socket: {}", e)
			}
			Err(_) => conn.stall(),
		}
	}

	async fn last_response(&self) -> Instant {
		self.lock().await.last_response
	}
}

pub struct Client {
	pub data: ClientData,

	pub player_id: Option<usize>,
	pub vote: Option<usize>,

	connection: Box<dyn ClientConnection + Send>,
}

impl Client {
	pub fn new(data: ClientData, player_id: Option<usize>, conn: ConnectionRef) -> Self {
		Client {
			data,

			player_id,
			vote: None,

			connection: Box::new(conn),
		}
	}

	pub fn is_spectating(&self) -> bool {
		self.player_id.is_none()
	}

	pub fn can_vote(&self) -> bool {
		self.vote.is_none()
	}

	pub fn has_voted(&self) -> bool {
		self.vote.is_some()
	}

	pub async fn send_msg(&mut self, data: Message) {
		self.connection.send(data).await;
	}

	pub async fn send<T: Serialize>(&mut self, data: T) {
		let jsonstr = serde_json::to_string(&data).unwrap();
		let msg = Message::Text(jsonstr.into());

		self.send_msg(msg).await;
	}

	/// Returns true if the client has recently sent something
	pub async fn is_active(&mut self) -> bool {
		let last = self.connection.last_response().await;
		last.elapsed() < ACTIVE_DURATION
	}

	pub async fn close(&mut self) {
		self.connection.close().await;
	}
}

#[derive(Default)]
pub struct ClientHandler {
	client_next: usize,
	pub clients: HashMap<usize, Client>,
}

impl ClientHandler {
	pub fn register(
		&mut self,
		client: ClientData,
		plr_id: Option<usize>,
		ws_tx: WsWriter,
	) -> Option<(ConnectionRef, ClientID)> {
		if self.clients.len() >= MAX_CLIENTS {
			return None;
		}

		let id = self.client_next;
		self.client_next += 1;

		let conn = Arc::from(Mutex::from(Connection::new(ws_tx)));
		let client = Client::new(client, plr_id, conn.clone());

		self.clients.insert(id, client);

		Some((conn, id))
	}

	/// Returns the player ID of the client, or nothing if it's spectating
	pub fn get_player_id(&self, client_id: ClientID) -> Option<usize> {
		self.clients.get(&client_id)?.player_id
	}

	/// Returns the number of clients that aren't spectating
	pub fn num_players(&self) -> usize {
		self.clients.values().filter(|c| !c.is_spectating()).count()
	}

	// General Sending

	pub async fn send_to<T>(&mut self, client_id: usize, data: T)
	where
		T: Serialize + Clone,
	{
		if let Some(client) = self.clients.get_mut(&client_id) {
			client.send(data).await;
		}
	}

	pub async fn send_to_all_except<T>(&mut self, client_id: usize, data: T)
	where
		T: Serialize + Clone,
	{
		let jsonstr = serde_json::to_string(&data).unwrap();
		let msg = Message::Text(jsonstr.into());

		let futures = self
			.clients
			.iter_mut()
			.filter(|(&id, _)| id != client_id)
			.map(|(_, client)| client.send_msg(msg.clone()));

		futures::future::join_all(futures).await;
	}

	pub async fn send_to_all<T>(&mut self, data: T)
	where
		T: Serialize + Clone,
	{
		let jsonstr = serde_json::to_string(&data).unwrap();
		let msg = Message::Text(jsonstr.into());

		let futures = self
			.clients
			.iter_mut()
			.map(|(_, client)| client.send_msg(msg.clone()));

		futures::future::join_all(futures).await;
	}

	// Event Sending

	/// Send an event to everyone
	pub async fn ev_send_to_all<T>(&mut self, data: T)
	where
		T: Serialize + Clone,
	{
		self.send_to_all(SocketMessage::<T>::Event(data)).await;
	}

	/// Send an event to only one player (not client)
	pub async fn ev_send_to<T>(&mut self, plr_id: usize, data: T)
	where
		T: Serialize + Clone,
	{
		let ev = SocketMessage::<T>::Event(data);
		for (_, client) in self.clients.iter_mut() {
			if Some(plr_id) == client.player_id {
				client.send(ev).await;
				break;
			}
		}
	}

	/// Send an event to all players, except the one with the given plr_id
	pub async fn ev_send_to_all_except<T>(&mut self, plr_id: usize, data: T)
	where
		T: Serialize + Clone,
	{
		let ev = SocketMessage::<T>::Event(data);
		let jsonstr = serde_json::to_string(&ev).unwrap();
		let msg = Message::Text(jsonstr.into());

		let futures = self
			.clients
			.iter_mut()
			.filter(|(_, client)| client.player_id != Some(plr_id))
			.map(|(_, client)| client.send_msg(msg.clone()));

		futures::future::join_all(futures).await;
	}
}

impl Deref for ClientHandler {
	type Target = HashMap<usize, Client>;

	fn deref(&self) -> &Self::Target {
		&self.clients
	}
}

impl DerefMut for ClientHandler {
	fn deref_mut(&mut self) -> &mut Self::Target {
		&mut self.clients
	}
}
