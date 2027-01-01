import { ClientSetting } from "./clientsetting.js";
import { Client, PeerHandler } from "./comm.js";
import { OptPlayerID, ClientID, ClientData } from "./wshandler.js";

export class CommClientData {
	muted: boolean = false;
	constructor() { }
}

export enum MessageType {
	System = "msg_system",
	Info = "msg_info",
	Error = "msg_error",
	Normal = "msg_normal",
}

export class CommHandler extends PeerHandler<CommClientData> {
	setting: ClientSetting;
	chat: undefined | HTMLElement = undefined;

	constructor(setting: ClientSetting) {
		super();

		this.setting = setting;
	}

	set(id: ClientID, name: string, player_id: OptPlayerID) {
		let client = new Client<CommClientData>(name, player_id);
		client.data = new CommClientData();
		this.clients.set(id, client);
	}

	displayClientName(client_id: ClientID) {
		let client = this.clients.get(client_id);
		if (!client) return;

		let pid = client.player_id;
		let name = client.name;
		let shortname = client.getShortName();

		document.querySelectorAll('*[text="clientName' + client_id + '"]').forEach((el) => {
			el.textContent = name;
		});
		document.querySelectorAll('*[text="player' + pid + '"]').forEach((el) => {
			el.textContent = name;
		});

		document.querySelectorAll('*[text="short_clientName' + client_id + '"]').forEach((el) => {
			el.textContent = shortname;
		});
		document.querySelectorAll('*[text="short_player' + pid + '"]').forEach((el) => {
			el.textContent = shortname;
		});
	}

	displaySpectators() {
		let spectators = super.num_spectators();
		let spectator_string = spectators > 0 ? String(spectators) : "";
		document.querySelectorAll('*[text="num_spectators"]').forEach((el) => {
			el.textContent = spectator_string;
		});
	}

	initChat(onMessageCallback: (msg: string) => void) {
		let chat = document.createElement("div");
		chat.id = "chatWindow";
		chat.innerHTML = `
			<div id="chatClose">Close</div>
			<div id="chat">
				<input id="chatInput" placeholder="Input"/>
				<div id="chatHistory"></div>
			</div>
			<div id="playerSettings"></div>
		`;

		let input = chat.querySelector("#chatInput") as HTMLInputElement;

		window.addEventListener("keydown", (e) => {
			if (getComputedStyle(chat).display === "none") {
				if (e.key === "t" || e.keyCode === 84) this.toggleChat(); // on 't', open chat
			} else {
				if (e.key === "Escape" || e.keyCode === 27)
					this.toggleChat(); // on 'escape', close chat
				else input.focus();
			}
		});

		chat.querySelector("#chatClose")?.addEventListener("click", (_) => this.toggleChat());

		input.addEventListener("keydown", (e) => {
			// If enter is pressed
			if (e.key === "Enter" || e.keyCode === 13) {
				if (e.ctrlKey) return;
				let text = input.value;

				if (typeof text === "string") {
					if (text.length > 0) onMessageCallback(text);
				}
				input.value = "";
			}
		});

		this.chat = chat;
		document.body.appendChild(this.chat);

		this.chatMessage(MessageType.System, "This is the chat. Be respectful!");
	}

	// ---

	chatMessage(type: MessageType, msg: HTMLElement | string) {
		let div: HTMLElement;

		if (typeof msg === "string") {
			div = document.createElement("div");
			div.classList.add(type);
			div.textContent = msg;
		} else {
			div = msg;
		}

		if (this.chat) {
			let history = document.getElementById("chatHistory");
			if (history) {
				history.appendChild(div);
				history.scrollTop = history.scrollHeight;
			}
		}
	}

	toggleChat() {
		if (this.chat === undefined) return;

		let visible = getComputedStyle(this.chat).display !== "none";
		let style = ["flex", "none"][+visible];
		this.chat.style.display = style;
	}

	// ---

