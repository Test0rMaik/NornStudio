/** System notifications, for what happens while the user is elsewhere. */
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow, UserAttentionType } from '@tauri-apps/api/window';
import { settings } from './stores/settings.svelte';

export function notifyAway(title: string, body: string): void {
	if (!settings.notifications || document.hasFocus()) return;
	const ignore = (): void => {
		// A missing notification must never disturb a turn.
	};
	void invoke('plugin:notification|notify', { options: { title, body } }).catch(ignore);
	try {
		void getCurrentWindow().requestUserAttention(UserAttentionType.Informational).catch(ignore);
	} catch {
		ignore();
	}
}
