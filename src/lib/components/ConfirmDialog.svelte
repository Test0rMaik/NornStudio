<!-- In-app confirmation dialog: the replacement for window.confirm. The
     native one renders through the platform GTK stack — unstyled and
     off-theme, the same family of problem the path picker (PathPicker.svelte)
     fixed for folder choices. Rendered once by the shell; the store
     (`confirm`) opens it and hands the answer back. -->
<script lang="ts">
import { t } from '../i18n';
import { confirm } from '../stores/confirm.svelte';

// The request is the component's only state: the dialog renders while one
// is open and nothing while it is closed, so the store's null resets it.
let req = $derived(confirm.request);

// The negative answer takes focus when the dialog opens: Enter then agrees
// with Escape on "no", so a fat-fingered Enter cannot confirm the
// destructive action by accident.
let defaultButton: HTMLButtonElement | undefined = $state();
$effect(() => {
	if (req !== null) defaultButton?.focus();
});

/** Escape is the native confirm's cancel too: same key, same answer. */
function onKey(e: KeyboardEvent): void {
	if (e.key === 'Escape') confirm.done(false);
}
</script>

<svelte:window onkeydown={onKey} />

{#if req !== null}
	<div
		class="backdrop"
		onclick={(e: MouseEvent) => {
			// A click closes only when it also STARTED on the backdrop: a text
			// selection that ends outside is not a click on it.
			if (e.target === e.currentTarget) confirm.done(false);
		}}
		role="presentation"
	>
		<div class="dialog" role="alertdialog" aria-modal="true" aria-label={req.title ?? ''}>
			{#if req.title}<header>{req.title}</header>{/if}
			<!-- \n in the message renders as a line break. -->
			<p class="message">
				{#each req.message.split('\n') as line, i (i)}
					{#if i > 0}<br />{/if}{line}
				{/each}
			</p>
			<footer>
				<button type="button" bind:this={defaultButton} onclick={() => confirm.done(false)}>
					{req.cancelLabel ?? t('common.cancel')}
				</button>
				<button type="button" class="primary" onclick={() => confirm.done(true)}>
					{req.confirmLabel ?? t('common.ok')}
				</button>
			</footer>
		</div>
	</div>
{/if}

<style>
	.backdrop {
		position: fixed;
		inset: 0;
		z-index: 300;
		background: rgba(0, 0, 0, 0.4);
		display: flex;
		align-items: center;
		justify-content: center;
	}
	.dialog {
		width: min(440px, 92vw);
		display: flex;
		flex-direction: column;
		gap: 10px;
		border: 1px solid var(--border);
		border-radius: 10px;
		background: var(--bg-panel);
		box-shadow: 0 12px 32px rgba(0, 0, 0, 0.35);
		padding: 14px 16px;
	}
	header {
		font-size: 0.85rem;
		font-weight: 600;
		opacity: 0.85;
	}
	.message {
		margin: 0;
		font-size: 13px;
		line-height: 1.5;
		color: var(--fg);
		overflow-wrap: anywhere;
	}
	footer {
		display: flex;
		justify-content: flex-end;
		gap: 8px;
	}
	footer button {
		font: inherit;
		font-size: 13px;
		padding: 6px 16px;
		border: 1px solid var(--border);
		border-radius: 6px;
		background: transparent;
		color: var(--fg);
		cursor: pointer;
	}
	footer button:hover {
		background: var(--bg-hover);
	}
	footer button.primary {
		font-weight: 600;
		border-color: var(--accent);
	}
	footer button.primary:hover {
		background: color-mix(in srgb, var(--accent) 14%, transparent);
	}
</style>