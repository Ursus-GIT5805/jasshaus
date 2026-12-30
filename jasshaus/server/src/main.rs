use game_server::*;
use jasshaus_game::server::JassRoom;

#[tokio::main]
async fn main() {
	Server::new("0.0.0.0:7999", "jasshaus")
		.unix_socket("/tmp/jasshaus_sock")
		.build::<JassRoom>()
		.await;
}
