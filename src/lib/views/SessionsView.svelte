<script lang="ts">
/**
 * Sessions sidebar view: every project with its chat sessions as a tree
 * (project → sessions). Opening a session opens its project first. Deleting
 * stays on the Projects page, which also offers the artifact cleanup.
 */
import { onMount, tick } from 'svelte';
import { t } from '../i18n';
import { chat, type Conversation } from '../stores/chat.svelte';
import { ui } from '../stores/ui.svelte';
import { workspaces } from '../stores/workspaces.svelte';
import Icon from '../components/Icon.svelte';

onMount(() => chat.init());

let collapsed = $state<Set<string>>(new Set());
let renamingId = $state<string | null>(null);
let draft = $state('');
let renameEl = $state<HTMLInputElement | null>(null);

const projects = $derived(
	[...workspaces.projects].sort((a, b) => a.label.localeCompare(b.label))
);

/** Creation order: a session keeps its place however often it is used. */
function sessionsOf(path: string): Conversation[] {
	return chat.conversations
		.filter((c) => c.workspace === path)
		.sort((a, b) => a.createdAt - b.createdAt);
}

function toggle(path: string): void {
	const next = new Set(collapsed);
	if (!next.delete(path)) next.add(path);
	collapsed = next;
}

/** False when the user cancelled the switch (unsaved editor tabs). */
async function ensureProject(path: string): Promise<boolean> {
	if (ui.workspacePath !== path) await ui.openWorkspace(path);
	if (ui.workspacePath !== path) return false;
	// Run the project's own chat restore now: left to the effect it would
	// land after ours and switch the chat away again.
	chat.applyProjectConversation();
	return true;
}

async function openSession(path: string, id: string): Promise<void> {
	if (!(await ensureProject(path))) return;
	chat.openChatTab(id);
	ui.mainView = 'core.chat';
}

async function addSession(path: string): Promise<void> {
	if (!(await ensureProject(path))) return;
	ui.mainView = 'core.chat';
	// An untouched empty chat becomes the new session instead of piling up.
	const blank = sessionsOf(path).find((c) => !c.title && c.messages.length === 0);
	let id = blank?.id;
	if (id === undefined) {
		const provider = chat.activeProvider ?? chat.providers[0];
		if (provider === undefined) {
			ui.setStatus(t('sessions.noProvider'));
			return;
		}
		id = chat.newConversation(provider);
	}
	chat.openChatTab(id);
	const next = new Set(collapsed);
	next.delete(path);
	collapsed = next;
	await startRename(id, '');
}

async function startRename(id: string, title: string): Promise<void> {
	renamingId = id;
	draft = title;
	await tick();
	renameEl?.focus();
	renameEl?.select();
}

function commitRename(): void {
	if (renamingId !== null) chat.renameConversation(renamingId, draft);
	renamingId = null;
}
</script>

<div class="sessions">
	{#if projects.length === 0}
		<p class="hint">{t('projects.empty')}</p>
	{/if}
	{#each projects as p (p.path)}
		{@const open = !collapsed.has(p.path)}
		<div class="row project" class:current={ui.workspacePath === p.path}>
			<button class="label" title={p.path} aria-expanded={open} onclick={() => toggle(p.path)}>
				<span class="chevron" aria-hidden="true">{open ? '▾' : '▸'}</span>
				<span class="text">{p.label}</span>
			</button>
			<button
				class="action"
				title={t('sessions.add')}
				aria-label={t('sessions.add')}
				onclick={() => void addSession(p.path)}
			>
				<Icon name="plus" size={14} />
			</button>
		</div>
		{#if open}
			{#each sessionsOf(p.path) as c (c.id)}
				{@const stream = chat.streams[c.id]}
				<div
					class="row session"
					class:active={chat.activeId === c.id && ui.workspacePath === p.path}
				>
					{#if renamingId === c.id}
						<input
							bind:this={renameEl}
							bind:value={draft}
							placeholder={t('sessions.name')}
							aria-label={t('sessions.name')}
							maxlength="80"
							onblur={commitRename}
							onkeydown={(e) => {
								if (e.key === 'Enter') commitRename();
								if (e.key === 'Escape') renamingId = null;
							}}
						/>
					{:else}
						<button
							class="label"
							title={c.title || t('chat.newChat')}
							onclick={() => void openSession(p.path, c.id)}
							ondblclick={() => void startRename(c.id, c.title)}
						>
							{#if stream}
								<span
									class="dot"
									class:waiting={stream.approval !== undefined || stream.question !== undefined}
									aria-hidden="true"
								></span>
							{/if}
							<span class="text">{c.title || t('chat.newChat')}</span>
						</button>
						<button
							class="action"
							title={t('projects.rename')}
							aria-label={t('projects.rename')}
							onclick={() => void startRename(c.id, c.title)}
						>
							<Icon name="rename" size={13} />
						</button>
					{/if}
				</div>
			{/each}
		{/if}
	{/each}
</div>

<style>
	.sessions {
		height: 100%;
		overflow: auto;
		padding: 6px 0;
		font-size: 13px;
	}
	.hint {
		padding: 12px;
		color: var(--fg-muted);
	}
	.row {
		display: flex;
		align-items: center;
		height: 28px;
		padding-right: 6px;
	}
	.session {
		padding-left: 22px;
	}
	.row:hover {
		background: var(--bg-hover);
	}
	.session.active {
		background: var(--accent-soft, var(--bg-hover));
	}
	.project.current .text {
		font-weight: 600;
	}
	.label {
		flex: 1;
		min-width: 0;
		display: flex;
		align-items: center;
		gap: 6px;
		height: 100%;
		padding: 0 8px;
		border: none;
		background: none;
		color: var(--fg);
		font: inherit;
		text-align: left;
		cursor: pointer;
	}
	.text {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.chevron {
		flex: none;
		width: 12px;
		color: var(--fg-muted);
	}
	.dot {
		flex: none;
		width: 7px;
		height: 7px;
		border-radius: 50%;
		background: var(--accent);
	}
	.dot.waiting {
		background: var(--fg-warning);
	}
	.action {
		flex: none;
		display: flex;
		padding: 3px;
		border: none;
		background: none;
		color: var(--fg-muted);
		cursor: pointer;
		opacity: 0;
	}
	.row:hover .action,
	.action:focus-visible,
	.project .action {
		opacity: 1;
	}
	.action:hover {
		color: var(--fg);
	}
	input {
		flex: 1;
		min-width: 0;
		margin-left: 6px;
		padding: 2px 6px;
		border: 1px solid var(--border);
		border-radius: 4px;
		background: var(--bg-main);
		color: var(--fg);
		font-family: inherit;
		font-size: 13px;
	}
</style>
