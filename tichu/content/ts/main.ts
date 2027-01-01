import { load_client_setting } from "./clientsetting.js";
import { Main } from "./game.js";
import init from "../pkg/tichu_game.js";
import { createEle, setTextOf } from "./dom.js";
import { determine_ws_url, DEV_MODE, getEle, ROOM_ID } from "./utility.js";
import { get_setting_form, save_tichu_setting } from "./tichusettings.js";

const WS_URL = `${determine_ws_url(7998)}/${ROOM_ID}`;

// ---

const SettingWindow = getEle("settingsWindow");

function setupSettings() {
	let form = get_setting_form();
	if (!form.ele) return;

	getEle("settings").append(form.ele);
	// Save it immediately, so it already applies to the current game
	form.ele.addEventListener("change", () => save_tichu_setting(form.get()));

	let toggle = () => {
		let visible = getComputedStyle(SettingWindow).display !== "none";
		SettingWindow.style.display = visible ? "none" : "flex";
	};

	let button = createEle("img", "ActionButton");
	button.src = "img/settings.svg";
	button.addEventListener("click", toggle);

	SettingWindow.querySelectorAll("#closeSettings").forEach((ele) => {
		ele.addEventListener("click", toggle);
	});

	getEle("botleftbuttons").append(button);
}

/// Ask for the microphone and connect to the other players
async function setupVoiceChat(main: Main) {
	let response = await fetch("turn_credentials.json");
	let cred = await response.json();

	await main.comm.init_rtc(cred.username, cred.password, (ice, id) =>
		main.wshandler.sendICECandidate(ice, id),
	);
	main.wshandler.rtc_start();

	getEle("botrightbuttons").append(main.comm.createMicbutton());
}

// ---

window.onload = async () => {
	await init();

	let setting = load_client_setting();
	let main = new Main(WS_URL, setting);

	try {
		main.comm.initChat((msg) => main.wshandler.sendChatmessage(msg));
		getEle("botrightbuttons").append(main.comm.createChatbutton());
	} catch (e) {
		console.error(e);
	}

	// The server ignores the voice chat of spectators
	if (setting.allow_rtc) main.oninit_callback = () => setupVoiceChat(main);

	setupSettings();

	if (ROOM_ID) setTextOf("room_id", ROOM_ID);
	if (DEV_MODE) console.log("Started WS");
};
