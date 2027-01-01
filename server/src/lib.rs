use socket_message::{ClientData, SocketMessage};
use std::marker::Send;
use std::{future::Future, pin::Pin, sync::Arc};
use tokio::sync::Mutex;
use tokio::time::Duration;

use tokio::net::{UnixListener, UnixStream};

use axum::{
	extract::ws::{Message, WebSocket, WebSocketUpgrade},
	extract::Path,
	http::{Response, StatusCode},
	routing::{get, post},
	Router,
};

use tower_http::cors;

use futures::StreamExt;

#[macro_use]
mod log;

pub mod room;
pub mod socket_message;

use room::*;

type RoomHandlerRef<G> = Arc<Mutex<RoomManager<G>>>;

/// How long an empty room stays open
const REJOIN_DURATION: Duration = Duration::from_secs(30);

/// Answer a single request of the admin tool
async fn handle_unix_request<G: ServerRoom>(
	socket: UnixStream,
	rooms: RoomHandlerRef<G>,
) -> Result<(), Box<dyn std::error::Error>> {
	let mut data = vec![];
	socket.readable().await?;
	socket.try_read_buf(&mut data)?;

	let cmd: ServerRequest = bincode::deserialize(&data)?;
	let answer = rooms.lock().await.process_request(cmd).await;
	let msg = bincode::serialize(&answer)?;

	socket.writable().await?;
	socket.try_write(&msg)?;
	Ok(())
}

async fn handle_ws_connection<G: ServerRoom>(
	mut ws: WebSocket,
	id: String,
	rooms: RoomHandlerRef<G>,
) {
	let client = {
		let timeout = tokio::time::Duration::from_secs(2);

		let res = tokio::time::timeout(timeout, ws.recv()).await;

		let packet = res
			.expect("Connection timeout!")
			.expect("Connection closed!")
			.expect("Error on packet!");

		match packet {
			Message::Text(text) => {
				let msg: SocketMessage<G::Event> =
					serde_json::from_str(text.as_str()).expect("Error on handshake!");

				match msg {
					SocketMessage::Introduction(c) => c,
					_ => return,
				}
			}
			_ => return,
		}
	};

	let room_id = match u32::from_str_radix(&id, 16) {
		Ok(id) => id,
		Err(_) => return,
	};

	let room = {
		let handler = rooms.lock().await;

		match handler.get_room(&room_id) {
			Some(c) => c,
			None => {
				error!("Room {} is not available!", id);
				return;
			}
		}
	};

	handle_room(ws, client, room.clone()).await;

	// The client could come back, e.g. after reloading the website
	let has_ended = room.lock().await.has_ended();
	if !has_ended {
		tokio::time::sleep(REJOIN_DURATION).await;
	}

	let mut handler = rooms.lock().await;
	handler.maintain_room(&room_id).await;
}

async fn handle_room<G: ServerRoom>(ws: WebSocket, client: ClientData, room: RoomRef<G>) {
	let (ws_tx, mut ws_rx) = ws.split();

	if !client.spectate {
		Room::free_inactive_seats(&room).await;
	}
	let registered = room.lock().await.register(client, ws_tx).await;

	let connection = match registered {
		Ok(conn) => conn,
		Err(e) => {
			error!("Client rejected: {}", e);
			return;
		}
	};

	let Connection { conn, client_id } = connection;

	debug!("Client[{}] connected!", client_id);

	let on_stall = conn.lock().await.on_stall.clone();

	loop {
		let message_opt = tokio::select! {
			message_opt = ws_rx.next() => message_opt,
			_ = on_stall.notified() => None,
		};
		let Some(message) = message_opt else {
			break;
		};

		let message = match message {
			Ok(msg) => msg,
			Err(e) => {
				error!("{}", e);
				continue;
			}
		};

		match message {
			Message::Text(string) => {
				debug!("Client[{}]: {}", client_id, string);
				conn.lock().await.last_response = tokio::time::Instant::now();

				let msg = match serde_json::from_str(string.as_str()) {
					Ok(msg) => msg,
					Err(_) => {
						error!("Could not parse message!");
						continue;
					}
				};
				room.lock().await.handle_input(msg, client_id).await;
			}
			Message::Close(_) => {
				debug!("Client[{}] connection closed!", client_id);
				break;
			}
			_ => {}
		}
	}

	room.lock().await.unregister(client_id).await;
	debug!("Client[{}] disconnected!", client_id);
}

