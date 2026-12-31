import { Hand } from "./hand.js";
import {
	JOKER_IMG,
	MISERE_IMG,
	PASS_IMG,
	get_card_ele,
	get_pt_img_path,
	get_pt_name,
	show_to_ele,
} from "./jass.js";
import {
	Card,
	Effect,
	Event as GameEvent,
	Playtype,
	PointSource,
	Setting,
	Show,
	TeamSummary,
	View,
	all_cards,
	extract_shows,
	get_card_id,
	get_playtype_id,
	must_bid,
} from "../pkg/jasshaus_game.js";
import { CirclePlayer } from "./players.js";
import { getEle, objEquals } from "./utility.js";
import { PlayerID } from "./wshandler.js";
import { Carpet } from "./carpet.js";

const announceWindow = getEle("announceWindow");
const bidWindow = getEle("bidWindow");
const bidInput = getEle<HTMLInputElement>("bidInput");
const roundWindow = getEle("roundWindow");
const roundSummary = getEle("roundSummary");
const endWindow = getEle("endWindow");
const showButton = getEle("showButton");

const I32_MAX = 2147483647;

/// How long the last trick stays visible before the summary opens
const SUMMARY_DELAY = 2000;

const POINT_SOURCE_NAMES: Record<PointSource, string> = {
	Tricks: "Stich",
	LastTrick: "Letzter Stich",
	Match: "Match",
	Shows: "Weis",
	Marriage: "Stöck",
};

function setVisibility(ele: HTMLElement, visible: boolean) {
	ele.style.visibility = visible ? "visible" : "hidden";
}

function setDisplay(ele: HTMLElement, visible: boolean, display: string = "block") {
	ele.style.display = visible ? display : "none";
}

/// Set the text of all elements with the given text-attribute
function setText(name: string, text: string | number) {
	document.querySelectorAll(`*[text="${name}"]`).forEach((ele) => (ele.textContent = String(text)));
}

function createSpan(text: string, name?: string): HTMLElement {
	const span = document.createElement("span");
	span.textContent = text;
	if (name !== undefined) span.setAttribute("text", name);
	return span;
}

function createImageButton(img_src: string, text: string, onclick: () => void): HTMLElement {
	const button = document.createElement("div");
	button.addEventListener("click", onclick);

	const img = document.createElement("img");
	img.setAttribute("src", img_src);
	button.appendChild(img);

	const a = document.createElement("a");
	a.textContent = text;
	button.appendChild(a);

	return button;
}

function createPlaytypeButton(pt: Playtype, mult: number): HTMLElement {
	let id = get_playtype_id(pt);

	let name = get_pt_name(pt);
	let src = get_pt_img_path(pt) || "";
	let imgsrc = `pt${id}`;

	let name_ele = document.createElement("a");
	if (name) {
		let pt_name = document.createElement("a");
		pt_name.textContent = name;
		pt_name.setAttribute("text", imgsrc);

		name_ele.appendChild(pt_name);
	}
	if (mult != 1) {
		let a = document.createElement("a");
		a.classList.add("Multiplier");
		a.textContent = ` (${mult}x)`;
		name_ele.appendChild(a);
	}

	let image = document.createElement("img");
	image.setAttribute("src", src);
	image.setAttribute("imgsrc", imgsrc);

	let ele = document.createElement("div");
	ele.setAttribute("id", `pt${id}`);
	ele.appendChild(image);
	ele.appendChild(name_ele);

	return ele;
}

function createSummaryRow(title: string, points: number | string): HTMLElement {
	const is_positive = typeof points === "number" && points > 0;
	const prefix = is_positive ? "+" : "";

	const title_a = document.createElement("a");
	// title_a.style.float = "left"; // for some reason breaks stuff
	title_a.textContent = title;

	const points_a = document.createElement("a");
	points_a.style.float = "right";
	points_a.textContent = prefix + points;

	const row = document.createElement("div");
	row.appendChild(title_a);
	row.appendChild(points_a);
	return row;
}

