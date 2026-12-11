<script lang="ts">
/**
 * MCP servers in the settings. Variables and headers go to the key store
 * (key `mcp:<name>`), never into mcp.json; they cannot be read back here.
 */
import { onMount } from 'svelte';
import { invoke } from '@tauri-apps/api/core';
import { keySave, keyDelete, keyPresent } from '../ipc';
import { t } from '../i18n';

interface Server {
	name: string;
	enabled: boolean;
	kind: 'stdio' | 'http';
	command: string;
	args: string[];
	url: string;
}
interface Status {
	name: string;
	running: boolean;
	tools: string[];
	error: string | null;
}
interface Row extends Server {
	argsText: string;
	secretsText: string;
	hasSecrets: boolean;
}

let rows = $state<Row[]>([]);
let status = $state<Record<string, Status>>({});
let busy = $state(false);
let message = $state('');

async function load(): Promise<void> {
	const config = await invoke<{ servers: Server[] }>('mcp_config');
	rows = await Promise.all(
		config.servers.map(async (s) => ({
			...s,
			argsText: s.args.join('\n'),
			secretsText: '',
			hasSecrets: await keyPresent(`mcp:${s.name}`).catch(() => false)
		}))
	);
}
onMount(() => void load());

function add(): void {
	rows.push({
		name: '',
		enabled: true,
		kind: 'stdio',
		command: '',
		args: [],
		url: '',
		argsText: '',
		secretsText: '',
		hasSecrets: false
	});
}

function parseSecrets(text: string): Record<string, string> | null {
	const map: Record<string, string> = {};
	for (const line of text.split('\n')) {
		const trimmed = line.trim();
		if (!trimmed) continue;
		const sep = trimmed.search(/[=:]/);
		if (sep < 1) return null;
		map[trimmed.slice(0, sep).trim()] = trimmed.slice(sep + 1).trim();
	}
	return map;
}

async function save(): Promise<void> {
	busy = true;
	message = '';
	try {
		const servers: Server[] = rows.map((r) => ({
			name: r.name.trim(),
			enabled: r.enabled,
			kind: r.kind,
			command: r.command.trim(),
			args: r.argsText
				.split('\n')
				.map((a) => a.trim())
				.filter(Boolean),
			url: r.url.trim()
		}));
		for (const r of rows) {
			if (!r.secretsText.trim()) continue;
			if (!parseSecrets(r.secretsText)) {
				message = t('mcp.badSecrets').replace('{name}', r.name);
				return;
			}
		}
		await invoke('mcp_config_save', { config: { servers } });
		for (const r of rows) {
			const secrets = parseSecrets(r.secretsText);
			if (r.secretsText.trim() && secrets) {
				await keySave(`mcp:${r.name.trim()}`, JSON.stringify(secrets));
				r.secretsText = '';
				r.hasSecrets = true;
			}
		}
		await check();
	} catch (err) {
		message = String(err);
	} finally {
		busy = false;
	}
}

async function remove(index: number): Promise<void> {
	const [gone] = rows.splice(index, 1);
	if (gone.name && gone.hasSecrets) await keyDelete(`mcp:${gone.name}`).catch(() => {});
	await save();
}

async function forget(row: Row): Promise<void> {
	await keyDelete(`mcp:${row.name}`).catch(() => {});
	row.hasSecrets = false;
}

async function check(): Promise<void> {
	busy = true;
	try {
		const list = await invoke<Status[]>('mcp_status');
		status = Object.fromEntries(list.map((s) => [s.name, s]));
	} finally {
		busy = false;
	}
}
</script>

<h2>{t('mcp.title')}</h2>

{#each rows as row, i (i)}
	<section class="server">
		<header>
			<input class="name" type="text" spellcheck="false" placeholder={t('mcp.name')} bind:value={row.name} />
			<span class="select-wrap">
				<select bind:value={row.kind}>
					<option value="stdio">{t('mcp.kindStdio')}</option>
					<option value="http">{t('mcp.kindHttp')}</option>
				</select>
			</span>
			<label class="toggle">
				<input type="checkbox" bind:checked={row.enabled} />
				<span>{row.enabled ? t('settings.active') : t('settings.inactive')}</span>
			</label>
			<button type="button" class="remove" onclick={() => remove(i)}>{t('mcp.remove')}</button>
		</header>
		{#if row.kind === 'stdio'}
			<div class="field">
				<label for="mcp-cmd-{i}">{t('mcp.command')}</label>
				<input id="mcp-cmd-{i}" type="text" spellcheck="false" placeholder="npx" bind:value={row.command} />
			</div>
			<div class="field">
				<label for="mcp-args-{i}">{t('mcp.args')}</label>
				<textarea id="mcp-args-{i}" rows="2" spellcheck="false" bind:value={row.argsText}></textarea>
			</div>
		{:else}
			<div class="field">
				<label for="mcp-url-{i}">{t('mcp.url')}</label>
				<input id="mcp-url-{i}" type="text" spellcheck="false" placeholder="https://" bind:value={row.url} />
			</div>
		{/if}
		<div class="field">
			<label for="mcp-sec-{i}">{row.kind === 'stdio' ? t('mcp.env') : t('mcp.headers')}</label>
			<textarea
				id="mcp-sec-{i}"
				rows="2"
				spellcheck="false"
				autocomplete="off"
				placeholder={row.hasSecrets ? t('mcp.secretsKept') : 'NAME=…'}
				bind:value={row.secretsText}
			></textarea>
			{#if row.hasSecrets}
				<button type="button" class="link" onclick={() => forget(row)}>{t('mcp.forget')}</button>
			{/if}
		</div>
		{#if status[row.name]}
			{@const s = status[row.name]}
			<p class="state" class:bad={!!s.error}>
				{#if s.running}
					{t('mcp.running').replace('{n}', String(s.tools.length))}
					{#if s.tools.length}<span class="tools">{s.tools.join(', ')}</span>{/if}
				{:else if s.error}
					{s.error}
				{:else}
					{t('settings.inactive')}
				{/if}
			</p>
		{/if}
	</section>
{/each}

<div class="actions">
	<button type="button" onclick={add}>{t('mcp.add')}</button>
	<button type="button" class="primary" disabled={busy} onclick={save}>{t('mcp.save')}</button>
	{#if message}<span class="bad">{message}</span>{/if}
</div>

<style>
	.server {
		border: 1px solid var(--border);
		border-radius: 8px;
		padding: 12px;
		margin-bottom: 12px;
	}
	header {
		display: flex;
		gap: 8px;
		align-items: center;
		margin-bottom: 10px;
	}
	.name {
		flex: 1;
		min-width: 0;
	}
	.field {
		display: flex;
		flex-direction: column;
		gap: 4px;
		margin-bottom: 10px;
	}
	.field label {
		font-size: 12px;
		color: var(--fg-muted);
	}
	textarea {
		font-family: Consolas, monospace;
		font-size: 12px;
		resize: vertical;
	}
	.toggle {
		display: flex;
		align-items: center;
		gap: 6px;
		width: 90px;
		font-size: 12px;
	}
	.remove {
		font-size: 12px;
	}
	.link {
		align-self: flex-start;
		padding: 0;
		border: none;
		background: none;
		font-size: 12px;
		color: var(--accent);
	}
	.state {
		margin: 0;
		font-size: 12px;
		color: var(--fg-muted);
	}
	.tools {
		display: block;
		margin-top: 2px;
	}
	.bad {
		color: var(--danger, #d9534f);
	}
	.actions {
		display: flex;
		gap: 8px;
		align-items: center;
		margin-bottom: 12px;
	}
</style>
