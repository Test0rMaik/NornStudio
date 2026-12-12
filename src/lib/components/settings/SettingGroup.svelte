<script lang="ts">
/**
 * A settings group: an uppercase label above a bordered card that holds the
 * rows (SettingRow) as children. The card drops the first row's top border.
 */
import type { Snippet } from 'svelte';

let { label, children }: { label?: string; children?: Snippet } = $props();
</script>

<div class="group">
	{#if label}
		<p class="group-label">{label}</p>
	{/if}
	<div class="card">
		{@render children?.()}
	</div>
</div>

<style>
	.group-label {
		font-size: 11px;
		font-weight: 600;
		letter-spacing: 0.05em;
		text-transform: uppercase;
		color: var(--fg-muted);
		margin: 0 0 8px;
	}
	.card {
		border: 1px solid var(--border);
		border-radius: 10px;
		background: var(--bg-panel);
		overflow: hidden;
	}
	/* Rows carry their own top border; the first one would double the card. */
	.card :global(.row):first-child {
		border-top: none;
	}
</style>