	addAudio(client_id: ClientID) {
		let client = this.clients.get(client_id);
		let rtc = client?.rtc;

		if (!this.chat || !rtc) return;

		let audio = document.createElement("audio");
		audio.srcObject = rtc.stream;
		audio.autoplay = true;
		audio.muted = client?.data?.muted ?? false;
		audio.volume = 0.5;

		let vol = document.createElement("input") as HTMLInputElement;
		vol.type = "range";
		vol.min = "0";
		vol.max = "100";
		vol.value = "50";
		vol.addEventListener("change", (_) => (audio.volume = parseFloat(vol.value) / 100));

		let clientSettings = this.chat.querySelector("#clientSettings" + client_id);
		if (clientSettings) {
			clientSettings.appendChild(vol);
			clientSettings.appendChild(audio);
		}
	}

	createChatbutton() {
		let img = document.createElement("img");
		img.src = "img/chat.svg";
		img.classList.add("ActionButton");
		img.addEventListener("click", () => this.toggleChat());
		return img;
	}

	createMicbutton() {
		let ele = document.createElement("img");
		ele.src = "img/mic.svg";
		ele.classList.add("ActionButton", "Active");
		ele.addEventListener("click", () => {
			ele.classList.toggle("Active");
			let active: boolean = ele.classList.contains("Active");
			if (this.rtc) this.rtc.stream.getAudioTracks()[0].enabled = active;
		});

		return ele;
	}

	// ---

	oninit(client: ClientID, plr: OptPlayerID) {
		this.own_id = client;
		this.set(client, this.setting.name, plr);
	}

	onclient(data: ClientData, client_id: ClientID, player_id: OptPlayerID) {
		super.onclient(data, client_id, player_id);

		if (this.chat) {
			let entry = document.createElement("div");
			entry.classList.add("playerSettingsEntry");
			entry.id = `clientSettings${client_id}`;

			let h1 = document.createElement("h1");
			h1.setAttribute("text", `clientSettings${client_id}`);
			h1.textContent = data.name;
			entry.appendChild(h1);

			let mutediv = document.createElement("div");
			let a = document.createElement("a");
			a.textContent = "Muted: ";
			mutediv.appendChild(a);

			let box = document.createElement("input") as HTMLInputElement;
			box.type = "checkbox";

			box.addEventListener("change", (_) => {
				let client = this.clients.get(client_id);
				if (client === undefined) return;

				let mute = box.checked;
				if (client.data) client.data.muted = mute;

				// It only exists if the voice chat is connected
				let audio = entry.querySelector("audio");
				if (audio) audio.muted = mute;

				let mut = ["unmuted", "muted"][+mute];
				let msg = `You have ${mut} ${client.name}`;

				this.chatMessage(MessageType.System, msg);
			});

			if (this.setting.mute_players) {
				let client = this.clients.get(client_id);
				if (client?.data) client.data.muted = true;
				box.checked = true;
			}
			mutediv.appendChild(box);
			entry.appendChild(mutediv);

			this.chat.querySelector("#playerSettings")?.appendChild(entry);

			let suffix = player_id === undefined ? " (spectator) " : " "

			this.chatMessage(MessageType.System, `${data.name}${suffix}joined the room`);
		}

		this.displayClientName(client_id);
		this.displaySpectators();
	}

	onclientleave(client_id: ClientID) {
		let name = this.clients.get(client_id)?.name;
		if (name) this.chatMessage(MessageType.System, `${name} left the room`);

		super.onclientleave(client_id);
		if (this.chat) {
			this.chat.querySelector("#clientSettings" + client_id)?.remove();
		}
		this.displaySpectators();
	}

	onchatmessage(msg: string, client_id: ClientID) {
		let client = this.clients.get(client_id);
		if (client === undefined) return;

		let name = client.name || "???";
		let role = client.player_id === undefined ? " (spectator)" : "";
		let text = `[${name}${role}]: ${msg}`;

		this.chatMessage(MessageType.Normal, text);
	}

	async rtc_onoffer(
		client_id: ClientID,
		offer: RTCSessionDescription,
	): Promise<undefined | RTCSessionDescription> {
		let answer = await super.rtc_onoffer(client_id, offer);
		if (answer === undefined) return undefined;

		this.addAudio(client_id);
		return answer;
	}

	async rtc_onanswer(client_id: ClientID, answer: RTCSessionDescription) {
		await super.rtc_onanswer(client_id, answer);
		this.addAudio(client_id);
	}
}
