import init, {
	Card,
	get_gamesettingform,
	get_num_playtypes,
	playtype_from_id,
	setting_coiffeur,
	setting_molotow,
	setting_schieber,
} from "../pkg/jasshaus_game.js";
import { get_card_ele, get_pt_name } from "./jass.js";
import { add_custom_type, createForm } from "./formcreator.js";
import { get_setting_form, save_jass_setting } from "./jasssettings.js";
import { get_client_settings, getClientSettingForm, save_client_setting } from "./clientsetting.js";
import { construct_fetch_url, enter_room, get_rooms, request_room } from "./roomfinder.js";
import { getEle } from "./utility.js";

const URL = construct_fetch_url(7999);

async function update_rooms() {
	let roomsEle = getEle("rooms");
	let rooms = undefined;

	try {
		rooms = await get_rooms(URL);
	} catch (e) {
		roomsEle.textContent = "Could not connect to server!";
		roomsEle.classList.add("Error");
		return;
	}

	// TODO: Remove any here
	let eles: [HTMLDivElement] = rooms.map((room: any) => {
		let ele = document.createElement("div");
		ele.classList.add("Room");

		let title = document.createElement("h2");
		let ratio = `${room.players.length}/${room.max_players}`;
		title.textContent = `Raum ${room.id} (${ratio})`;

		let names = document.createElement("p");
		names.textContent = room.players.join(", ");

		let join = document.createElement("button");
		join.textContent = "Beitreten";
		join.onclick = () => enter_room(room.id);

		ele.append(title);
		ele.append(names);
		ele.append(join);

		return ele;
	});

	roomsEle.classList.remove("Error");
	if (eles.length > 0) roomsEle.replaceChildren(...eles);
	else roomsEle.textContent = "No open room found.";
}

// Returns a Form where you can choose a card
function card_form() {
	let cur_col: number = 0;
	let cur_num: number = 0;

	let grid: any = [];

	let set = (col: number, num: number) => {
		grid[cur_col][cur_num].classList.remove("Selected");
		grid[col][num].classList.add("Selected");
		cur_col = col;
		cur_num = num;
	};

	let ele = document.createElement("div");
	ele.classList.add("CardGrid");
	for (let color = 0; color < 4; color++) {
		let div = document.createElement("div");
		grid.push([]);

		for (let num = 0; num < 9; num++) {
			let card = { color: color, number: num } as Card;
			let cardEle = get_card_ele(card);

			cardEle.addEventListener("click", () => set(color, num));

			div.appendChild(cardEle);
			grid[color].push(cardEle);
		}
		ele.appendChild(div);
	}

	return {
		ele: ele,
		get: () => {
			return { color: cur_col, number: cur_num };
		},
		set: (val: any) => set(val.color, val.number),
	};
}

export function createGameSettingForm(): object {
	let formdata = JSON.parse(get_gamesettingform());

	add_custom_type("Card", card_form);

	formdata["#title"] = "Spieleinstellungen";
	formdata["playtype"]["#type"]["#movable"] = false;
	formdata["playtype"]["#type"]["#size"] = get_num_playtypes();
	formdata["playtype"]["#type"]["#name_handler"] = get_pt_name;

	formdata["point_recv_order"]["#type"]["#size"] = 4;
	formdata["point_recv_order"]["#type"]["#moveable"] = true;

	let entire_form = {
		"#option": true,
		classic: {
			"#name": "Klassisch",
			"#type": "none",
		},
		molotow: {
			"#name": "Molotow",
			"#type": {
				num_players: {
					"#type": "int",
					"#default": 4,
					"#name": "Anzahl Spieler",
				},
			},
		},
		coiffeur: {
			"#name": "Coiffeur",
			"#type": "none",
		},
		custom: {
			"#name": "Benutzerdefiniert",
			"#type": formdata,
		},
	};

	let form = createForm(entire_form, "Spielregeln");

	form.set({ custom: setting_schieber() });
	form.set("classic");

	return form;
}

const settings = getEle("settings");
const settingInfo = getEle("settingInfo");
const gameSettings = getEle("gameSettings");
const createRoom = getEle("createRoom");
const manualRoomEnter = getEle("manualRoomEnter");

window.onload = async () => {
	await init(); // init WASM

	let client = getClientSettingForm();
	client.set(get_client_settings());

	let game = get_setting_form();

	window.onbeforeunload = () => {
		save_client_setting(client.get());
		save_jass_setting(game.get());
	};

	if (client.ele) settings.append(client.ele);
	if (game.ele) settings.append(game.ele);

	let gameForm: any = createGameSettingForm();

	gameSettings.append(gameForm.ele);
	createRoom.addEventListener("click", async () => {
		let result = gameForm.get();

		let data;
		if (result === "classic") data = setting_schieber();
		if (result === "coiffeur") data = setting_coiffeur();
		if (result.hasOwnProperty("molotow")) {
			data = setting_molotow();
			data["num_players"] = result["molotow"]["num_players"];
			console.log(data);
		}
		if (result.hasOwnProperty("custom")) data = result["custom"];

		let response = await request_room(URL, data);

		if (response.status === 200) {
			let room_id = await response.text();
			enter_room(room_id);
		} else {
			settingInfo.textContent =
				"An error occured while creating a room. Have you entered valid data?";
		}
	});
	manualRoomEnter.addEventListener("click", () => {
		let roomInput = document.getElementById("roomInput") as HTMLInputElement;
		let id = roomInput?.value;

		if (typeof id === "string" || typeof id === "number") {
			enter_room(id);
		}
	});

	update_rooms();
};
