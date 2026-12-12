<script lang="ts">
/**
 * One schema-driven setting as a settings row. Booleans get the switch;
 * strings and numbers a text/number input. Values live in the settings
 * store's moduleConfig, so a row written here is the same record the old
 * Modules form wrote — existing installs keep their values.
 */
import { settings } from '../../stores/settings.svelte';
import type { ModuleSettingSchema } from '../../modules/types';
import Toggle from './Toggle.svelte';
import SettingRow from './SettingRow.svelte';

let { moduleId, schema }: { moduleId: string; schema: ModuleSettingSchema } = $props();

/** What the number field shows while typing: the store only takes valid
 *  numbers, so without a draft a cleared field would keep showing the stale
 *  stored value next to an empty box. null = show the stored value. */
let draft = $state<string | null>(null);

function onToggle(value: boolean): void {
	settings.setModuleValue(moduleId, schema.key, value);
}

function onInput(e: Event): void {
	const raw = (e.currentTarget as HTMLInputElement).value;
	if (schema.type === 'number') {
		draft = raw;
		// Number('') is 0, not NaN: an emptied field must keep the last value
		// instead of silently zeroing the setting.
		if (raw.trim() === '') return;
		const n = Number(raw);
		if (Number.isNaN(n)) return; // ignore invalid input until it is valid
		settings.setModuleValue(moduleId, schema.key, n);
		return;
	}
	settings.setModuleValue(moduleId, schema.key, raw);
}

function onBlur(): void {
	// An emptied or invalid field snaps back to the stored value instead of
	// showing a state that was never saved.
	draft = null;
}

function currentValue(): string | boolean | number {
	return settings.getModuleValue(moduleId, schema.key, schema.default);
}
</script>

<SettingRow label={schema.label} hint={schema.description}>
	{#if schema.type === 'boolean'}
		<Toggle checked={currentValue() === true} onchange={onToggle} label={schema.label} />
	{:else}
		<input
			type={schema.type === 'number' ? 'number' : 'text'}
			value={schema.type === 'number' ? (draft ?? String(currentValue())) : String(currentValue())}
			oninput={onInput}
			onblur={onBlur}
		/>
	{/if}
</SettingRow>