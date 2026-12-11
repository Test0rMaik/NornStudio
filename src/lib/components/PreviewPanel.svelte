<script lang="ts">
/** The web preview: address bar, the page's picture, mouse and keys. */
import { t } from '../i18n';
import { preview } from '../stores/preview.svelte';

let address = $state('');
let editing = $state(false);
$effect(() => {
	const url = preview.state.url;
	if (!editing) address = url === 'about:blank' ? '' : url;
});

let view = $state<HTMLDivElement | null>(null);
let box = $state({ width: 0, height: 0 });
$effect(() => {
	if (!view) return;
	const observer = new ResizeObserver(([entry]) => {
		box = { width: entry.contentRect.width, height: entry.contentRect.height };
	});
	observer.observe(view);
	return () => observer.disconnect();
});
// The desktop view is as large as the panel.
$effect(() => {
	const { width, height } = box;
	if (!preview.state.open || preview.state.phone || width < 50 || height < 50) return;
	const timer = setTimeout(() => preview.resize(Math.floor(width), Math.floor(height)), 150);
	return () => clearTimeout(timer);
});

/** The picture fitted into the panel. */
const shown = $derived.by(() => {
	const f = preview.frame;
	if (!f || !box.width || !box.height) return null;
	const scale = Math.min(box.width / f.width, box.height / f.height, preview.state.phone ? 1 : 10);
	return { width: f.width * scale, height: f.height * scale };
});

let screen = $state<HTMLDivElement | null>(null);
function point(e: MouseEvent): { x: number; y: number } {
	const r = screen?.getBoundingClientRect();
	const f = preview.frame;
	if (!r || !f) return { x: 0, y: 0 };
	return {
		x: ((e.clientX - r.left) * f.width) / r.width,
		y: ((e.clientY - r.top) * f.height) / r.height
	};
}
function modifiers(e: MouseEvent | KeyboardEvent): number {
	return (e.altKey ? 1 : 0) | (e.ctrlKey ? 2 : 0) | (e.metaKey ? 4 : 0) | (e.shiftKey ? 8 : 0);
}
const BUTTONS = ['left', 'middle', 'right'];

function onPointer(e: PointerEvent, type: 'mousePressed' | 'mouseReleased'): void {
	if (type === 'mousePressed') screen?.focus();
	preview.input({
		kind: 'mouse',
		type,
		...point(e),
		button: BUTTONS[e.button] ?? 'left',
		buttons: e.buttons,
		clickCount: Math.max(1, e.detail),
		modifiers: modifiers(e)
	});
}
let moveQueued = false;
let lastMove: PointerEvent | null = null;
function onMove(e: PointerEvent): void {
	lastMove = e;
	if (moveQueued) return;
	moveQueued = true;
	requestAnimationFrame(() => {
		moveQueued = false;
		if (!lastMove) return;
		preview.input({
			kind: 'mouse',
			type: 'mouseMoved',
			...point(lastMove),
			button: 'none',
			buttons: lastMove.buttons,
			modifiers: modifiers(lastMove)
		});
	});
}
function onWheel(e: WheelEvent): void {
	e.preventDefault();
	preview.input({ kind: 'wheel', ...point(e), deltaX: e.deltaX, deltaY: e.deltaY });
}
function onKey(e: KeyboardEvent, type: 'keyDown' | 'keyUp'): void {
	e.preventDefault();
	const text = type === 'keyDown' ? (e.key === 'Enter' ? '\r' : e.key.length === 1 ? e.key : '') : '';
	preview.input({
		kind: 'key',
		type: text && !e.ctrlKey && !e.metaKey ? 'keyDown' : type === 'keyDown' ? 'rawKeyDown' : 'keyUp',
		key: e.key,
		code: e.code,
		text: e.ctrlKey || e.metaKey ? '' : text,
		windowsVirtualKeyCode: e.keyCode,
		nativeVirtualKeyCode: e.keyCode,
		modifiers: modifiers(e)
	});
}
/** The model's cursor: shown while it works, gone after a rest. */
let cursorShown = $state(false);
$effect(() => {
	if (!preview.pointer) return;
	cursorShown = true;
	const timer = setTimeout(() => (cursorShown = false), 4000);
	return () => clearTimeout(timer);
});
const cursor = $derived.by(() => {
	const p = preview.pointer;
	const f = preview.frame;
	if (!p || !f || !shown) return null;
	return { left: (p.x * shown.width) / f.width, top: (p.y * shown.height) / f.height, seq: p.seq };
});

function onPaste(e: ClipboardEvent): void {
	const text = e.clipboardData?.getData('text/plain');
	if (text) preview.input({ kind: 'text', text });
}
</script>

