<!-- In-app folder/file picker (the permanent Linux dialog fix): a modal
     with a path bar, a directory browser over the `list_dir` IPC and a
     name field for save mode. Rendered once by the shell; the store
     (`pathPicker`) opens it and hands the result back. -->
<script lang="ts">
import { t } from '../i18n';
import { pathPicker } from '../stores/pathPicker.svelte';
import { listDir, type DirEntry } from '../ipc';
import { baseName, dirName, joinPath } from '../paths';
import { ui } from '../stores/ui.svelte';

const req = $derived(pathPicker.request);

let current = $state('');
let pathText = $state('');
let entries = $state<DirEntry[]>([]);
let selected = $state<string[]>([]);
let fileName = $state('');
let error = $state<string | null>(null);

/** One directory read per navigation; failures leave the list empty and
 *  say so instead of pretending the folder is empty. */
let navToken = 0;

async function goto(dir: string): Promise<void> {
	error = null;
	// Last navigation started wins: a slow listing must not overwrite a
	// newer one that lands first.
	const mine = ++navToken;
	try {
		const listing = await listDir(dir);
		if (mine !== navToken) return;
		let list = listing.entries;
		const filters = req?.filters;
		if (req?.mode === 'folder') {
			list = list.filter((e) => e.is_dir);
		} else if (filters && filters.length > 0) {
			list = list.filter(
				(e) =>
					e.is_dir ||
					filters.some((f) =>
						f.extensions.some((x) => e.name.toLowerCase().endsWith(`.${x.toLowerCase()}`))
					)
			);
		}
		list = [...list].sort(
			(a, b) => Number(b.is_dir) - Number(a.is_dir) || a.name.localeCompare(b.name)
		);
		entries = list;
		current = dir;
		pathText = dir;
	} catch {
		if (mine !== navToken) return;
		error = t('picker.unreadable');
	}
}

/** A new request resets the browser to its start folder. */
$effect(() => {
	const r = req;
	if (r === null) return;
	selected = [];
	fileName = r.mode === 'save' ? baseName(r.defaultPath ?? '') : '';
	const start = r.mode === 'save' ? dirName(r.defaultPath ?? '') : r.defaultPath ?? '';
	void goto(start !== '' && start !== '.' ? start : (ui.recentFolders[0] ?? '/'));
});

function clickEntry(e: DirEntry): void {
	if (e.is_dir) {
		void goto(e.path);
		return;
	}
	const r = req;
	if (r === null) return;
	if (r.multiple === true) {
		selected = selected.includes(e.path)
			? selected.filter((p) => p !== e.path)
			: [...selected, e.path];
	} else {
		choose(e.path);
	}
}

function choose(path: string): void {
	pathPicker.done(path);
}

function confirmFolder(): void {
	pathPicker.done(current);
}

function confirmOpen(): void {
	if (req?.multiple === true) {
		if (selected.length === 0) return;
		pathPicker.done([...selected]);
		return;
	}
	if (selected.length > 0) choose(selected[0]);
}

function confirmSave(): void {
	const name = fileName.trim();
	if (name === '') {
		error = t('picker.needName');
		return;
	}
	// A typed "/" would escape the current folder.
	if (name.includes('/')) {
		error = t('picker.badName');
		return;
	}
	pathPicker.done(joinPath(current, name));
}

function goUp(): void {
	const up = dirName(current);
	// '/' has no parent: dirName yields '' and list_dir would reject it.
	if (up === '' || up === current) return;
	void goto(up);
}

/** The path bar is an escape hatch: typed absolute folders navigate,
 *  relative ones resolve inside the current folder. */
function submitPath(): void {
	const typed = pathText.trim();
	if (typed === '') return;
	void goto(typed.startsWith('/') ? typed : joinPath(current, typed));
}

const chooseLabel = $derived(
	req === null ? '' : req.mode === 'save' ? t('picker.save') : req.mode === 'folder' ? t('picker.chooseFolder') : t('picker.choose')
);
</script>

<svelte:window
	onkeydown={(e: KeyboardEvent) => {
		if (e.key === 'Escape' && req !== null) pathPicker.done(null);
	}}
/>