pub struct Server<'a> {
	addr: &'a str,
	name: &'a str,

	socket_file: Option<Box<std::path::Path>>,
}

impl<'a> Server<'a> {
	pub fn new(addr: &'a str, name: &'a str) -> Self {
		Self {
			addr,
			name,

			socket_file: None,
		}
	}

	pub fn unix_socket(mut self, path: &'static str) -> Self {
		let path = std::path::Path::new(path);
		self.socket_file = Some(Box::from(path));
		self
	}

	pub async fn build<G: ServerRoom>(self) {
		let mut rooms = RoomManager::<G>::new();

		if cfg!(debug_assertions) {
			let setting = RoomSetting {
				public: true,
				password: None,
				allow_spectators: G::ALLOW_SPECTATORS,
			};
			rooms
				.create_room(G::Setting::default(), setting)
				.expect("Could not create the default room!");
		}

		let roomsref = Arc::from(Mutex::from(rooms));

		let post_binding = roomsref.clone();
		let rooms_binding = roomsref.clone();
		let ws_binding = roomsref.clone();

		let mut app = Router::new()
			.route(
				"/rooms",
				post(|req: String| async move {
					let mut rooms = post_binding.lock().await;

					let game_setting: G::Setting = match serde_json::from_str(req.as_str()) {
						Ok(msg) => msg,
						Err(_) => {
							return Response::builder()
								.status(StatusCode::FORBIDDEN)
								.body(String::from("Invalid game settings"))
								.unwrap()
						}
					};

					let room_setting = RoomSetting {
						public: true,
						password: None,
						allow_spectators: G::ALLOW_SPECTATORS,
					};

					let res = rooms.create_room(game_setting, room_setting);

					match res {
						Ok((id, _)) => {
							let encode = format!("{:08X}", id);

							Response::builder()
								.status(StatusCode::OK)
								.body(encode)
								.unwrap()
						}
						Err(reason) => Response::builder()
							.status(StatusCode::FORBIDDEN)
							.body(reason)
							.unwrap(),
					}
				}),
			)
			.route(
				"/rooms",
				get(|_: String| async move {
					let index = {
						let handler = rooms_binding.lock().await;
						handler.index_rooms().await
					};

					let body = serde_json::to_string(&index).unwrap();

					Response::builder()
						.status(StatusCode::OK)
						.body(body)
						.unwrap()
				}),
			)
			.route(
				"/ws/{room_id}",
				get(
					|ws: WebSocketUpgrade, Path(room_id): Path<String>| async move {
						ws.on_upgrade(|ws: WebSocket| async move {
							handle_ws_connection(ws, room_id, ws_binding).await;
						})
					},
				),
			);

		// Allow CORS for debugging
		if cfg!(debug_assertions) {
			let cors = cors::CorsLayer::new()
				.allow_origin(cors::Any)
				.allow_methods(cors::Any)
				.allow_headers(cors::Any);

			app = app.layer(cors);
		}

		// ===== Tasks =====

		let rooms = roomsref.clone();
		let maintenance = async move {
			let duration = tokio::time::Duration::from_secs(3600);

			loop {
				tokio::time::sleep(duration).await;
				debug!("Room maintenance...");
				rooms.lock().await.maintain().await;
			}
		};

		let server = async move {
			let listener = tokio::net::TcpListener::bind(self.addr).await.unwrap();
			axum::serve(listener, app)
				.await
				.expect("Could not start server!");
		};

		let mut tasks: Vec<Pin<Box<dyn Future<Output = ()> + Send>>> =
			vec![Box::pin(maintenance), Box::pin(server)];

		if let Some(path) = self.socket_file {
			let rooms = roomsref.clone();
			let unix_socket = async move {
				let listener = match UnixListener::bind(&path) {
					Ok(l) => l,
					Err(_) => {
						std::fs::remove_file(&path).expect("Could not remove socket!");
						UnixListener::bind(&path).expect("Could not bind to socket!")
					}
				};

				while let Ok((socket, _addr)) = listener.accept().await {
					let roomsref = rooms.clone();
					tokio::spawn(async move {
						if let Err(e) = handle_unix_request(socket, roomsref).await {
							error!("Unix socket error: {}", e);
						}
					});
				}
			};

			tasks.push(Box::pin(unix_socket));
		}

		println!("Started server {} at {}", self.name, self.addr);

		futures::future::join_all(tasks).await;
	}
}
