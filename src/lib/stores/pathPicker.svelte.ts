//! In-app folder/file picker (permanent Linux fix). The native dialogs of
//! plugin-dialog render through the platform GTK stack — inside the
//! AppImage's bundled GTK that stack aborts the whole app when it renders
//! an icon (glycin-era gdk-pixbuf without loaders), on any machine whose
//! library layout differs from the build host. The picker here uses the
//! webview only, so folder/save choices work everywhere.

/** One picker request; the modal component reads it from the store. */
export interface PickerOptions {
	mode: 'folder' | 'open' | 'save';
	/** Shown as the dialog heading. */
	title?: string;
	/** File-type whitelist (extensions, case-insensitive). */
	filters?: { name: string; extensions: string[] }[];
	/** save: suggested full path; folder/open: starting folder. */
	defaultPath?: string;
	multiple?: boolean;
}

class PathPickerStore {
	/** The open request, null when closed. One picker at a time. */
	request = $state<PickerOptions | null>(null);

	private resolve: ((v: string | string[] | null) => void) | null = null;

	/** Open the picker; resolves with the chosen path(s), null on cancel. */
	pick(opts: PickerOptions): Promise<string | string[] | null> {
		return new Promise((resolve) => {
			// A second pick while one is open cancels the first: its caller
			// gets null instead of a promise that never settles.
			this.done(null);
			this.resolve = resolve;
			this.request = opts;
		});
	}

	/** The modal closes: hand the result back to the awaiting caller. */
	done(result: string | string[] | null): void {
		this.request = null;
		const resolve = this.resolve;
		this.resolve = null;
		resolve?.(result);
	}
}

export const pathPicker = new PathPickerStore();