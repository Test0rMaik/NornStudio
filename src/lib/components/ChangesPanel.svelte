<script lang="ts">
/**
 * The changes rail of the Projects page: every file the model wrote in a
 * project, once, with its totals, its difference and its undo — grouped per
 * project and collapsible. It moved out of the chat card because a turn with
 * hundreds of changed files pushed the answer's summary out of sight
 * (user report 2026-12-12).
 */
import { t } from '../i18n';
import { chat, type ChatMsg } from '../stores/chat.svelte';
import { workspaces } from '../stores/workspaces.svelte';
import { baseName } from '../paths';
import { fileChangeDiff, type FileDiff } from '../ipc';
import DiffText from './DiffText.svelte';

interface PanelFile {
	path: string;
	fullPath: string;
	backup: number | null;
	added: number;
	removed: number;
	undone: boolean;
	/** The turn of the newest recorded change: the undo takes that one back. */
	msg: ChatMsg;
}

interface PanelGroup {
	key: string;
	label: string;
	/** The path of a project group; empty for the global chats. */
	title: string;
	live: boolean;
	added: number;
	removed: number;
	files: PanelFile[];
}

const GLOBAL = 'global';

/** All recorded changes, newest conversation first: the rail lists the
 *  newest work at the top, a file once with the sums of all its writes. */
function buildGroups(): PanelGroup[] {
	const groups = new Map<string, PanelGroup>();
	const convs = [...chat.conversations].sort((a, b) => b.updatedAt - a.updatedAt);
	for (const conv of convs) {
		const key = conv.workspace ?? GLOBAL;
		let group = groups.get(key);
		if (group === undefined) {
			group = {
				key,
				label:
					conv.workspace === undefined
						? t('projects.globalTitle')
						: (workspaces.project(conv.workspace)?.label ?? baseName(conv.workspace)),
				title: conv.workspace ?? '',
				live: false,
				added: 0,
				removed: 0,
				files: []
			};
			groups.set(key, group);
		}
		if (chat.streams[conv.id]) group.live = true;
		const seen = new Map<string, PanelFile>();
		for (let i = conv.messages.length - 1; i >= 0; i--) {
			const msg = conv.messages[i];
			for (const { change } of msg.tools ?? []) {
				if (!change) continue;
				let file = seen.get(change.full_path);
				if (file === undefined) {
					file = {
						path: change.path,
						fullPath: change.full_path,
						backup: change.backup,
						added: 0,
						removed: 0,
						undone: change.undone === true,
						msg
					};
					seen.set(change.full_path, file);
					group.files.push(file);
				}
				file.added += change.added;
				file.removed += change.removed;
				group.added += change.added;
				group.removed += change.removed;
			}
		}
	}
	return [...groups.values()].filter((g) => g.files.length > 0);
}

const groups = $derived(buildGroups());
const totalAdded = $derived(groups.reduce((sum, g) => sum + g.added, 0));
const totalRemoved = $derived(groups.reduce((sum, g) => sum + g.removed, 0));
const anyLive = $derived(groups.some((g) => g.live));

/** The share of a group's changes that are additions, for the two-colour bar. */
function share(g: PanelGroup): number {
	const sum = g.added + g.removed;
	return sum === 0 ? 0 : Math.round((100 * g.added) / sum);
}

const GROUPS_KEY = 'norn.changes.collapsed';
const SECTION_KEY = 'norn.changes.section';

function readCollapsed(): Set<string> {
	try {
		const v: unknown = JSON.parse(localStorage.getItem(GROUPS_KEY) ?? '[]');
		return new Set(Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : []);
	} catch {
		return new Set();
	}
}
let collapsed = $state<Set<string>>(readCollapsed());
let sectionOpen = $state(localStorage.getItem(SECTION_KEY) !== '0');

function toggleGroup(key: string, on: boolean): void {
	const next = new Set(collapsed);
	if (on) next.add(key);
	else next.delete(key);
	collapsed = next;
	try {
		localStorage.setItem(GROUPS_KEY, JSON.stringify([...next]));
	} catch {
		// Only the fold state is lost.
	}
}

function toggleSection(): void {
	sectionOpen = !sectionOpen;
	try {
		localStorage.setItem(SECTION_KEY, sectionOpen ? '1' : '0');
	} catch {
		// Only the fold state is lost.
	}
}

/** The difference shown in full: its row, and the diff or why there is none. */
let openChange = $state<{ key: string; diff: FileDiff | null; error: string | null } | null>(null);

async function toggleChange(key: string, file: PanelFile): Promise<void> {
	if (openChange?.key === key) {
		openChange = null;
		return;
	}
	openChange = { key, diff: null, error: null };
	let diff: FileDiff | null = null;
	let error: string | null = null;
	try {
		diff = await fileChangeDiff(file.fullPath, file.backup);
	} catch (err) {
		error = String(err);
	}
	if (openChange?.key === key) openChange = { key, diff, error };
}

async function undo(file: PanelFile): Promise<void> {
	openChange = null;
	await chat.undoChange(file.msg, file.fullPath);
}
</script>