/// Display all cards, where the ones not won are darkened
function createSummaryCards(won_cards: Card[]): HTMLElement {
	const won_ids = new Set(won_cards.map((card) => get_card_id(card)));
	const rows = new Map<number, HTMLElement>();

	const cardlist = document.createElement("div");
	cardlist.classList.add("SummaryCards");

	for (const card of all_cards()) {
		let row = rows.get(card.color);
		if (row === undefined) {
			row = document.createElement("div");
			rows.set(card.color, row);
			cardlist.appendChild(row);
		}

		const ele = get_card_ele(card);
		if (!won_ids.has(get_card_id(card))) ele.style.filter = "brightness(50%)";
		row.appendChild(ele);
	}

	return cardlist;
}

/// Displays the view of the GameClient. It doesn't know any rules.
export class UI {
	player_id: PlayerID = 0;

	/// Set by setup() and render(), nothing is displayed before that
	view!: View;

	players: CirclePlayer = new CirclePlayer();
	player_names = new Map<PlayerID, string>();

	hand: Hand<Card>;
	carpet = new Carpet<Card>(get_card_ele);

	joker_id: undefined | number = undefined;

	/// Try to do an action. Returns false if it's illegal.
	act: (action: GameEvent) => boolean;

	constructor(act: (action: GameEvent) => boolean, onclosesummary: () => void) {
		this.act = act;

		const onplay = (card: Card) => {
			if (!this.is_window_open()) this.act({ PlayCard: card });
		};

		this.hand = new Hand<Card>(getEle("cards"), get_card_ele, onplay);
		this.hand.indicate_new = false;

		this.carpet.radiusY = 50;
		this.carpet.setDropAction((card) => {
			if (!this.hand.selecting) onplay(card);
		});

		getEle("closeSummary").addEventListener("click", onclosesummary);
		getEle("bidButton").addEventListener("click", () => this.sendBid());
		showButton.addEventListener("click", () => this.toggleShowMode());
	}

	// ===== Setups =====

	/// Create everything that only depends on the setting
	setup(setting: Setting, view: View) {
		this.view = view;
		this.carpet.setup(setting.num_players, this.player_id);

		this.setupTitle(setting);
		this.setupTeams(setting);
		this.setupAnnounce(setting);
		this.updateNames();
	}

	private setupTitle(setting: Setting) {
		const title = getEle("gameTitle");
		const end = setting.end_condition;
		title.innerHTML = "";

		if (end === "None") {
			title.textContent = "Jass";
		} else if ("Points" in end) {
			title.textContent = `Punkte ${end.Points}`;
		} else {
			title.appendChild(createSpan("Runde "));
			title.appendChild(createSpan("", "game_rounds"));
			title.appendChild(createSpan(`/${end.Rounds}`));
		}
	}

	private setupTeams(setting: Setting) {
		const container = getEle("gameTeams");
		container.innerHTML = "";

		this.view.teams.forEach((team, team_id) => {
			const ele = document.createElement("div");

			team.players.forEach((plr_id, i) => {
				if (i > 0) ele.appendChild(createSpan(" + "));
				ele.appendChild(createSpan("???", `short_player${plr_id}`));
			});

			ele.appendChild(createSpan(": "));
			ele.appendChild(createSpan("0", `points_team${team_id}`));

			ele.appendChild(createSpan(" ("));
			ele.appendChild(createSpan("", `gainpoints_team${team_id}`));
			ele.appendChild(createSpan(")"));

			if (must_bid(setting)) {
				ele.appendChild(createSpan(" ["));
				ele.appendChild(createSpan("", `target_team${team_id}`));
				ele.appendChild(createSpan("]"));
			}

			container.appendChild(ele);
		});
	}

