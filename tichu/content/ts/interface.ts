import { Hand } from "./hand.js";
import { createCardElement, number_name, trick_to_ele } from "./tichu.js";
import {
	Action,
	Card,
	Cardset,
	Effect,
	get_card_id,
	get_display_cards,
	is_bomb,
	parse_all_tricks,
	PlayerView,
	Setting,
	TeamView,
	TichuState,
	Trick,
	View,
} from "../pkg/tichu_game.js";
import { createEle, setTextOf, setVisible } from "./dom.js";
import { get_tichu_settings } from "./tichusettings.js";
import { getEle } from "./utility.js";
import { ClientID, OptPlayerID, PlayerID } from "./wshandler.js";
import { CirclePlayer } from "./players.js";
import { Carpet } from "./carpet.js";

const exchangeHolder = getEle("exchangeHolder");
const exchangeButton = getEle("exchange");
const trickWindow = getEle("trickWindow");
const wishWindow = getEle("wishWindow");
const infoWindow = getEle("infoWindow");

/// How long the explosion is displayed in ms, it fades out in the second half
const EXPLOSION_DURATION = 2000;

/// How long the cards stay on the carpet after a turn in ms
const CARPET_DELAY = 2000;

const TICHU_NAMES: Record<TichuState, string> = {
	Tichu: "Tichu",
	GrandTichu: "Grand Tichu",
};

export interface UICallbacks {
	act: (action: Action) => boolean;
	onmessage: (msg: string, plr_id: PlayerID) => void;
}

function is_one(card: Card): boolean {
	return card.color === 4 && card.number === 0;
}

/// Get the card that's being dragged (set by Hand and the exchange slots)
function get_dragged_card(e: DragEvent): undefined | Card {
	const data = e.dataTransfer?.getData("card");
	return data ? JSON.parse(data) : undefined;
}

/// Displays the view of the GameClient. It doesn't know any rules.
export class UI {
	player_id: OptPlayerID = undefined;
	callbacks: UICallbacks;

	/// Set by setup() and render(), nothing is displayed before that
	view!: View;

	hand: Hand<Card>;
	carpet = new Carpet(getEle("carpet"));
	players = new CirclePlayer();
	player_names = new Map<PlayerID, string>();

	/// The trick to play after choosing a wish
	wish_trick: undefined | Trick = undefined;

	/// The card for each other player, starting with the next one
	exchange_slots: (undefined | Card)[] = [];

	constructor(callbacks: UICallbacks) {
		this.callbacks = callbacks;

		// Clicking only selects the cards while playing, otherwise the handler is called
		const hand_ele = getEle("cards");
		this.hand = new Hand<Card>(hand_ele, createCardElement, (card) =>
			this.toggleExchangeCard(card),
		);
		this.hand.indicate_new = false;
		this.hand.allow_reshuffling = true;
		this.hand.selection_handler = () => this.renderPlayButton();

		hand_ele.addEventListener("drop", (e) => this.dropIntoHand(e));

		this.players.click_callback = (plr_id) => this.callbacks.act({ GiveAway: plr_id });

		this.setupButtons();
		this.setupWishWindow();
	}

	// ===== Setups =====

	private setupButtons() {
		const onclick = (id: string, action: () => void) => {
			getEle(id).addEventListener("click", action);
		};
		const act = this.callbacks.act;

		onclick("play", () => this.playSelected());
		onclick("fold", () => act("Fold"));
		onclick("announceTichu", () => this.announce("Tichu"));
		onclick("announceGTichu", () => this.announce("GrandTichu"));
		onclick("cancelGTichu", () => act("FinishDistribution"));
		onclick("exchange", () => this.exchange());
	}

	private setupWishWindow() {
		const addButton = (text: string, wish: undefined | number) => {
			const button = createEle("div", "Button", text);
			button.addEventListener("click", () => this.playWish(wish));
			getEle("wishButtons").append(button);
		};

		for (let num = 1; num < 14; ++num) addButton(number_name(num), num);
		addButton("No wish", undefined);
	}

