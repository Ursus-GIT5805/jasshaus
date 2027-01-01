import { createForm } from "./formcreator.js";
import { get_client_settings, getClientSettingForm, save_client_setting } from "./clientsetting.js";
import { construct_fetch_url, enter_room, get_rooms, request_room } from "./roomfinder.js";

import init, { get_gamesettingform, get_presets, Preset, Setting } from "../pkg/tichu_game.js";
import { createEle } from "./dom.js";
import { get_setting_form, save_tichu_setting } from "./tichusettings.js";
import { getEle } from "./utility.js";

const URL = construct_fetch_url(7998);

function create_room_ele(room: any): HTMLElement {
	let ratio = `${room.players.length}/${room.max_players}`;
	let title = createEle("h2", "", `Room ${room.id} (${ratio})`);
	let names = createEle("p", "", room.players.join(", "));

	let join = createEle("button", "", "Enter");
	join.addEventListener("click", () => enter_room(room.id));

	let watch = createEle("button", "", "Watch");
	watch.addEventListener("click", () => enter_room(room.id, true));

	let join_row = createEle("p");
	const is_full = room.players.length >= room.max_players;
	if (!is_full) join_row.append(join);
	join_row.append(watch);

	let ele = createEle("div", "Room");
	ele.append(title, names, join_row);
	return ele;
}

async function update_rooms() {
	let container = getEle("rooms");
	let rooms: any = undefined;

	try {
		rooms = await get_rooms(URL);
	} catch (e) {
		container.textContent = "Could not connect to server!";
		container.classList.add("Error");
		return;
	}

	container.classList.remove("Error");
	if (rooms.length > 0) {
		container.replaceChildren(...rooms.map(create_room_ele));
	} else {
		container.textContent = "No open room found.";
	}
}

/// Convert the result of the form to a setting
function getSelectedSetting(result: any, presets: Preset[]): undefined | Setting {
	// Presets don't have any fields, so only their name is returned
	if (typeof result !== "string") return result.custom;

	return presets.find((preset) => preset.name === result)?.setting;
}

function createGameSettingForm(presets: Preset[]) {
	let formdata = JSON.parse(get_gamesettingform());

	const preset_forms = presets.map((preset) => [
		preset.name,
		{ "#name": preset.name, "#type": "none" },
	]);
	const entire_form = {
		"#option": true,
		...Object.fromEntries(preset_forms),
		custom: {
			"#name": "Custom",
			"#type": formdata,
		},
	};

	let form = createForm(entire_form, "Game Settings");

	const default_preset = presets[0];
	form.set({ custom: default_preset.setting });
	form.set(default_preset.name);

	return form;
}

window.onload = async () => {
	await init(); // init WASM

	let client = getClientSettingForm();
	client.set(get_client_settings());

	let game_settings = get_setting_form();

	window.onbeforeunload = () => {
		save_client_setting(client.get());
		save_tichu_setting(game_settings.get());
	};

	if (client.ele) getEle("settings").append(client.ele);
	if (game_settings.ele) getEle("settings").append(game_settings.ele);

	const presets = get_presets();
	const gameForm = createGameSettingForm(presets);

	if (gameForm.ele) getEle("gameSettings").append(gameForm.ele);
	getEle("createRoom").addEventListener("click", async () => {
		const data = getSelectedSetting(gameForm.get(), presets);

		let response = await request_room(URL, data);

		if (response.status === 200) {
			let room_id = await response.text();
			enter_room(room_id);
		} else {
			const reason = await response.text();
			getEle("settingInfo").textContent = `Could not create the room: ${reason}`;
		}
	});

	const room_input = getEle<HTMLInputElement>("roomInput");

	getEle("manualRoomEnter").addEventListener("click", () => enter_room(room_input.value));
	getEle("manualRoomWatch").addEventListener("click", () => enter_room(room_input.value, true));

	update_rooms();
};
