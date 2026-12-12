<script lang="ts">
/**
 * One section page of the settings view: heading, subtitle and the section
 * content. Shared by all eight sections so the rhythm stays identical.
 */
import type { Snippet } from 'svelte';

let { title, subtitle, children }: { title: string; subtitle?: string; children?: Snippet } = $props();
</script>

<header class="head">
	<h2>{title}</h2>
	{#if subtitle}
		<p class="subtitle">{subtitle}</p>
	{/if}
</header>
<div class="body">
	{@render children?.()}
</div>

<style>
	.head h2 {
		font-size: 17px;
		font-weight: 600;
		margin: 0;
	}
	.subtitle {
		margin: 4px 0 0;
		font-size: 12px;
		color: var(--fg-muted);
	}
	.body {
		display: flex;
		flex-direction: column;
		gap: 20px;
		margin-top: 16px;
	}
</style>