	oninit(client_id: ClientID, player_id: OptPlayerID, num_players: number) {
		this.player_id = player_id;
		this.players.oninit(client_id, player_id, num_players);

		for (let id = 0; id < num_players; ++id) {
			const ele = createEle("div", "PlayerInfo");
			ele.innerHTML = `
				<div>Cards: <span text="num_cards${id}">0</span></div>
				<div text="fold_info${id}"></div>
				<div text="tichu_info${id}"></div>
				<div class="OpenHand" id="open_hand${id}"></div>
			`;
			this.players.addEle(ele, id);
		}
	}

	/// Create everything that only depends on the setting
	setup(setting: Setting, view: View) {
		this.view = view;
		const end = setting.end_condition;
		const goal = "Points" in end ? `${end.Points}` : `${end.Rounds} rounds`;
		getEle("goal").textContent = `Tichu ${goal}`;

		this.setupTeams();
		this.setupPlayerInfo();
		this.setupExchangeSlots();

		for (const [plr_id, name] of this.player_names) this.updateName(plr_id, name);
	}

	private setupTeams() {
		const eles = this.view.teams.map((team, team_id) => {
			const names = team.players.map((id) => `<span text="short_player${id}">???</span>`);
			const ele = createEle("div");
			ele.innerHTML = `${names.join(" + ")}: <span text="points_team${team_id}">0</span>`;
			return ele;
		});

		getEle("teampoints").replaceChildren(...eles);
	}

	private setupPlayerInfo() {
		const eles = this.view.players.map((_, id) => {
			const ele = createEle("div");
			ele.innerHTML = `
				<span text="player${id}">???</span>
				<span> (Cards: <span text="num_cards${id}">0</span>)</span>
				<span class="HideOnEmptySpan"> [<span text="tichu_info${id}"></span>]</span>
			`;
			return ele;
		});

		getEle("playerInfo").replaceChildren(...eles);
	}

	/// Create a slot for each other player
	private setupExchangeSlots() {
		const own_id = this.player_id;
		if (own_id === undefined) return;

		const num_players = this.view.players.length;
		this.exchange_slots = this.view.players.slice(1).map(() => undefined);

		const eles = this.exchange_slots.map((_, i) => {
			const name = createEle("div");
			name.setAttribute("text", `player${(own_id + i + 1) % num_players}`);

			const ele = createEle("div", "ExchangeSlot");
			ele.append(createEle("div", "ExchangeCard"), name);
			ele.addEventListener("dragover", (e) => e.preventDefault());
			ele.addEventListener("drop", (e) => this.dropIntoSlot(e, i));
			return ele;
		});

		exchangeHolder.replaceChildren(...eles);
	}

	// ===== Actions =====

	/// While choosing between Tichu and Grand Tichu, it also gets the remaining cards
	private announce(tichu: TichuState) {
		this.callbacks.act({ Call: tichu });

		if (this.view.phase === "Distributing" && this.view.can_get_cards) {
			this.callbacks.act("FinishDistribution");
		}
	}

	/// All tricks the selected cards could be, starting with the strongest
	private getSelectedTricks(): Trick[] {
		const cardset = Cardset.from_list(this.hand.get_selected());
		return parse_all_tricks(cardset);
	}

	private playSelected() {
		const tricks = this.getSelectedTricks();
		if (tricks.length === 0) return;

		const choose_best: boolean = get_tichu_settings().choose_best;

		if (tricks.length === 1 || choose_best) this.playTrick(tricks[0]);
		else this.openTrickWindow(tricks);
	}

	private openTrickWindow(tricks: Trick[]) {
		const options = tricks.map((trick) => {
			const ele = createEle("div");
			ele.append(trick_to_ele(trick));
			ele.addEventListener("click", () => {
				setVisible(trickWindow, false);
				this.playTrick(trick);
			});
			return ele;
		});

		getEle("tricklist").replaceChildren(...options);
		setVisible(trickWindow, true);
	}

