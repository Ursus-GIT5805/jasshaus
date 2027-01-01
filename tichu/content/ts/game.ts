import { Action, Event as GameEvent, GameClient } from "../pkg/tichu_game.js";
import { CommHandler, MessageType } from "./chat.js";
import { ClientSetting } from "./clientsetting.js";
import { UI } from "./interface.js";
import { IS_SPECTATING } from "./utility.js";
import { VoteHandler } from "./voting.js";
import { ClientData, ClientID, OptPlayerID, PlayerID, Wshandler } from "./wshandler.js";

/// How long the finished round stays visible in ms
const ROUND_END_DELAY = 2000;

/// Connects the server, the GameClient (rules and state) and the UI (display)
export class Main {
	wshandler: Wshandler;

	/// Created as soon as the server tells us which player we are
	client: undefined | GameClient = undefined;

	/// While frozen, the UI keeps displaying the finished round
	is_frozen: boolean = false;

	comm: CommHandler;
	vote: VoteHandler;

	setting: ClientSetting;
	ui: UI;

	/// Called once we have a seat, so never for spectators
	oninit_callback?: () => void;

	constructor(addr: string, setting: ClientSetting) {
		this.setting = setting;

		this.wshandler = new Wshandler(addr, setting, IS_SPECTATING);
		this.comm = new CommHandler(setting);
		this.vote = new VoteHandler(document.body, (idx) => this.wshandler.vote(idx));

		this.ui = new UI({
			act: (action) => this.act(action),
			onmessage: (msg, plr_id) => this.logMessage(msg, plr_id),
		});

		// Join Events
		this.wshandler.oninit = (c, p, n) => this.oninit(c, p, n);
		this.wshandler.onclient = (d, c, p) => this.onclient(d, c, p);
		this.wshandler.onclientleave = (c) => this.onclientleave(c);
		this.wshandler.onchatmessage = (msg, c) => this.onchatmessage(msg, c);
		this.wshandler.onevent = (ev) => this.onevent(ev);

		// RTC events
		this.wshandler.rtc_onstart = (cid) => this.comm.rtc_onstart(cid);
		this.wshandler.rtc_onoffer = (cid, offer) => this.comm.rtc_onoffer(cid, offer);
		this.wshandler.rtc_onanswer = (cid, answer) => this.comm.rtc_onanswer(cid, answer);
		this.wshandler.rtc_onicecandidate = (cid, ice) => this.comm.rtc_onicecandidate(cid, ice);

		// Vote events
		this.wshandler.onvote = (v, cid) => this.vote.onvote(v, cid);
		this.wshandler.onnewvote = (ty) => this.vote.onnewvote(ty);
		this.wshandler.onvotequit = () => this.vote.onvotequit();
	}

	// ---

	oninit(client_id: ClientID, player_id: OptPlayerID, num_players: number) {
		this.client = new GameClient(player_id);

		this.comm.oninit(client_id, player_id);
		this.ui.oninit(client_id, player_id, num_players);

		// If spectating
		if (player_id === undefined) {
			this.vote.spectate();
			return;
		}

		this.ui.updateName(player_id, this.setting.name);
		this.oninit_callback?.();
	}

	onclient(data: ClientData, client_id: ClientID, player_id: OptPlayerID) {
		this.comm.onclient(data, client_id, player_id);
		if (player_id === undefined) return; // Spectators only appear in the chat

		this.vote.onclient();
		this.ui.players.onclient(data, client_id, player_id);
		this.ui.updateName(player_id, data.name);
	}

	onclientleave(client_id: ClientID) {
		let player_id = this.comm.clients.get(client_id)?.player_id;

		this.comm.onclientleave(client_id);
		if (player_id === undefined) return;

		this.vote.onclientleave(client_id);
		this.ui.players.onclientleave(client_id);
		this.ui.updateName(player_id, "");
	}

	onchatmessage(msg: string, client_id: ClientID) {
		if (this.comm.get(client_id)?.muted) return; // Ignore on mute

		this.comm.onchatmessage(msg, client_id);
		this.ui.players.onchatmessage(msg, client_id);
	}

	/// Write a message of the game into the chat
	logMessage(msg: string, player_id: PlayerID) {
		let name = this.comm.getPlayerNames().get(player_id);
		this.comm.chatMessage(MessageType.Info, `[${name}] ${msg}`);
	}

	// ---

	/// Handle an event from the server
	onevent(event: GameEvent) {
		if (this.client === undefined) {
			console.error("Received an event before the player ID!", event);
			return;
		}

		const effects = this.client.handle_event(event);

		if (effects.includes("SettingChanged")) {
			this.ui.setup(this.client.setting(), this.client.view());
		}

		// Effects can put cards on the carpet, and rendering starts the timer to remove them
		for (const effect of effects) this.ui.playEffect(effect);
		this.render();

		const has_round_ended = effects.some((e) => typeof e === "object" && "RoundEnded" in e);
		if (has_round_ended) this.freeze();
	}

	render() {
		if (this.client === undefined || this.is_frozen) return;
		this.ui.render(this.client.view());
	}

	/// Keep the current display for a while, then continue with the newest state
	freeze() {
		this.is_frozen = true;
		setTimeout(() => {
			this.is_frozen = false;
			this.render();
		}, ROUND_END_DELAY);
	}

	/// Send the action to the server, if it's legal
	act(action: Action): boolean {
		const event = this.client?.try_action(action);
		if (this.client === undefined || !event) return false;

		this.wshandler.send({ Event: event });
		this.render();
		return true;
	}
}
