import { ClientData, ClientID, OptPlayerID, PlayerID } from "./wshandler.js";

/// Handles the players in a "circle" around the screen
export class CirclePlayer {
	curplr: undefined | PlayerID = undefined;
	players = new Map<ClientID, PlayerID>();
	click_callback?: (plr: PlayerID) => void;

	setMessage(msg: string | HTMLElement, plr_id: PlayerID, delay: number = 6000) {
		if (typeof msg === "string") {
			let ele = document.createElement("span");
			ele.textContent = msg;
			msg = ele;
		}

		let div = document.createElement("div");
		div.classList.add("PlayerMSG");
		div.append(msg);
		div.addEventListener("click", () => div.remove());

		if (delay > 0) setTimeout(() => div.remove(), delay);

		// The own player has no wrapper, so the message is displayed above the hand
		const parent = document.getElementById(`wrapper_player${plr_id}`) ?? document.body;
		parent.append(div);
	}

	setCurrent(plr: undefined | PlayerID) {
		if (this.curplr !== undefined) {
			document.getElementById(`player${this.curplr}`)?.classList.remove("Current");
		}

		if (plr !== undefined) {
			document.getElementById(`player${plr}`)?.classList.add("Current");
		}
		this.curplr = plr;
	}

	toggleClass(st: string, plr: PlayerID, state?: boolean) {
		let el = document.getElementById(`player${plr}`);
		if (el) {
			if (state !== undefined) {
				el.classList.toggle(st, state);
			} else {
				el.classList.toggle(st);
			}
		}
	}

	addEle(ele: HTMLElement, plr: PlayerID) {
		document.getElementById(`wrapper_player${plr}`)?.appendChild(ele);
	}

	// ---

	/// Spectators see everyone, so the first player sits at the bottom
	oninit(client_id: ClientID, player_id: OptPlayerID, num_players: number) {
		let pdown = document.createElement("div");
		pdown.setAttribute("id", "pdown");
		let pright = document.createElement("div");
		pright.setAttribute("id", "pright");
		let pup = document.createElement("div");
		pup.setAttribute("id", "pup");
		let pleft = document.createElement("div");
		pleft.setAttribute("id", "pleft");

		document.body.appendChild(pdown);
		document.body.appendChild(pright);
		document.body.appendChild(pup);
		document.body.appendChild(pleft);

		let shift = player_id ?? 0;
		let start = player_id === undefined ? 0 : 1;
		for (let i = start; i < num_players; ++i) {
			let id = (shift + i) % num_players;

			let container = document.createElement("div");
			container.classList.add("PlayerContainer");
			container.setAttribute("id", `wrapper_player${id}`);

			let name = document.createElement("div");
			name.setAttribute("id", `player${id}`);
			name.setAttribute("text", `player${id}`);
			name.classList.add("Player");
			name.addEventListener("click", () => this.click_callback?.(id));

			let indicators = document.createElement("div");
			indicators.classList.add("IndicatorRow");

			container.appendChild(name);
			container.appendChild(indicators);

			if (i === 0) pdown.appendChild(container);
			else if (i < num_players / 3) pright.appendChild(container);
			else if (i < (num_players / 3) * 2) pup.appendChild(container);
			else if (i < num_players) pleft.appendChild(container);
		}

		if (player_id !== undefined) this.players.set(client_id, player_id);
	}

	onclient(data: ClientData, client_id: ClientID, player_id: PlayerID) {
		this.players.set(client_id, player_id);

		let el = document.getElementById(`player${player_id}`);
		if (el) el.textContent = data.name;

		let choices = ["Hi", "Greetings", "Hello there", "Hello"];
		let index = Math.floor(Math.random() * choices.length);
		let greet = choices[index];

		this.setMessage(greet, player_id);
	}
	onclientleave(client_id: ClientID) {
		let plr = this.players.get(client_id);
		if (plr === undefined) return;

		this.players.delete(client_id);
		let el = document.getElementById(`player${plr}`);
		if (el) el.textContent = "";
	}

	onchatmessage(msg: string, client_id: ClientID) {
		let plr = this.players.get(client_id);
		if (plr !== undefined) this.setMessage(msg, plr);
	}
}