	/// Play the trick, but ask for a wish first if it contains the One
	private playTrick(trick: Trick) {
		if (get_display_cards(trick).some(is_one)) {
			this.wish_trick = trick;
			setVisible(wishWindow, true);
		} else {
			this.callbacks.act({ Play: [trick, undefined] });
		}
	}

	private playWish(wish: undefined | number) {
		setVisible(wishWindow, false);
		if (this.wish_trick === undefined) return;

		this.callbacks.act({ Play: [this.wish_trick, wish] });
		this.wish_trick = undefined;
	}

	/// Returns the slot containing the card, or -1 if it's still in the hand
	private getSlotOf(card: Card): number {
		const id = get_card_id(card);
		return this.exchange_slots.findIndex((other) => other && get_card_id(other) === id);
	}

	private setSlot(slot: number, card: undefined | Card) {
		this.exchange_slots[slot] = card;
		this.renderExchange();
	}

	/// Put the card into the next free slot, or take it back
	private toggleExchangeCard(card: Card) {
		if (!this.view.can_exchange) return;

		const slot = this.getSlotOf(card);
		const free_slot = this.exchange_slots.indexOf(undefined);

		if (slot !== -1) this.setSlot(slot, undefined);
		else if (free_slot !== -1) this.setSlot(free_slot, card);
	}

	private dropIntoSlot(e: DragEvent, slot: number) {
		e.preventDefault();

		const card = get_dragged_card(e);
		if (!card || !this.view.can_exchange) return;

		// If it's from another slot, swap the cards
		const old_slot = this.getSlotOf(card);
		if (old_slot !== -1) this.exchange_slots[old_slot] = this.exchange_slots[slot];

		this.setSlot(slot, card);
	}

	private dropIntoHand(e: DragEvent) {
		e.preventDefault();

		const card = get_dragged_card(e);
		if (!card || !this.view.can_exchange) return;

		const slot = this.getSlotOf(card);
		if (slot !== -1) this.setSlot(slot, undefined);
	}

	private getSlotCards(): Card[] {
		return this.exchange_slots.filter((card): card is Card => card !== undefined);
	}

	/// Commit to the chosen cards, or take them back if it's already done
	private exchange() {
		// It's illegal if not all slots are filled
		if (this.view.can_exchange) this.callbacks.act({ Exchange: this.getSlotCards() });
		else this.callbacks.act("UndoExchange");
	}

	// ===== Effects =====

	playEffect(effect: Effect) {
		// It's handled by Main
		if (effect === "SettingChanged") return;

		if (effect === "Bomb") {
			getEle("explosion").animate({ opacity: [1, 1, 0] }, EXPLOSION_DURATION);
			this.playSound("/sound/boom.mp3");
		} else if ("Dog" in effect) {
			this.carpet.update(effect.Dog.trick);
			this.playSound("/sound/bark.ogg");
		} else if ("RoundEnded" in effect) {
			const { trick_opt } = effect.RoundEnded;
			if (trick_opt) this.carpet.update(trick_opt);
		} else if ("Called" in effect) {
			const { plr_id, tichu } = effect.Called;

			if (tichu === "Tichu") this.playSound("/sound/tichu.mp3");
			else if (tichu === "GrandTichu") this.playSound("/sound/grandtichu.mp3");

			this.showAnnouncement(tichu, plr_id);
			this.message(TICHU_NAMES[tichu], plr_id);
		} else if ("Wished" in effect) {
			const { plr_id, number } = effect.Wished;

			this.message(`I wish: ${number_name(number)}`, plr_id);
		} else if ("ReceivedDragon" in effect) {
			let plr_id = effect.ReceivedDragon.plr_id;

			this.message("I received the dragon!", plr_id);
		} else if ("ReceivedCards" in effect) {
			for (const { plr_id, card } of effect.ReceivedCards.cards) {
				let ele = createCardElement(card);
				ele.style.height = "8rem";
				this.players.setMessage(ele, plr_id, 20000);
			}
		}
	}

