import init, {
	Card,
	Preset,
	Setting,
	get_gamesettingform,
	get_num_playtypes,
	get_presets,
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

		// There's no view for spectators yet
		const is_full = room.players.length >= room.max_players;
		if (!is_full) ele.append(join);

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

function createPresetForm(preset: Preset): object {
	// Without teams, any number of players is possible
	const has_teams = preset.setting.team_choosing !== "None";
	if (has_teams) return { "#name": preset.name, "#type": "none" };

	return {
		"#name": preset.name,
		"#type": {
			num_players: {
				"#type": "int",
				"#default": preset.setting.num_players,
				"#name": "Anzahl Spieler",
			},
		},
	};
}

/// Convert the result of the form to a setting
function getSelectedSetting(result: any, presets: Preset[]): undefined | Setting {
	// Options without any fields only return their name
	const [name, values] = typeof result === "string" ? [result, {}] : Object.entries(result)[0];
	if (name === "custom") return values as Setting;

	const preset = presets.find((preset) => preset.name === name);
	if (preset === undefined) return undefined;

	return { ...preset.setting, ...(values as Partial<Setting>) };
}

function createGameSettingForm(presets: Preset[]) {
	let formdata = JSON.parse(get_gamesettingform());

	add_custom_type("Card", card_form);

	formdata["#title"] = "Spieleinstellungen";
	formdata["playtype"]["#type"]["#movable"] = false;
	formdata["playtype"]["#type"]["#size"] = get_num_playtypes();
	formdata["playtype"]["#type"]["#name_handler"] = get_pt_name;

	formdata["point_recv_order"]["#type"]["#size"] = 4;
	formdata["point_recv_order"]["#type"]["#moveable"] = true;

	const preset_forms = presets.map((preset) => [preset.name, createPresetForm(preset)]);
	const entire_form = {
		"#option": true,
		...Object.fromEntries(preset_forms),
		custom: {
			"#name": "Benutzerdefiniert",
			"#type": formdata,
		},
	};

	let form = createForm(entire_form, "Spielregeln");

	const default_preset = presets[0];
	form.set({ custom: default_preset.setting });
	form.set(default_preset.name);

	return form;
}

const settings = getEle("settings");
const settingInfo = getEle("settingInfo");
const gameSettings = getEle("gameSettings");
const createRoom = getEle("createRoom");
const manualRoomEnter = getEle<HTMLButtonElement>("manualRoomEnter");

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

	const presets = get_presets();
	const gameForm = createGameSettingForm(presets);

	if (gameForm.ele) gameSettings.append(gameForm.ele);
	createRoom.addEventListener("click", async () => {
		const data = getSelectedSetting(gameForm.get(), presets);

		let response = await request_room(URL, data);

		if (response.status === 200) {
			let room_id = await response.text();
			enter_room(room_id);
		} else {
			const reason = await response.text();
			settingInfo.textContent = `Der Raum konnte nicht erstellt werden: ${reason}`;
		}
	});
	manualRoomEnter.form?.addEventListener("submit", (e) => {
		// Otherwise, the form reloads the page instead of entering the room
		e.preventDefault();
		enter_room(getEle<HTMLInputElement>("roomInput").value);
	});

	update_rooms();
};