	private setupAnnounce(setting: Setting) {
		const pts = getEle("announcePT");
		const color_pts = getEle("announcePTCol");
		const jokers = getEle("jokers");
		const passmisere = getEle("passmisere");

		for (const row of [pts, color_pts, jokers, passmisere]) row.innerHTML = "";

		for (const option of this.view.playtypes) {
			const pt = option.playtype;
			const button = createPlaytypeButton(pt, option.multiplier);
			button.addEventListener("click", () => this.announce(pt));

			const is_color = typeof pt === "object" && "Color" in pt;
			const row = is_color ? color_pts : pts;
			row.appendChild(button);
		}

		this.view.jokers.forEach((joker, id) => {
			const text = `Joker ${joker.multiplier}x`;
			const button = createImageButton(JOKER_IMG, text, () => {
				this.toggleJoker(id, joker.multiplier);
			});
			button.setAttribute("id", `joker${id}`);
			jokers.appendChild(button);
		});

		if (setting.allow_misere) {
			const toggle = () => announceWindow.classList.toggle("Misere");
			passmisere.appendChild(createImageButton(MISERE_IMG, "Misère", toggle));
		}

		if (setting.allow_pass) {
			const button = createImageButton(PASS_IMG, "Schieben", () => this.act("Pass"));
			button.setAttribute("id", "passButton");
			passmisere.appendChild(button);
		}
	}

	// ===== Actions =====

	private announce(pt: Playtype) {
		const misere = announceWindow.classList.contains("Misere");

		if (this.joker_id === undefined) this.act({ Announce: [pt, misere] });
		else this.act({ JokerAnnounce: [pt, misere, this.joker_id] });
	}

	private toggleJoker(id: number, multiplier: number) {
		const is_active = this.joker_id !== id;
		this.joker_id = is_active ? id : undefined;

		announceWindow.classList.toggle("Joker", is_active);
		announceWindow.querySelector(".JokerMult")!.textContent = ` (${multiplier}x)`;
	}

	private sendBid() {
		const bid = Number(bidInput.value);
		if (!Number.isInteger(bid) || I32_MAX < Math.abs(bid)) return;

		this.act({ Bid: bid });
	}

	private toggleShowMode() {
		if (this.hand.selecting) this.playSelectedShows();

		this.hand.selectMode();
		this.renderHand();
	}

	private playSelectedShows() {
		const shows = extract_shows(this.hand.get_selected());
		if (shows.length == 0) {
			this.infoMessage("Dies ist kein Weis!");
			return;
		}

		const already_shown = this.view.shows;
		const new_shows = shows.filter((show) => !already_shown.some((s) => objEquals(s, show)));
		const accepted = new_shows.filter((show) => this.act({ PlayShow: show }));

		if (new_shows.length > 0 && accepted.length == 0) {
			this.infoMessage("Du kannst noch mehr weisen ;)");
		}
	}

	// ===== Effects =====

	playEffect(effect: Effect) {
		if (effect === "SettingChanged") return;

		if (effect === "RoundEnded") {
			setTimeout(() => this.openSummary(), SUMMARY_DELAY);
		} else if ("Passed" in effect) {
			this.players.setMessage("Ich schiebe!", effect.Passed.plr_id);
		} else if ("Announced" in effect) {
			const { plr_id, playtype, misere, joker_opt } = effect.Announced;
			const prefix = typeof joker_opt === "number" ? "Joker: " : "";
			this.players.setMessage(prefix + get_pt_name(playtype, misere), plr_id);
		} else if ("ActivePlaytype" in effect) {
			const { plr_id, playtype } = effect.ActivePlaytype;
			const name = get_pt_name(playtype, this.view.round.misere) || "";

			this.players.setMessage(name, plr_id);
		} else if ("ShowPoints" in effect) {
			this.players.setMessage(`${effect.ShowPoints.points}`, effect.ShowPoints.plr_id);
		} else if ("Shows" in effect) {
			this.showMessage(effect.Shows.shows, effect.Shows.plr_id);
		} else if ("TableShow" in effect) {
			const { plr_id, points } = effect.TableShow;
			this.players.setMessage(`Tischweis: ${points}`, plr_id);
		} else if ("Marriage" in effect) {
			this.players.setMessage("Stöck", effect.Marriage.plr_id);
		}
	}

	private infoMessage(msg: string) {
		this.players.setMessage(msg, this.player_id, 2000);
	}

	private showMessage(shows: Show[], plr_id: PlayerID) {
		let rows = document.createElement("div");
		rows.style.display = "flex";
		rows.style.flexDirection = "column";

		// Display each show on a new row
		for (let show of shows) rows.appendChild(show_to_ele(show));

		// Display with longer delay
		this.players.setMessage(rows, plr_id, 15000);
	}