	private showAnnouncement(tichu: TichuState, plr_id: PlayerID) {
		const name = this.player_names.get(plr_id) || "???";
		const text = `"${name}" called ${TICHU_NAMES[tichu]}`;

		// The animation starts by itself once it's added
		const ele = createEle("div", `Announcement ${tichu}`, text);
		ele.onanimationend = () => ele.remove(); // remove element if playing

		getEle("announcements").append(ele);
	}

	private message(msg: string, plr_id: PlayerID) {
		this.players.setMessage(msg, plr_id);
		this.callbacks.onmessage(msg, plr_id);
	}

	// ===== Render =====

	render(view: View) {
		this.view = view;

		this.renderHand();
		this.renderExchange();
		this.renderTable();
		this.renderPlayers();
		this.renderButtons();
		this.renderDetails();
		this.renderEndWindow();

		if (view.phase !== "Playing") {
			setVisible(trickWindow, false);
			setVisible(wishWindow, false);
		}
	}

	private renderExchange() {
		const { phase, can_exchange, exchange } = this.view;

		const is_open = phase === "Exchange" && this.player_id !== undefined;
		if (!is_open) this.exchange_slots.fill(undefined);

		// After rejoining, only the view knows the cards. It's empty while the player is choosing.
		for (const [i, card] of exchange.entries()) this.exchange_slots[i] = card;
		setVisible(getEle("exchangeWindow"), is_open);

		exchangeHolder.querySelectorAll(".ExchangeCard").forEach((ele, i) => {
			const card = this.exchange_slots[i];
			ele.replaceChildren(...(card ? [this.createSlotCard(card)] : []));
		});

		// Only hide them in the hand, so they return to the same place
		this.hand.setHidden((card) => this.getSlotOf(card) !== -1);

		const is_complete = !this.exchange_slots.includes(undefined);
		exchangeButton.classList.toggle("Disabled", can_exchange && !is_complete);
		exchangeButton.textContent = can_exchange ? "Exchange" : "Undo (waiting for the others...)";
	}

	private createSlotCard(card: Card): HTMLElement {
		const ele = createCardElement(card);
		ele.draggable = true;
		ele.addEventListener("click", () => this.toggleExchangeCard(card));
		ele.addEventListener("dragstart", (e) => {
			e.dataTransfer?.setData("card", JSON.stringify(card));
		});
		return ele;
	}

	/// Only change what's different, so the player's order and selection is kept
	private renderHand() {
		const cards = this.view.hand;
		const ids = cards.map((card) => get_card_id(card));

		const old_cards = this.hand.getCards();
		const old_ids = new Set(old_cards.map((card) => get_card_id(card)));

		for (const card of old_cards) {
			let id = get_card_id(card);
			if (!ids.includes(id)) this.hand.erase(card);
		}

		const new_cards = cards.filter((card) => !old_ids.has(get_card_id(card)));
		for (const card of new_cards) this.hand.appendCard(card);
		if (new_cards.length > 0) this.hand.sort((card) => ids.indexOf(get_card_id(card)));

		const selecting = this.view.phase === "Playing";
		if (this.hand.selecting !== selecting) this.hand.selectMode(selecting);
		this.hand.setLegality(() => !this.view.must_give_away);
	}

	private renderTable() {
		const { trick_opt, wish_opt } = this.view;

		// Without a best trick, someone has won the cards
		if (trick_opt) this.carpet.update(trick_opt);
		else this.carpet.clean_after(CARPET_DELAY);

		const wish_name = typeof wish_opt === "number" ? number_name(wish_opt) : "";
		setTextOf("wish_number", wish_name);
	}

	private isOwnTeam(team: TeamView): boolean {
		return this.player_id !== undefined && team.players.includes(this.player_id);
	}

	/// Show the cards of the player, if they're known
	private renderOpenHand(plr: PlayerView, plr_id: PlayerID) {
		const cards = plr.hand.map((card) => createCardElement(card));
		const exchanged = plr.exchange.map((card) => createCardElement(card));
		for (const ele of exchanged) ele.classList.add("Exchanged");

		// The own player doesn't have this element
		document.getElementById(`open_hand${plr_id}`)?.replaceChildren(...cards, ...exchanged);
	}

