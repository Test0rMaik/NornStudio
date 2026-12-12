<script lang="ts">
/**
 * One row inside a setting group: label (with optional hint and badge) on
 * the left, the control on the right through the default slot. The border
 * between rows lives here; the group card drops the first one.
 */
import type { Snippet } from 'svelte';

let {
	label,
	hint,
	badge,
	badgeTone = 'neutral',
	children
}: {
	label: string;
	hint?: string;
	badge?: string;
	badgeTone?: 'neutral' | 'warn' | 'ok';
	children?: Snippet;
} = $props();
</script>

<div class="row">
	<div class="text">
		<div class="label-line">
			<span class="label">{label}</span>
			{#if badge}
				<span class="badge" class:warn={badgeTone === 'warn'} class:ok={badgeTone === 'ok'}>
					{badge}
				</span>
			{/if}
		</div>
		{#if hint}
			<p class="hint">{hint}</p>
		{/if}
	</div>
	<div class="control">
		{@render children?.()}
	</div>
</div>

<style>
	.row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 16px;
		padding: 10px 14px;
		border-top: 1px solid var(--border);
	}
	.text {
		min-width: 0;
	}
	.label-line {
		display: flex;
		align-items: center;
		gap: 8px;
	}
	.label {
		font-size: 13px;
	}
	.badge {
		font-size: 10px;
		font-weight: 600;
		padding: 2px 7px;
		border-radius: 999px;
		background: var(--bg-hover);
		color: var(--fg-muted);
		white-space: nowrap;
	}
	.badge.warn {
		color: var(--fg-error);
		background: color-mix(in srgb, var(--fg-error) 12%, transparent);
	}
	.badge.ok {
		color: var(--fg-success);
		background: color-mix(in srgb, var(--fg-success) 12%, transparent);
	}
	.hint {
		margin: 2px 0 0;
		font-size: 12px;
		color: var(--fg-muted);
	}
	.control {
		flex: none;
		display: flex;
		align-items: center;
		gap: 8px;
	}
</style>