	// ===== Render =====

	render(view: View) {
		this.view = view;

		const is_running = view.phase !== "Waiting" && view.phase !== "GameOver";
		this.players.setCurrent(is_running ? view.current_player : undefined);

		getEle("infoWindow").textContent = view.phase === "Waiting" ? "Wait for other players..." : "";

		this.carpet.update(view.trick);

		this.renderHand();
		this.renderTurnIndicator();
		this.renderPoints();
		this.renderRoundDetails();

		this.renderAnnounceWindow();
		this.renderBidWindow();
		this.renderEndWindow();

		if (view.phase !== "RoundEnd") setDisplay(roundWindow, false);
	}

	private renderHand() {
		const { hand, can_show } = this.view;

		if (!can_show && this.hand.selecting) this.hand.selectMode(false);
		const selecting = this.hand.selecting;

		setDisplay(showButton, can_show);
		showButton.textContent = selecting ? "Fertig" : "Weisen";

		const legal_cards = hand.filter((entry) => entry.is_legal);
		const legal_ids = new Set(legal_cards.map((entry) => get_card_id(entry.card)));

		this.hand.update(hand.map((entry) => entry.card));
		this.hand.setLegality((card) => selecting || legal_ids.has(get_card_id(card)));
	}

	private renderTurnIndicator() {
		const { is_on_turn, phase, can_show, shows } = this.view;
		setDisplay(getEle("turnindicator"), is_on_turn && phase === "Play");

		const visible_shows = can_show ? shows : [];
		getEle("showqueue").replaceChildren(...visible_shows.map(show_to_ele));
	}

	private renderPoints() {
		this.view.teams.forEach((team, id) => {
			setText(`points_team${id}`, team.points);
			setText(`gainpoints_team${id}`, team.gain_points);
			setText(`target_team${id}`, team.target_opt ?? 0);
		});
	}

	private renderRoundDetails() {
		const { round, phase } = this.view;
		const announced = round.playtype !== "None";
		const has_joker = typeof round.joker_opt === "number";

		// After the last round, there's no next one
		if (phase !== "GameOver") setText("game_rounds", round.round + 1);

		const pt_id = get_playtype_id(round.playtype);
		const name = get_pt_name(round.playtype) || "";
		const prefix = round.misere ? "Misère: " : "";
		const suffix = round.multiplier !== 1 ? ` (${round.multiplier}x)` : "";

		// Changing the card skin only replaces the name inside of the span
		const name_ele = createSpan(name, `pt${pt_id}`);
		const namePT = getEle("namePT");
		namePT.replaceChildren(prefix, name_ele, suffix);
		setVisibility(namePT, announced);

		const differs = !objEquals(round.playtype, round.active);
		this.renderPlaytypeImage(getEle("roundPT"), round.playtype, announced);
		this.renderPlaytypeImage(getEle("roundRT"), round.active, announced && differs);

		setVisibility(getEle("roundMisere"), announced && round.misere);
		setVisibility(getEle("roundPass"), round.passed > 0);

		const details = getEle("roundDetails");
		details.classList.toggle("Joker", has_joker);
		details.classList.toggle("Misere", round.misere);
	}

	private renderPlaytypeImage(ele: HTMLElement, pt: Playtype, visible: boolean) {
		setVisibility(ele, visible);

		const src = get_pt_img_path(pt);
		if (!src) return;

		ele.setAttribute("src", src);
		ele.setAttribute("imgsrc", `pt${get_playtype_id(pt)}`);
	}

	private renderAnnounceWindow() {
		const { phase, is_on_turn, playtypes, jokers, can_pass } = this.view;

		const was_open = announceWindow.style.display === "block";
		const is_open = phase === "Announce" && is_on_turn;
		setDisplay(announceWindow, is_open);

		if (!is_open) return;
		if (!was_open) {
			announceWindow.classList.remove("Misere", "Joker");
			this.joker_id = undefined;
		}

		for (const option of playtypes) {
			const ele = announceWindow.querySelector(`#pt${get_playtype_id(option.playtype)}`);
			ele?.classList.toggle("NormalHide", !option.is_legal);
			ele?.classList.toggle("MisereHide", !option.is_misere_legal);
		}

		jokers.forEach((joker, id) => setVisibility(getEle(`joker${id}`), joker.is_legal));

		const passButton = announceWindow.querySelector<HTMLElement>("#passButton");
		if (passButton) setVisibility(passButton, can_pass);
	}

