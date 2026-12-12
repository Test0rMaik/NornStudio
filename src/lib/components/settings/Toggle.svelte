<script lang="ts">
/**
 * The one boolean control of the settings page: an iOS-style switch.
 * Fixed size, no flex/overflow children — a webview <button> with a flex or
 * overflow-hidden stack collapses to a zero-height box (see the shell's
 * welcome-item note), so the knob is absolutely positioned instead.
 */
let {
	checked = false,
	onchange,
	disabled = false,
	label
}: {
	checked?: boolean;
	onchange?: (value: boolean) => void;
	disabled?: boolean;
	/** Accessible name for the switch itself. */
	label?: string;
} = $props();
</script>

<button
	type="button"
	role="switch"
	aria-checked={checked}
	aria-label={label}
	class:on={checked}
	{disabled}
	onclick={() => onchange?.(!checked)}
>
	<span class="knob"></span>
</button>

<style>
	button {
		/* Override the app baseline (28px bordered box): a pill switch. */
		flex: none;
		width: 34px;
		height: 20px;
		padding: 0;
		border: none;
		border-radius: 10px;
		background: var(--border);
		position: relative;
		transition: background 0.12s;
	}
	button.on {
		background: var(--accent);
	}
	.knob {
		position: absolute;
		top: 2px;
		left: 2px;
		width: 16px;
		height: 16px;
		border-radius: 50%;
		background: #fff;
		transition: transform 0.12s;
	}
	button.on .knob {
		transform: translateX(14px);
	}
</style>