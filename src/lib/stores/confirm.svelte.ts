//! In-app confirmation dialog, the same pattern as the path picker: the
//! native `window.confirm` renders through the platform GTK stack —
//! unstyled, off-theme, and (as with the picker) fragile inside the
//! AppImage's bundled GTK. The dialog here uses the webview only, so every
//! confirmation looks like the app everywhere.

/** One confirmation request; the modal component reads it from the store. */
export interface ConfirmOptions {
	/** The question. `\n` in the message renders as a line break. */
	message: string;
	/** Optional short heading above the message. */
	title?: string;
	/** Label of the positive answer; defaults to the built-in "OK". */
	confirmLabel?: string;
	/** Label of the negative answer; defaults to the built-in "Cancel". */
	cancelLabel?: string;
}

class ConfirmStore {
	/** The open request, null when closed. One dialog at a time. */
	request = $state<ConfirmOptions | null>(null);

	private resolve: ((v: boolean) => void) | null = null;

	/** Ask; resolves true on confirm, false on cancel (Escape, backdrop,
	 *  Cancel). A second ask while one is open cancels the first: its caller
	 *  gets false instead of a promise that never settles. */
	ask(opts: ConfirmOptions): Promise<boolean> {
		return new Promise((resolve) => {
			this.done(false);
			this.resolve = resolve;
			this.request = opts;
		});
	}

	/** The modal closes: hand the answer back to the awaiting caller. */
	done(result: boolean): void {
		this.request = null;
		const resolve = this.resolve;
		this.resolve = null;
		resolve?.(result);
	}
}

export const confirm = new ConfirmStore();