	private renderBidWindow() {
		const { phase, is_on_turn, teams } = this.view;

		const was_open = bidWindow.style.display === "block";
		const is_open = phase === "Bid" && is_on_turn;
		setDisplay(bidWindow, is_open);

		if (is_open && !was_open) {
			const own_team = teams.find((team) => team.players.includes(this.player_id));
			bidInput.value = String(own_team?.target_opt ?? 0);
		}
	}

	private renderEndWindow() {
		const { phase, ranking, teams } = this.view;

		const is_over = phase === "GameOver";
		setDisplay(endWindow, is_over, "flex");
		if (!is_over) return;

		const container = getEle("endTeams");
		container.innerHTML = "";

		ranking.forEach((team_id, i) => {
			const place = i + 1;
			const team = teams[team_id];

			if (team.players.includes(this.player_id)) {
				getEle("endResult").textContent = `Du bist ${place}. Platz!`;
			}

			const names = team.players.map((id) => this.player_names.get(id) || "???");
			const ele = document.createElement(`h${Math.min(place, 6)}`);
			ele.textContent = `${place}. ${names.join(", ")} (${team.points})`;
			container.appendChild(ele);
		});
	}

	// ===== Summary =====

	private openSummary() {
		const { summary_opt, teams } = this.view;
		if (!summary_opt) return;

		const summaries = summary_opt.map((summary, team_id) => {
			return this.createTeamSummary(summary, teams[team_id].players);
		});
		roundSummary.replaceChildren(...summaries);
		setDisplay(roundWindow, true);
	}

	private createTeamSummary(summary: TeamSummary, plr_ids: PlayerID[]): HTMLElement {
		const ele = document.createElement("div");
		ele.className = "SummaryTeam";
		ele.innerHTML = `
			<div class="SummaryStats">
				<div style="font-size: 2em;" class="names"></div>
				<div><a style="float: left;">Beginn</a> <a style="float: right;" class="before"></a></div>
				<div class="mods"></div>
				<div>----------</div>
				<div style="font-size: 1.5em;">
					<a style="float: left;">Endstand</a> <a style="float: right;" class="result"></a>
				</div>
			</div>
		`;

		const names = plr_ids.map((id) => this.getShortName(id));
		ele.querySelector(".names")!.textContent = names.join(" & ");
		ele.querySelector(".before")!.textContent = String(summary.points_before);
		ele.querySelector(".result")!.textContent = String(summary.points_after);

		const mods = ele.querySelector(".mods")!;
		for (const entry of summary.entries) {
			mods.appendChild(createSummaryRow(POINT_SOURCE_NAMES[entry.source], entry.points));
		}

		const diff = summary.difference_opt;
		if (diff) {
			if (diff.bonus !== 0) mods.appendChild(createSummaryRow("Extrapunkte", diff.bonus));

			const result = Math.abs(diff.points - diff.target);
			const text = `| ${diff.points}-${diff.target} | = ${result}`;
			mods.appendChild(createSummaryRow("Differenz", text));
		}

		ele.appendChild(createSummaryCards(summary.won_cards));
		return ele;
	}

	// ===== Names =====

	private getShortName(player_id: PlayerID): string {
		const name = this.player_names.get(player_id) || "";
		return name.substring(0, 3) || "???";
	}

	updateName(player_id: PlayerID, name: string) {
		this.player_names.set(player_id, name);

		setText(`player${player_id}`, name);
		setText(`short_player${player_id}`, this.getShortName(player_id));
	}

	private updateNames() {
		for (const [player_id, name] of this.player_names) this.updateName(player_id, name);
	}

	// ---

	is_window_open(): boolean {
		const windows = Array.from(document.querySelectorAll(".Window"));
		return windows.some((ele) => getComputedStyle(ele).display !== "none");
	}
}