	private renderPlayers() {
		const { players, teams, current_player_opt, must_give_away } = this.view;
		const own_team = teams.find((team) => this.isOwnTeam(team));

		players.forEach((plr, id) => {
			const is_teammate = own_team?.players.includes(id) ?? false;
			const classes: Record<string, boolean> = {
				Active: plr.is_deciding,
				Finished: plr.is_finished,
				Folded: plr.has_folded,
				Best: plr.has_best_trick,
				AnnouncedTichu: plr.tichu === "Tichu",
				AnnouncedGrandTichu: plr.tichu === "GrandTichu",
				Disabled: must_give_away && is_teammate,
			};

			for (const [name, state] of Object.entries(classes)) {
				this.players.toggleClass(name, id, state);
			}

			setTextOf(`num_cards${id}`, `${plr.num_cards}`);
			setTextOf(`fold_info${id}`, plr.has_folded ? "Folded" : "");

			let tichu_name = plr.tichu !== undefined ? TICHU_NAMES[plr.tichu] : "";
			setTextOf(`tichu_info${id}`, tichu_name);

			this.renderOpenHand(plr, id);
		});

		this.players.setCurrent(current_player_opt ?? undefined);
	}

	/// If the player isn't on turn, it's only visible while a bomb is selected
	private renderPlayButton() {
		const { can_play, is_on_turn } = this.view;

		const selected_bomb = this.getSelectedTricks().some((trick) => is_bomb(trick));

		const is_visible = can_play && (is_on_turn || selected_bomb);
		setVisible(getEle("play"), is_visible);
	}

	private renderButtons() {
		const { can_fold, can_call_tichu, can_call_grand_tichu, can_get_cards } = this.view;

		this.renderPlayButton();
		setVisible(getEle("fold"), can_fold);
		setVisible(getEle("announceTichu"), can_call_tichu);
		setVisible(getEle("announceGTichu"), can_call_grand_tichu);
		setVisible(getEle("cancelGTichu"), can_get_cards);
	}

	private renderDetails() {
		const { can_play, is_on_turn, phase, teams, must_give_away } = this.view;

		getEle("gamePhase").textContent = phase;
		teams.forEach((team, id) => setTextOf(`points_team${id}`, `${team.points}`));

		if (must_give_away) this.displayInfo("Choose an opponent to give the dragon.");
		else setVisible(infoWindow, false);

		setVisible(getEle("turnindicator"), is_on_turn);
	}

	private renderEndWindow() {
		const { phase, ranking, teams } = this.view;

		const is_over = phase === "GameOver";
		getEle("endWindow").style.display = is_over ? "flex" : "none";
		if (!is_over) return;

		// Spectators don't have a place
		getEle("endResult").textContent = "The game is over!";

		const eles = ranking.map((team_id, i) => {
			const place = i + 1;
			const team = teams[team_id];

			if (this.isOwnTeam(team)) {
				getEle("endResult").textContent = `You are on place ${place}!`;
			}

			const names = team.players.map((id) => this.player_names.get(id) || "???");
			const ele = document.createElement(`h${Math.min(place, 6)}`);
			ele.textContent = `${place}. ${names.join(", ")} (${team.points})`;
			return ele;
		});

		getEle("endTeams").replaceChildren(...eles);
	}

	// ===== Names =====

	updateName(player_id: PlayerID, name: string) {
		this.player_names.set(player_id, name);

		setTextOf(`player${player_id}`, name);
		setTextOf(`short_player${player_id}`, name.substring(0, 3) || "???");
	}

	displayInfo(text: string) {
		infoWindow.textContent = text;
		setVisible(infoWindow, true);
	}

	playSound(path: string) {
		const audioElement = new Audio(path);

		audioElement.play().catch((error) => console.error("Playback failed:", error));
	}
}
