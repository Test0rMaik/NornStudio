<script lang="ts">
/**
 * Dashed placeholder for sections that have nothing to configure yet (the
 * registry idea: options appear here automatically). The default slot holds
 * the one action the state offers, e.g. "Add server".
 */
import type { Snippet } from 'svelte';

let { title, hint, children }: { title: string; hint?: string; children?: Snippet } = $props();
</script>

<div class="empty">
	<p class="title">{title}</p>
	{#if hint}
		<p class="hint">{hint}</p>
	{/if}
	<div class="action">
		{@render children?.()}
	</div>
</div>

<style>
	.empty {
		border: 1px dashed var(--border);
		border-radius: 10px;
		padding: 28px 16px;
		text-align: center;
		color: var(--fg-muted);
	}
	.title {
		margin: 0;
		font-size: 13px;
	}
	.hint {
		margin: 6px 0 0;
		font-size: 12px;
	}
	.action {
		margin-top: 12px;
	}
	/* Nothing in the slot: don't reserve the action gap. */
	.action:empty {
		display: none;
	}
</style>