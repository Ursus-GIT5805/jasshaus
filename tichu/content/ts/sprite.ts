import { setVisible } from "./dom.js";

/// An image with all frames of an animation side by side
export interface SpriteSheet {
	src: string;
	/// At least 2
	num_frames: number;
	/// Of the entire animation in ms
	duration: number;
}

/// Plays an animation once from the beginning and hides it afterwards
export class SpritePlayer {
	ele: HTMLElement;
	sheet: SpriteSheet;
	animation_opt: undefined | Animation = undefined;

	constructor(ele: HTMLElement, sheet: SpriteSheet) {
		this.ele = ele;
		this.sheet = sheet;

		// Load it in advance, so there's no delay when it's played
		const img = new Image();
		img.onload = () => this.setup(img);
		img.src = sheet.src;
	}

	/// Make the element as wide as a single frame
	private setup(img: HTMLImageElement) {
		const { num_frames } = this.sheet;
		const frame_width = img.naturalWidth / num_frames;

		this.ele.style.aspectRatio = `${frame_width} / ${img.naturalHeight}`;
		this.ele.style.backgroundImage = `url("${img.src}")`;
		this.ele.style.backgroundSize = `${num_frames * 100}% 100%`;
	}

	play() {
		const { num_frames, duration } = this.sheet;

		this.animation_opt?.cancel();
		setVisible(this.ele, true);

		// Jump from frame to frame instead of sliding over the image
		const animation = this.ele.animate(
			{ backgroundPositionX: ["0%", "100%"] },
			{ duration, easing: `steps(${num_frames}, jump-none)` },
		);
		animation.onfinish = () => setVisible(this.ele, false);
		this.animation_opt = animation;
	}
}
