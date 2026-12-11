<script lang="ts">
/** The commands the model ran: tabs, the output while it comes, stop. */
import { tick } from 'svelte';
import { t } from '../i18n';
import { terminal } from '../stores/terminal.svelte';

let { height = 220 }: { height?: number } = $props();

const active = $derived(terminal.list.find((e) => e.id === terminal.activeId) ?? null);
const text = $derived(active ? (terminal.output[active.id] ?? '') : '');

let outEl = $state<HTMLPreElement | null>(null);
let pinned = true;
function onScroll(): void {
	if (!outEl) return;
	pinned = outEl.scrollHeight - outEl.scrollTop - outEl.clientHeight < 24;
}
$effect(() => {
	void text;
	if (!pinned) return;
	void tick().then(() => {
		if (outEl) outEl.scrollTop = outEl.scrollHeight;
	});
});
$effect(() => {
	void terminal.activeId;
	pinned = true;
});

function statusLabel(status: string, code: number | null): string {
	if (status === 'running') return t('terminal.running');
	if (status === 'stopped') return t('terminal.stopped');
	return code === 0 || code === null
		? t('terminal.ended')
		: t('terminal.failed').replace('{code}', String(code));
}
</script>

<section class="terminal" style:height="{height}px" aria-label={t('terminal.title')}>
	<div class="tabs" role="tablist">
		{#each terminal.list as entry (entry.id)}
			<div
				class="tab"
				class:active={entry.id === terminal.activeId}
				role="tab"
				tabindex="0"
				aria-selected={entry.id === terminal.activeId}
				title={`${entry.title}\n${entry.cwd}`}
				onclick={() => (terminal.activeId = entry.id)}
				onkeydown={(e) => {
					if (e.key === 'Enter' || e.key === ' ') terminal.activeId = entry.id;
				}}
				onauxclick={(e) => {
					if (e.button === 1) terminal.close(entry.id);
				}}
			>
				<span class="dot {entry.status}" class:bad={entry.status === 'exited' && entry.code !== 0}
				></span>
				<span class="name">{entry.title}</span>
			</div>
		{/each}
		<span class="spacer"></span>
		{#if active}
			<span class="state">{statusLabel(active.status, active.code)}</span>
			{#if active.status === 'running'}
				<button class="act" onclick={() => terminal.stop(active.id)}>{t('terminal.stop')}</button>
			{:else}
				<button class="act" onclick={() => terminal.close(active.id)}>{t('terminal.remove')}</button>
			{/if}
		{/if}
		<button
			class="close"
			aria-label={t('terminal.hide')}
			title={t('terminal.hide')}
			onclick={() => (terminal.open = false)}>×</button
		>
	</div>
	{#if active}
		<pre class="out" bind:this={outEl} onscroll={onScroll}>{text}</pre>
	{:else}
		<p class="empty">{t('terminal.empty')}</p>
	{/if}
</section>

<style>
	.terminal {
		display: flex;
		flex-direction: column;
		min-height: 0;
		border-top: 1px solid var(--border);
		background: var(--bg-main);
	}
	.tabs {
		display: flex;
		align-items: center;
		gap: 2px;
		height: 32px;
		flex: none;
		padding: 0 6px;
		border-bottom: 1px solid var(--border);
		background: var(--bg-panel);
		overflow: hidden;
	}
	.tab {
		display: flex;
		align-items: center;
		gap: 6px;
		width: 180px;
		height: 26px;
		padding: 0 8px;
		border-radius: 6px;
		font-size: 12px;
		color: var(--fg-muted);
		cursor: pointer;
	}
	.tab:hover {
		background: var(--bg-hover);
	}
	.tab.active {
		background: var(--bg-main);
		color: var(--fg);
	}
	.name {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		font-family: Consolas, monospace;
	}
	.dot {
		flex: none;
		width: 7px;
		height: 7px;
		border-radius: 50%;
		background: var(--fg-muted);
	}
	.dot.running {
		background: var(--fg-success);
	}
	.dot.bad {
		background: var(--fg-error);
	}
	.spacer {
		flex: 1;
	}
	.state {
		width: 110px;
		font-size: 12px;
		text-align: right;
		color: var(--fg-muted);
	}
	.act {
		width: 90px;
		height: 24px;
		font-size: 12px;
	}
	.close {
		width: 26px;
		height: 24px;
		padding: 0;
		border: none;
		background: none;
		font-size: 16px;
		color: var(--fg-muted);
	}
	.out {
		flex: 1;
		min-height: 0;
		margin: 0;
		padding: 8px 12px;
		overflow: auto;
		font-family: Consolas, monospace;
		font-size: 12px;
		line-height: 1.5;
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}
	.empty {
		margin: 0;
		padding: 12px;
		font-size: 12px;
		color: var(--fg-muted);
	}
</style>
