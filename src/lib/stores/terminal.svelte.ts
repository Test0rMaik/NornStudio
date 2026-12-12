/**
 * The terminal panel: commands the model ran, with their output. Kept in
 * memory only, never written anywhere (user ask 2026-12-11).
 */
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export interface TerminalInfo {
	id: number;
	title: string;
	cwd: string;
	status: 'running' | 'exited' | 'stopped';
	code: number | null;
	started_ms: number;
}

/** Output kept per command in the panel. */
const MAX_CHARS = 256 * 1024;

class TerminalStore {
	list = $state<TerminalInfo[]>([]);
	output = $state<Record<number, string>>({});
	open = $state(false);
	activeId = $state<number | null>(null);
	private started = false;

	get running(): number {
		return this.list.filter((e) => e.status === 'running').length;
	}

	async init(): Promise<void> {
		if (this.started) return;
		this.started = true;
		await listen<TerminalInfo[]>('terminal://changed', (e) => this.setList(e.payload));
		await listen<{ id: number; text: string; reset_line: boolean }>('terminal://output', (e) => {
			const { id, text, reset_line } = e.payload;
			let out = this.output[id] ?? '';
			if (reset_line) out = out.slice(0, out.lastIndexOf('\n') + 1);
			out += text;
			if (out.length > MAX_CHARS) {
				const cut = out.indexOf('\n', out.length - MAX_CHARS);
				out = out.slice(cut < 0 ? out.length - MAX_CHARS : cut + 1);
			}
			this.output[id] = out;
		});
		this.setList(await invoke<TerminalInfo[]>('terminal_list'));
	}

	private setList(list: TerminalInfo[]): void {
		const known = new Set(this.list.map((e) => e.id));
		this.list = list;
		// The backend evicts finished commands past its cap; the panel drops
		// their output too instead of keeping every command it ever showed.
		const alive = new Set(list.map((e) => e.id));
		for (const key of Object.keys(this.output)) {
			const id = Number(key);
			if (!alive.has(id)) delete this.output[id];
		}
		for (const e of list) {
			if (!known.has(e.id) && this.output[e.id] === undefined) void this.load(e.id);
		}
		if (this.activeId === null || !list.some((e) => e.id === this.activeId)) {
			this.activeId = list.at(-1)?.id ?? null;
		} else {
			const newest = list.at(-1);
			if (newest && !known.has(newest.id) && known.size > 0) this.activeId = newest.id;
		}
	}

	private async load(id: number): Promise<void> {
		const text = await invoke<string>('terminal_output', { id });
		if (this.output[id] === undefined || this.output[id].length < text.length) {
			this.output[id] = text;
		}
	}

	stop(id: number): void {
		void invoke('terminal_stop', { id });
	}

	close(id: number): void {
		delete this.output[id];
		void invoke('terminal_close', { id });
	}
}

export const terminal = new TerminalStore();