<section class="preview" aria-label={t('preview.title')}>
	<div class="bar">
		<button class="icon" title={t('preview.back')} aria-label={t('preview.back')} disabled={!preview.state.open} onclick={() => preview.nav('back')}>‹</button>
		<button class="icon" title={t('preview.forward')} aria-label={t('preview.forward')} disabled={!preview.state.open} onclick={() => preview.nav('forward')}>›</button>
		<button class="icon" title={t('preview.reload')} aria-label={t('preview.reload')} disabled={!preview.state.open} onclick={() => preview.nav('reload')}>↻</button>
		<input
			class="address"
			type="text"
			spellcheck="false"
			placeholder={t('preview.address')}
			bind:value={address}
			onfocus={() => (editing = true)}
			onblur={() => (editing = false)}
			onkeydown={(e) => {
				if (e.key === 'Enter') {
					void preview.openUrl(address);
					e.currentTarget.blur();
				}
				if (e.key === 'Escape') e.currentTarget.blur();
			}}
		/>
		<button
			class="mode"
			class:on={!preview.state.phone}
			disabled={!preview.state.open}
			onclick={() => preview.device(false)}>{t('preview.desktop')}</button
		>
		<button
			class="mode"
			class:on={preview.state.phone}
			disabled={!preview.state.open}
			onclick={() => preview.device(true)}>{t('preview.phone')}</button
		>
		<button class="icon" title={t('preview.close')} aria-label={t('preview.close')} onclick={() => preview.close()}>×</button>
	</div>
	<div class="view" bind:this={view}>
		{#if preview.frame && shown}
			<!-- A remote screen: it takes the mouse and every key. -->
			<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
			<div
				class="screen"
				role="application"
				aria-label={preview.state.title}
				tabindex="0"
				bind:this={screen}
				style:width="{shown.width}px"
				style:height="{shown.height}px"
				onpointerdown={(e) => onPointer(e, 'mousePressed')}
				onpointerup={(e) => onPointer(e, 'mouseReleased')}
				onpointermove={onMove}
				onwheel={onWheel}
				onkeydown={(e) => onKey(e, 'keyDown')}
				onkeyup={(e) => onKey(e, 'keyUp')}
				onpaste={onPaste}
				oncontextmenu={(e) => e.preventDefault()}
			>
				<img src={preview.frame.src} alt="" draggable="false" />
				{#if cursor}
					<div
						class="cursor"
						class:hidden={!cursorShown}
						style:left="{cursor.left}px"
						style:top="{cursor.top}px"
					>
						{#key cursor.seq}<span class="ring"></span>{/key}
						<svg viewBox="0 0 16 20" width="16" height="20" aria-hidden="true">
							<path d="M1 1 L1 16 L5 12 L8 19 L11 17.6 L8 11 L14 11 Z" />
						</svg>
					</div>
				{/if}
			</div>
		{/if}
	</div>
</section>

<style>
	.preview {
		display: flex;
		flex-direction: column;
		min-width: 0;
		height: 100%;
		background: var(--bg-main);
	}
	.bar {
		display: flex;
		align-items: center;
		gap: 4px;
		height: 40px;
		flex: none;
		padding: 0 8px;
		border-bottom: 1px solid var(--border);
	}
	.icon {
		width: 28px;
		height: 28px;
		padding: 0;
		border: none;
		background: none;
		font-size: 17px;
		color: var(--fg-muted);
	}
	.icon:not(:disabled):hover {
		background: var(--bg-hover);
		color: var(--fg);
	}
	.address {
		flex: 1;
		min-width: 60px;
		height: 28px;
		font-size: 12px;
	}
	.mode {
		width: 76px;
		height: 28px;
		padding: 0 6px;
		font-size: 12px;
		color: var(--fg-muted);
	}
	.mode.on {
		color: var(--fg);
		border-color: var(--accent);
	}
	.view {
		flex: 1;
		min-height: 0;
		display: grid;
		place-items: center;
		overflow: hidden;
		background: var(--bg-panel);
	}
	.screen {
		position: relative;
		outline: none;
		overflow: hidden;
	}
	img {
		display: block;
		width: 100%;
		height: 100%;
		user-select: none;
		pointer-events: none;
	}
	.cursor {
		position: absolute;
		width: 0;
		height: 0;
		pointer-events: none;
		transition:
			left 0.4s ease,
			top 0.4s ease,
			opacity 0.3s;
	}
	.cursor.hidden {
		opacity: 0;
	}
	.cursor svg {
		position: absolute;
		left: -1px;
		top: -1px;
		filter: drop-shadow(0 1px 1px rgba(0, 0, 0, 0.4));
	}
	.cursor path {
		fill: var(--accent);
		stroke: #fff;
		stroke-width: 1.2;
		stroke-linejoin: round;
	}
	.ring {
		position: absolute;
		left: -14px;
		top: -14px;
		width: 28px;
		height: 28px;
		border: 2px solid var(--accent);
		border-radius: 50%;
		opacity: 0;
		animation: ring 0.6s ease-out 0.4s;
	}
	@keyframes ring {
		from {
			transform: scale(0.3);
			opacity: 1;
		}
		to {
			transform: scale(1.4);
			opacity: 0;
		}
	}
</style>
