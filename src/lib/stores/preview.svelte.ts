/** The web preview beside the chat (see commands/preview.rs). */
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { ui } from './ui.svelte';

export interface PreviewState {
	open: boolean;
	url: string;
	title: string;
	loading: boolean;
	phone: boolean;
}

const WIDTH_KEY = 'norn.preview.width';

class PreviewStore {
	/** The panel is shown. */
	shown = $state(false);
	state = $state<PreviewState>({ open: false, url: '', title: '', loading: false, phone: false });
	frame = $state<{ src: string; width: number; height: number } | null>(null);
	/** Where the model clicks, in page pixels; `seq` counts the clicks. */
	pointer = $state<{ x: number; y: number; seq: number } | null>(null);
	width = $state(Number(localStorage.getItem(WIDTH_KEY)) || 560);
	private started = false;

	async init(): Promise<void> {
		if (this.started) return;
		this.started = true;
		await listen<PreviewState>('preview://state', (e) => {
			// The model opened a page: the user sees it right away.
			if (e.payload.open && !this.state.open) this.shown = true;
			this.state = e.payload;
			if (!e.payload.open) this.frame = null;
		});
		await listen<{ data: string; width: number; height: number }>('preview://frame', (e) => {
			this.frame = {
				src: `data:image/jpeg;base64,${e.payload.data}`,
				width: e.payload.width,
				height: e.payload.height
			};
		});
		await listen<{ x: number; y: number }>('preview://pointer', (e) => {
			this.pointer = { x: e.payload.x, y: e.payload.y, seq: (this.pointer?.seq ?? 0) + 1 };
		});
		const now = await invoke<PreviewState | null>('preview_status');
		if (now) this.state = now;
	}

	saveWidth(): void {
		localStorage.setItem(WIDTH_KEY, String(Math.round(this.width)));
	}

	async openUrl(url: string): Promise<void> {
		try {
			await invoke('preview_open', { url, root: ui.workspacePath });
		} catch (err) {
			ui.setStatus(String(err));
		}
	}

	nav(action: 'back' | 'forward' | 'reload'): void {
		invoke('preview_nav', { action }).catch((err: unknown) => ui.setStatus(String(err)));
	}

	device(phone: boolean): void {
		invoke('preview_device', { phone }).catch((err: unknown) => ui.setStatus(String(err)));
	}

	resize(width: number, height: number): void {
		void invoke('preview_resize', { width, height, scale: window.devicePixelRatio || 1 }).catch(
			() => {}
		);
	}

	input(event: Record<string, unknown>): void {
		void invoke('preview_input', { event }).catch(() => {});
	}

	/** Ends the browser and hides the panel. */
	close(): void {
		this.shown = false;
		void invoke('preview_close');
	}
}

export const preview = new PreviewStore();