{#if req !== null}
	<div
		class="picker-backdrop"
		onclick={(e: MouseEvent) => {
			if (e.target === e.currentTarget) pathPicker.done(null);
		}}
		onkeydown={(e: KeyboardEvent) => {
			// Only when the backdrop itself holds focus: an Enter inside the
			// panel (path bar, entries) must not bubble up and cancel it.
			if (e.key === 'Enter' && e.target === e.currentTarget) pathPicker.done(null);
		}}
		role="presentation"
	>
		<div
			class="picker"
			role="dialog"
			tabindex="-1"
			aria-modal="true"
			aria-label={req.title ?? ''}
		>
			<header>{req.title ?? ''}</header>
			<div class="path-row">
				<button type="button" onclick={goUp} title={t('picker.up')}>↑</button>
				<input
					type="text"
					spellcheck="false"
					placeholder={t('picker.pathPlaceholder')}
					aria-label={t('picker.pathPlaceholder')}
					bind:value={pathText}
					onkeydown={(e: KeyboardEvent) => e.key === 'Enter' && submitPath()}
				/>
			</div>
			<ul class="entries">
				{#each entries as e (e.path)}
					<li>
						<!-- role=button, not <button>: a flex button with an
						     overflow-hidden child collapses to zero height in
						     this webview (past bug). -->
						<div
							role="button"
							tabindex="0"
							class:dir={e.is_dir}
							class:sel={selected.includes(e.path)}
							onclick={() => clickEntry(e)}
							onkeydown={(ev: KeyboardEvent) => {
								if (ev.key === 'Enter' || ev.key === ' ') clickEntry(e);
							}}
						>
							<span class="glyph">{e.is_dir ? '🗀' : '🗎'}</span>
							<span class="name">{e.name}</span>
						</div>
					</li>
				{:else}
					<li class="empty">{t('picker.empty')}</li>
				{/each}
			</ul>
			{#if req.mode === 'save'}
				<div class="name-row">
					<label>
						<span>{t('picker.fileName')}</span>
						<input type="text" bind:value={fileName} onkeydown={(e: KeyboardEvent) => e.key === 'Enter' && confirmSave()} />
					</label>
				</div>
			{/if}
			{#if error}
				<p class="error">{error}</p>
			{/if}
			<footer>
				<button type="button" class="cancel" onclick={() => pathPicker.done(null)}>
					{t('picker.cancel')}
				</button>
				{#if req.mode === 'folder'}
					<button type="button" class="primary" onclick={confirmFolder}>
						{chooseLabel}
					</button>
				{:else if req.mode === 'save'}
					<button type="button" class="primary" onclick={confirmSave}>
						{chooseLabel}
					</button>
				{:else}
					<button
						type="button"
						class="primary"
						disabled={selected.length === 0}
						onclick={confirmOpen}
					>
						{chooseLabel}
					</button>
				{/if}
			</footer>
		</div>
	</div>
{/if}

<style>
	.picker-backdrop {
		position: fixed;
		inset: 0;
		z-index: 40;
		background: rgba(0, 0, 0, 0.4);
		display: flex;
		align-items: center;
		justify-content: center;
	}
	.picker {
		width: min(560px, 92vw);
		max-height: 80vh;
		display: flex;
		flex-direction: column;
		gap: 8px;
		border: 1px solid var(--border);
		border-radius: 10px;
		background: var(--bg-panel);
		box-shadow: 0 12px 32px rgba(0, 0, 0, 0.35);
		padding: 12px;
	}
	.picker header {
		font-size: 0.85rem;
		font-weight: 600;
		opacity: 0.85;
	}
	.path-row {
		display: flex;
		gap: 6px;
	}
	.path-row button {
		flex: none;
		width: 26px;
	}
	.path-row input,
	.name-row input {
		flex: 1;
		min-width: 0;
		font-family: monospace;
		font-size: 12px;
	}
	.entries {
		list-style: none;
		margin: 0;
		padding: 4px;
		overflow-y: auto;
		min-height: 180px;
		max-height: 40vh;
		border: 1px solid var(--border);
		border-radius: 6px;
		background: var(--bg-elevated, var(--bg));
	}
	.entries [role='button'] {
		display: flex;
		gap: 8px;
		width: 100%;
		text-align: left;
		font-size: 12px;
		padding: 3px 6px;
		border-radius: 4px;
		cursor: pointer;
	}
	.entries [role='button']:hover {
		background: color-mix(in srgb, var(--accent) 8%, transparent);
	}
	.entries [role='button'].sel {
		background: color-mix(in srgb, var(--accent) 18%, transparent);
	}
	.entries .name {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.entries .empty {
		font-size: 12px;
		opacity: 0.6;
		padding: 6px;
	}
	.name-row label {
		display: flex;
		align-items: center;
		gap: 8px;
		font-size: 12px;
	}
	.error {
		margin: 0;
		font-size: 12px;
		color: var(--fg-error);
	}
	footer {
		display: flex;
		justify-content: flex-end;
		gap: 8px;
	}
	.primary {
		font-weight: 600;
	}
</style>