<div class="rail">
	<button class="head" aria-expanded={sectionOpen} onclick={toggleSection}>
		<span class="chevron" class:open={sectionOpen} aria-hidden="true">›</span>
		<span class="head-title">{t('changes.title')}</span>
		{#if anyLive}
			<span class="live">{t('changes.live')}</span>
		{/if}
		<span class="head-total">
			<span class="plus">+{totalAdded}</span>
			<span class="minus">−{totalRemoved}</span>
		</span>
	</button>
	{#if sectionOpen}
		{#if groups.length === 0}
			<p class="empty">{t('changes.empty')}</p>
		{/if}
		{#each groups as g (g.key)}
			{@const open = !collapsed.has(g.key)}
			<div class="group">
				<button class="group-head" aria-expanded={open} onclick={() => toggleGroup(g.key, open)}>
					<span class="chevron" class:open={open} aria-hidden="true">›</span>
					<span class="group-label" title={g.title || undefined}>{g.label}</span>
					{#if g.live}
						<span class="live">{t('changes.live')}</span>
					{/if}
					<span class="group-total">
						<span class="plus">+{g.added}</span>
						<span class="minus">−{g.removed}</span>
					</span>
				</button>
				{#if open}
					<div class="bar" aria-hidden="true">
						<span class="bar-add" style:width="{share(g)}%"></span>
					</div>
					{#each g.files as file (file.fullPath)}
						{@const row = `${g.key}:${file.fullPath}`}
						{@const opened = openChange?.key === row}
						<div class="change" class:undone={file.undone}>
							<button
								class="change-file"
								title={file.fullPath}
								aria-expanded={opened}
								disabled={file.undone}
								onclick={() => void toggleChange(row, file)}
							>
								<span class="change-name">{file.path}</span>
								<span class="change-added">+{file.added}</span>
								<span class="change-removed">−{file.removed}</span>
							</button>
							{#if file.undone}
								<span class="change-undo">{t('chat.undone')}</span>
							{:else}
								<button
									class="change-undo"
									disabled={chat.busy}
									onclick={() => void undo(file)}>{t('chat.undo')}</button
								>
							{/if}
						</div>
						{#if opened && openChange?.diff}
							<DiffText diff={openChange.diff} />
						{:else if opened && openChange?.error}
							<p class="change-error">{openChange.error}</p>
						{/if}
					{/each}
				{/if}
			</div>
		{/each}
	{/if}
</div>

<style>
	.rail {
		height: 100%;
		overflow: auto;
		padding: 8px;
		font-size: 13px;
	}
	.head,
	.group-head {
		display: flex;
		align-items: center;
		gap: 6px;
		width: 100%;
		min-width: 0;
		height: 28px;
		padding: 0 6px;
		border: none;
		border-radius: 8px;
		background: transparent;
		color: var(--fg);
		font: inherit;
		text-align: left;
		cursor: pointer;
	}
	.head:hover,
	.group-head:hover {
		background: var(--bg-hover);
	}
	.head-title {
		font-size: 11px;
		font-weight: 600;
		text-transform: uppercase;
		letter-spacing: 0.04em;
		color: var(--fg-muted);
	}
	.group-label {
		flex: 1;
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		font-weight: 600;
	}
	.chevron {
		flex: none;
		color: var(--fg-muted);
		transition: transform 0.15s;
	}
	.chevron.open {
		transform: rotate(90deg);
	}
	.live {
		flex: none;
		padding: 1px 6px;
		border-radius: 6px;
		background: color-mix(in srgb, var(--accent) 18%, transparent);
		color: var(--accent);
		font-size: 10px;
		font-weight: 600;
		text-transform: uppercase;
		letter-spacing: 0.04em;
	}
	.head-total,
	.group-total {
		flex: none;
		margin-left: auto;
		display: flex;
		gap: 6px;
		font-size: 12px;
	}
	.plus {
		color: var(--fg-success);
	}
	.minus {
		color: var(--fg-error);
	}
	.empty {
		padding: 8px 6px;
		color: var(--fg-muted);
	}
	.group {
		margin-top: 6px;
	}
	.bar {
		height: 3px;
		margin: 2px 6px 6px;
		border-radius: 2px;
		background: var(--fg-error);
		overflow: hidden;
	}
	.bar-add {
		display: block;
		height: 100%;
		border-radius: 2px;
		background: var(--fg-success);
	}
	.change,
	.change-file {
		display: flex;
		align-items: center;
		gap: 8px;
		min-width: 0;
	}
	.change-file {
		flex: 1;
		height: 24px;
		padding: 0;
		border: none;
		background: none;
		color: var(--fg);
		font: inherit;
		text-align: left;
		cursor: pointer;
	}
	.change-file:hover {
		color: var(--accent);
	}
	.change-name {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.change-added {
		color: var(--fg-success);
	}
	.change-removed {
		color: var(--fg-error);
	}
	.change.undone .change-name {
		text-decoration: line-through;
		color: var(--fg-muted);
	}
	.change-undo {
		flex: none;
		padding: 0 6px;
		height: 22px;
		font-size: 11px;
		line-height: 20px;
		color: var(--fg-muted);
	}
	.change-undo:hover {
		color: var(--fg);
	}
	.change-error {
		margin: 0 6px;
		font-size: 12px;
		color: var(--fg-error);
	}
</style>