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
	get_num_playtypes,
	get_playtype_id,
	must_bid,
	extract_shows,
} from "../pkg/jasshaus_game.js";
import { Playtype, playtype_from_id, Card, Cardset, Game, Show } from "../pkg/jasshaus_game.js";
import { CirclePlayer } from "./players.js";
import { objEquals } from "./utility.js";
import { PlayerID } from "./wshandler.js";
import { Carpet } from "./carpet.js";

const announceWindow = document.getElementById("announceWindow")!;
const roundSummary = document.getElementById("roundSummary")!;

const I32_MIN = -2147483648;
const I32_MAX = 2147483647;

function setVisibility(ele: HTMLElement, visible: boolean) {
	ele.style.visibility = visible ? "visible" : "hidden";
}

function playtype_button(pt: Playtype, mult: number): HTMLElement {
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

export class UI {
	player_id: PlayerID = 0;

	game: Game;
	players: CirclePlayer = new CirclePlayer();
	player_names = new Map<PlayerID, string>();

	lock_updates: boolean = false;

	hand: Hand<Card>;
	carpet = new Carpet<Card>(0, 0, get_card_ele);
	newcards: undefined | Cardset = undefined;

	joker_id: undefined | number = undefined;

	shown = new Set<string>();

	constructor(onplay: (card: Card) => boolean, game: Game) {
		this.game = game;

		this.hand = new Hand<Card>(document.getElementById("cards")!, get_card_ele, onplay);
		this.hand.indicate_new = false;

		this.carpet.setDropAction((card) => {
			if (this.hand.selecting) return;
			if (onplay(card)) this.hand.erase(card);
		});
	}

	// ===== Setups =====

	setupInterface(player_id: PlayerID, game: Game) {
		this.game = game;
		let num_players = this.game.players.length;

		this.carpet = new Carpet<Card>(num_players, player_id, get_card_ele);
		this.carpet.radiusY = 50;
		this.carpet.autoclean = num_players;

		this.setupGamedetails();
		this.setupSummary();

		this.showInfo("Wait for other players...");
	}

	setupAnnounce(
		announceCallback: (pt: Playtype, misere: boolean, joker: undefined | number) => void,
		passCallback: () => void,
	) {
		let pts = announceWindow.querySelector("#announcePT")!;
		pts.innerHTML = "";
		let cpts = announceWindow.querySelector("#announcePTCol")!;
		cpts.innerHTML = "";

		// Display Playtypes
		for (let id = 0; id < get_num_playtypes(); id++) {
			let setting = this.game.setting.playtype[id];
			if (!setting.allow) continue;

			let pt = playtype_from_id(id);
			if (pt === undefined) continue;

			let mult = setting.multiplier;

			let but = playtype_button(pt, mult);
			let callback = () => {
				let misere = announceWindow.classList.contains("Misere");
				let joker = this.joker_id;

				announceCallback(pt, misere, joker);
			};
			but.addEventListener("click", callback);

			// Append it
			if (pt.hasOwnProperty("Color")) cpts.appendChild(but);
			else pts.appendChild(but);
		}

		/// Display Jokers
		let ann = this.game.setting.announce;

		if (typeof ann === "object" && ann.hasOwnProperty("Onetime")) {
			let row = announceWindow.querySelector("#jokers")!;
			row.innerHTML = "";

			let onetime = ann["Onetime"];
			let num_jokers = onetime.jokers.length;

			for (let i = 0; i < num_jokers; ++i) {
				const mult = onetime.jokers[i].multiplier;
				const text = `Joker ${mult}x`;

				const joker_idx = i;

				let click = () => {
					if (this.joker_id === joker_idx) {
						announceWindow.classList.remove("Joker");
						this.joker_id = undefined;
						return;
					}

					announceWindow.classList.add("Joker");
					let jokerMult = announceWindow.querySelector(".JokerMult");
					if (jokerMult) jokerMult.textContent = ` (${mult}x)`;
					this.joker_id = joker_idx;
				};

				let button = document.createElement("div");
				button.addEventListener("click", click);
				button.setAttribute("id", `joker${i}`);

				let img = document.createElement("img");
				img.setAttribute("src", JOKER_IMG);
				button.appendChild(img);

				let a = document.createElement("a");
				a.textContent = text;
				button.appendChild(a);

				row.appendChild(button);
			}
		}

		/// Display Pass & Misere
		let passmisere = announceWindow.querySelector("#passmisere")!;
		passmisere.innerHTML = "";

		if (this.game.setting.allow_misere) {
			let click = () => announceWindow.classList.toggle("Misere");

			let but = document.createElement("div");
			but.addEventListener("click", click);

			let img = document.createElement("img");
			img.setAttribute("src", MISERE_IMG);
			but.appendChild(img);

			let a = document.createElement("a");
			a.textContent = "Misère";
			but.appendChild(a);

			passmisere.appendChild(but);
		}

		// Display Pass Button
		if (this.game.setting.allow_pass) {
			let but = document.createElement("div");
			but.addEventListener("click", passCallback);
			but.setAttribute("id", "passButton");

			let img = document.createElement("img");
			img.setAttribute("src", PASS_IMG);
			but.appendChild(img);

			let a = document.createElement("a");
			a.textContent = "Schieben";
			but.appendChild(a);

			passmisere.appendChild(but);
		}
	}

	updateAnnounce() {
		for (let id = 0; id < get_num_playtypes(); ++id) {
			let pt = playtype_from_id(id);
			if (pt === undefined) continue;

			let normal = this.game.legal_announcement(pt, false, undefined);
			let misere = this.game.legal_announcement(pt, true, undefined);

			let ele = announceWindow.querySelector(`#pt${id}`) as HTMLElement;
			if (ele) {
				ele.classList.toggle("NormalHide", !normal);
				ele.classList.toggle("MisereHide", !misere);
			}
		}

		let ann = this.game.setting.announce;
		if (typeof ann === "object") {
			let num_jokers = ann.Onetime.jokers.length;

			for (let i = 0; i < num_jokers; ++i) {
				let ele = announceWindow.querySelector(`#joker${i}`) as HTMLElement;
				if (ele) {
					let legal = this.game.joker_legal(i);
					setVisibility(ele, legal);
				}
			}
		}
	}

	setupSummary() {
		document.getElementById("closeSummary")?.addEventListener("click", () => {
			document.getElementById("roundWindow")!.style.display = "none";

			if (!this.game.should_end()) this.updateRound();
			this.updatePoints();
			this.updateRoundDetails();
			this.updateHand();

			if (this.game.should_end()) this.openEndwindow();
			else {
				this.updateCurrent(this.game.current_player);
				this.updateOnturn();
			}
		});
	}

	setupBiding(callback: (bid: number) => void) {
		document.getElementById("bidButton")?.addEventListener("click", () => {
			let input = document.getElementById("bidInput") as HTMLInputElement;
			let val = Number(input.value);
			if (isNaN(val)) return;

			const team = this.game.players[this.player_id].team_id;
			const target = this.game.teams[team].target;

			if (target && val < target) return;
			if (I32_MAX < val) return;

			callback(val);

			document.getElementById("bidWindow")!.style.display = "none";
		});
	}

	/// Setup the button to show
	setupShowButton(callback: (show: Show) => void) {
		let infoMessage = (msg: string) => this.players.setMessage(msg, this.player_id, 2000);

		let showButton = document.getElementById("showButton")!;

		showButton.addEventListener("click", () => {
			if (this.hand.selecting) {
				let cards = this.hand.get_selected();
				let shows = extract_shows(cards);

				if (shows.length == 0) {
					infoMessage("Dies ist kein Weis!");
				} else {
					let cardset = Cardset.from_list(this.hand.getCards());

					let show_gained = 0;
					let incomplete_shows = 0;

					for (let show of shows) {
						let has_show = true;
						let strshow = JSON.stringify(show);

						try {
							cardset.has_show(show);
						} catch (e) {
							has_show = false;
						}

						if (this.shown.has(strshow)) continue;

						if (!has_show) incomplete_shows += 1;
						else {
							this.indicateShow(show);
							callback(show);
							show_gained += 1;
						}
					}

					if (show_gained == 0 && 0 < incomplete_shows) {
						infoMessage("Du kannst noch mehr weisen ;)");
					}
				}
			}

			if (this.hand.selectMode()) {
				this.hand.setLegality(() => true);
				showButton.textContent = "Fertig";
			} else {
				let cardset = Cardset.from_list(this.hand.getCards());
				this.hand.setLegality((card: Card) => this.game.is_legal_card(cardset, card));
				showButton.textContent = "Weisen";
			}
		});
	}

	setupGamedetails() {
		let num_teams = this.game.teams.length;
		let setting = this.game.setting;

		let end = setting.end_condition;
		let gameTitle = document.getElementById("gameTitle")!;
		gameTitle.innerHTML = "";
		if (end === "None") {
			gameTitle.textContent = "Jass";
		} else {
			if ("Points" in end) gameTitle.textContent = "Punkte " + end.Points;
			if ("Rounds" in end) {
				let s1 = document.createElement("span");
				s1.textContent = "Runde ";
				let s2 = document.createElement("span");
				s2.setAttribute("text", "game_rounds");
				let s3 = document.createElement("span");
				s3.textContent = "/" + end.Rounds;
				gameTitle.appendChild(s1);
				gameTitle.appendChild(s2);
				gameTitle.appendChild(s3);
			}
		}

		// Create an entry for each team
		let gameTeams = document.getElementById("gameTeams")!;
		gameTeams.innerHTML = "";
		for (let team = 0; team < num_teams; team++) {
			let plrs = this.game.get_players_of_team(team);

			let ele = document.createElement("div");

			for (const [i, pid] of plrs.entries()) {
				let s = document.createElement("span");
				s.setAttribute("text", `short_player${pid}`);
				s.textContent = "???";
				ele.appendChild(s);
				if (i + 1 < plrs.length) {
					let plus = document.createElement("span");
					plus.textContent = " + ";
					ele.appendChild(plus);
				}
			}

			let colon = document.createElement("span");
			colon.textContent = ": ";
			ele.appendChild(colon);

			let pts = document.createElement("span");
			pts.textContent = "0";
			pts.setAttribute("text", `points_team${team}`);
			ele.appendChild(pts);

			let gainpoints = document.createElement("span");
			gainpoints.innerHTML = ` (<span text="gainpoints_team${team}"></span>)`;
			ele.appendChild(gainpoints);

			if (must_bid(setting)) {
				let bid = document.createElement("span");
				bid.innerHTML = ` [<span text="target_team${team}"></span>]`;
				ele.appendChild(bid);
			}

			gameTeams.appendChild(ele);
		}
	}

	// ===== Updates =====

	/// Indicate the show on the Turnindicator (these are the shows
	/// you, the player, show.)
	indicateShow(show: Show) {
		let ele = show_to_ele(show);
		let showstr = JSON.stringify(show);

		document.getElementById("showqueue")?.appendChild(ele);
		this.shown.add(showstr);
	}

	setShowMessage(shows: Show[], plr: PlayerID) {
		let rows = document.createElement("div");
		rows.style.display = "flex";
		rows.style.flexDirection = "column";

		// Display each show on a new row
		for (let show of shows) rows.appendChild(show_to_ele(show));

		// Display with longer delay
		this.players.setMessage(rows, plr, 15000);
	}

	gameMessage(msg: string | undefined, plr: PlayerID) {
		if (msg === undefined) return;

		this.players.setMessage(msg, plr);
	}

	startAnnounce() {
		let can_pass = this.game.can_pass(this.player_id);

		this.updateAnnounce();

		announceWindow.classList.remove("Misere");
		announceWindow.classList.remove("Joker");
		this.joker_id = undefined;

		let passButton = announceWindow.querySelector("#passButton") as HTMLElement;
		if (passButton) setVisibility(passButton, can_pass);
		announceWindow.style.display = "block";
	}
	closeAnnounceWindow() {
		announceWindow.style.display = "none";
	}

	openSummary() {
		document.getElementById("roundWindow")!.style.display = "block";
	}

	openEndwindow() {
		this.hand.clear();
		this.updateCurrent(undefined);

		let teams = this.game.rank_teams();
		let container = document.getElementById("endTeams")!;

		container.innerHTML = "";

		for (let i = 0; i < teams.length; ++i) {
			let team_id = teams[i];
			let points = this.game.teams[team_id].points;

			let place = i + 1;
			let plr_ids = Array.from(this.game.get_players_of_team(team_id));

			// Update the title
			if (plr_ids.includes(this.player_id)) {
				let endResult = document.getElementById("endResult");
				if (endResult) endResult.textContent = "Du bist " + place + ". Platz!";
			}

			let name = plr_ids.map((pid) => this.player_names.get(pid) || "???").join(", ");
			let title = place + ". " + name + " (" + points + ")";

			let ele = document.createElement("h" + place);
			ele.textContent = title;
			container.appendChild(ele);
		}

		document.getElementById("endWindow")!.style.display = "flex";
	}

	openBidWindow(value: number = 0) {
		let bidWindow = document.getElementById("bidWindow")!;

		let input = bidWindow.querySelector("#bidInput") as HTMLInputElement;
		input.value = String(value);

		bidWindow.style.display = "block";
	}

	// Update methods (only updates the UI)

	updateSummary() {
		roundSummary.innerHTML = "";

		let last_team = this.game.players[this.game.current_player].team_id;
		let match_team = undefined;
		if (this.game.teams[last_team].won.len() == this.game.cards_distributed())
			match_team = last_team;

		if (this.game.ruleset.misere) {
			last_team = (last_team + 1) % this.game.teams.length;
			if (match_team !== undefined) match_team = last_team;
		}

		for (let team_id = 0; team_id < this.game.teams.length; ++team_id) {
			let team = this.game.teams[team_id];

			let is_last_team = team_id === last_team;
			let has_match = team_id === match_team;

			let bef = team.points;

			let plr_id = Array.from(this.game.get_players_of_team(team_id));
			let plrs = plr_id.map((id) => this.player_names.get(id)?.substring(0, 3) || "???");

			let ele = document.createElement("div");
			ele.className = "SummaryTeam";
			ele.innerHTML = `
				<div class="SummaryStats">
					<div style="font-size: 2em;" class="names"></div>
					<div><a style="float: left;">Beginn</a> <a style="float: right;">${bef}</a></div>
					<div class="mods"></div>
					<div>----------</div>
					<div style="font-size: 1.5em;">
						<a style="float: left;">Endstand</a> <a style="float: right;" class="result"></a>
					</div>
				</div>
			`;

			ele.querySelector(".names")!.textContent = plrs.join(" & ");

			let ele_gain = (title: string, points: number | string) => {
				let row = document.createElement("div");
				let title_a = document.createElement("a");
				title_a.style.float = "left";
				title_a.textContent = title;

				let plus = ["", "+"][+(typeof points === "number" && points > 0)];
				let points_a = document.createElement("a");
				points_a.style.float = "right";
				points_a.textContent = plus + points;

				row.appendChild(title_a);
				row.appendChild(points_a);
				return row;
			};

			let evaltype = this.game.setting.point_eval;

			let mods = ele.querySelector(".mods")!;

			let list: [string, number, boolean][] = [];

			let team_announced = this.game.players[this.game.get_announcing_player()].team_id;
			let skip_points = this.game.setting.points_only_announcer && team_announced != team_id;

			if (!skip_points) {
				let mult = this.game.get_multiplier();
				let lastp = this.game.setting.last_points * mult;
				let matchp = this.game.setting.match_points * mult;

				let won_points = team.won_points;
				if (is_last_team) won_points -= lastp;
				if (has_match) won_points -= matchp;

				list.push(["Stich", won_points, true]);
				if (is_last_team) list.push(["Letzter Stich", lastp, true]);
				if (has_match) list.push(["Match", matchp, true]);

				let include_shows = true;
				let include_marriage = true;
				if (typeof evaltype === "object" && "Difference" in evaltype) {
					let data = evaltype.Difference;

					include_shows = data.include_shows;
					include_marriage = data.include_marriage;
				}

				list.push(["Weis", team.show_points, include_shows]);
				list.push(["Stöck", team.marriage_points, include_marriage]);

				let total = 0;
				let diff_total = 0;

				for (let item of list) {
					let [ident, points, in_diff] = item;

					if (points === 0) continue;

					mods.appendChild(ele_gain(ident, points));

					if (in_diff) diff_total += points;
					else total += points;
				}

				let after = 0;
				if (evaltype === "Add") {
					after = bef + total + diff_total;
				} else if ("Difference" in evaltype) {
					let data = evaltype.Difference;

					let target = team.target;
					if (target === undefined) target = 0;

					let diff = Math.abs(diff_total - target);

					after = bef + diff + total;

					let extra_win = diff == 0 && (team.won.len() != 0 || !data.needs_win);
					if (extra_win) {
						mods.appendChild(ele_gain("Extrapunkte", data.zero_diff_points));
						after += data.zero_diff_points;
					}

					let text = `| ${diff_total}-${team.target} | = ${diff}`;
					mods.appendChild(ele_gain("Differenz", text));
				}

				ele.querySelector(".result")!.textContent = String(after);
			} else {
				ele.querySelector(".result")!.textContent = String(bef);
			}

			let cardlist = document.createElement("div");
			cardlist.classList.add("SummaryCards");

			// TODO remove these magic numbers
			for (let color = 0; color < 4; color++) {
				let div = document.createElement("div");
				for (let num = 0; num < 9; num++) {
					let card = { color: color, number: num } as Card;
					let cardEle = get_card_ele(card);

					if (!team.won.contains(card)) cardEle.style.filter = "brightness(50%)";
					div.appendChild(cardEle);
				}
				cardlist.appendChild(div);
			}
			ele.appendChild(cardlist);

			roundSummary.appendChild(ele);
		}
	}

	updateName(player_id: PlayerID, name?: string) {
		if (name !== undefined) this.player_names.set(player_id, name);

		let pname = this.player_names.get(player_id) || "";
		let shortname = pname.substring(0, 3) || "???";

		document
			.querySelectorAll(`*[text="player${player_id}"]`)
			.forEach((el) => (el.textContent = pname));
		document
			.querySelectorAll(`*[text="short_player${player_id}"]`)
			.forEach((el) => (el.textContent = shortname));
	}

	updateNames() {
		for (let i = 0; i < this.game.players.length; ++i) this.updateName(i);
	}

	updateHand(hand?: Cardset) {
		if (hand) this.newcards = hand;
		if (this.lock_updates) return;

		if (this.newcards) {
			let cards = this.newcards.as_vec();
			this.hand.setCards(cards);
			this.newcards = undefined;
		}
	}

	updatePoints() {
		if (this.lock_updates) return;

		this.game.teams.map((team, idx) => {
			let gain = team.won_points + team.show_points + team.marriage_points;

			document
				.querySelectorAll(`*[text="points_team${idx}"]`)
				.forEach((el) => (el.textContent = String(team.points)));
			document
				.querySelectorAll(`*[text="wonpoints_team${idx}"]`)
				.forEach((el) => (el.textContent = String(team.won_points)));
			document
				.querySelectorAll(`*[text="showpoints_team${idx}"]`)
				.forEach((el) => (el.textContent = String(team.show_points)));
			document
				.querySelectorAll(`*[text="gainpoints_team${idx}"]`)
				.forEach((el) => (el.textContent = String(gain)));

			let target = team.target;
			if (target == I32_MIN) target = 0;

			document
				.querySelectorAll(`*[text="target_team${idx}"]`)
				.forEach((el) => (el.textContent = String(target)));
		});
	}

	updateOnturn(on_turn?: boolean) {
		if (this.lock_updates) return;

		let is_on_turn = this.player_id == this.game.current_player && !this.game.should_end();
		if (on_turn !== undefined) is_on_turn = on_turn;

		if (is_on_turn) {
			if (!this.game.is_announced()) {
				this.hand.setLegality(() => true);
				this.startAnnounce();
				return;
			}

			if (this.game.is_biding()) {
				this.hand.setLegality(() => true);

				let team = this.game.players[this.player_id].team_id;
				let target = this.game.teams[team].target;

				if (target == I32_MIN) target = 0;

				this.openBidWindow(target);
				return;
			}

			this.hand.selectMode(false);

			let cardset = Cardset.from_list(this.hand.getCards());
			this.hand.setLegality((card: Card) => this.game.is_legal_card(cardset, card));

			let can_show = this.game.get_turn() == 0 && this.game.setting.allow_shows;
			let showButton = document.getElementById("showButton")!;
			if (can_show) showButton.style.display = "block";
			else showButton.style.display = "none";

			let showqueue = document.getElementById("showqueue")!;
			showqueue.innerHTML = "";
			document.getElementById("turnindicator")!.style.display = "block";
		} else {
			document.getElementById("turnindicator")!.style.display = "none";
			document.getElementById("showButton")!.style.display = "none";
			this.hand.setIllegal();
		}
	}

	updateRoundDetails() {
		if (this.lock_updates) return;

		let ruleset = this.game.ruleset;
		let announced = this.game.is_announced();
		let passes = this.game.passed;

		let joker = this.game.joker;

		let pt_id = get_playtype_id(ruleset.playtype);
		let rt_id = get_playtype_id(ruleset.active);

		// display the main playtype
		let title = get_pt_name(ruleset.playtype, ruleset.misere) || "";
		let mult = 1;
		if (announced) mult = this.game.get_multiplier();

		if (joker !== undefined) {
			let ann = this.game.setting.announce;

			let mult = null;
			if (typeof ann === "object") mult = ann.Onetime.jokers[joker].multiplier;
		}

		if (mult !== 1) {
			title = `${title} (${mult}x)`;
		}

		let namePT = document.getElementById("namePT")!;
		namePT.textContent = title;
		setVisibility(namePT, announced);
		namePT.setAttribute("text", `pt${pt_id}`);

		let roundPT = document.getElementById("roundPT")!;
		setVisibility(roundPT, announced);

		let src = get_pt_img_path(ruleset.playtype);
		if (src) {
			roundPT.setAttribute("src", src);
			setVisibility(roundPT, announced);
			roundPT.setAttribute("imgsrc", `pt${pt_id}`);
		}

		let hasRT = !objEquals(ruleset.playtype, ruleset.active);
		let rt = document.getElementById("roundRT")!;
		setVisibility(rt, hasRT && announced);

		// Handle Ruletype (if it differs the playtype)
		let RTsrc = get_pt_img_path(ruleset.active);
		if (RTsrc && hasRT) {
			rt.setAttribute("src", RTsrc);
			rt.setAttribute("imgsrc", `pt${rt_id}`);
		}

		// Handle Misere/Pass
		let roundMisere = document.getElementById("roundMisere")!;
		setVisibility(roundMisere, ruleset.misere && announced);

		let roundDetails = document.getElementById("roundDetails")!;
		roundDetails.classList.toggle("Joker", typeof joker === "number");
		roundDetails.classList.toggle("Misere", ruleset.misere);

		let roundPass = document.getElementById("roundPass")!;
		setVisibility(roundPass, passes > 0);
	}

	updateRound() {
		if (this.lock_updates) return;

		document
			.querySelectorAll('*[text="game_rounds"]')
			.forEach((el) => (el.textContent = String(this.game.round + 1)));
	}

	updateCurrent(player_id?: PlayerID) {
		if (this.lock_updates) return;
		this.players.setCurrent(player_id);
	}

	showInfo(info?: string) {
		let infoWindow = document.getElementById("infoWindow")!;
		infoWindow.textContent = info || "";
	}

	is_window_open(): boolean {
		let open = false;
		document.querySelectorAll(".Window").forEach((ele) => {
			if (getComputedStyle(ele).display !== "none") {
				open = true;
			}
		});
		return open;
	}
}
