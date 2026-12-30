import { Action, Event as GameEvent, GameClient } from "../pkg/tichu_game.js";
import { CommHandler, MessageType } from "./chat.js";
import { ClientSetting } from "./clientsetting.js";
import { UI } from "./interface.js";
import { VoteHandler } from "./voting.js";
import { ClientData, ClientID, OptPlayerID, PlayerID, Wshandler } from "./wshandler.js";

/// How long the finished round stays visible
const ROUND_END_DELAY = 2000;

/// Connects the server, the GameClient (rules and state) and the UI (display)
export class Main {
	wshandler: Wshandler;

	/// Created as soon as the server tells us which player we are
	client: undefined | GameClient = undefined;

	comm: CommHandler;
	vote: VoteHandler;

	setting: ClientSetting;
	ui: UI;

	constructor(addr: string, setting: ClientSetting) {
		this.setting = setting;

		this.wshandler = new Wshandler(addr, setting);
		this.comm = new CommHandler(setting);
		this.vote = new VoteHandler(document.body, (idx) => this.wshandler.vote(idx));

		this.ui = new UI({
			act: (action) => this.act(action),
			getLegalTricks: (cards) => this.client?.get_legal_tricks(cards) ?? [],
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

		if (player_id === undefined) this.vote.spectate();
		else this.ui.updateName(player_id, this.setting.name);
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
		const view = this.client.view();

		if (effects.includes("SettingChanged")) this.ui.setup(this.client.setting(), view);

		this.ui.render(view);
		for (const effect of effects) this.ui.playEffect(effect);

		if (effects.includes("RoundEnded")) setTimeout(() => this.closeRound(), ROUND_END_DELAY);
	}

	/// Send the action to the server, if it's legal
	act(action: Action): boolean {
		const event = this.client?.try_action(action);
		if (this.client === undefined || !event) return false;

		this.wshandler.send({ Event: event });
		this.ui.render(this.client.view());
		return true;
	}

	closeRound() {
		if (this.client === undefined) return;

		this.client.close_round();
		this.ui.render(this.client.view());
	}
}
