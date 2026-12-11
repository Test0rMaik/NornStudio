/** Which highlighting a file or a code block gets. */
import { StreamLanguage, type LanguageSupport } from '@codemirror/language';
import { javascript } from '@codemirror/lang-javascript';
import { json } from '@codemirror/lang-json';
import { markdown } from '@codemirror/lang-markdown';
import { rust } from '@codemirror/lang-rust';
import { python } from '@codemirror/lang-python';
import { yaml } from '@codemirror/lang-yaml';
import { css } from '@codemirror/lang-css';
import { html } from '@codemirror/lang-html';
import { xml } from '@codemirror/lang-xml';
import { sql } from '@codemirror/lang-sql';
import { cpp } from '@codemirror/lang-cpp';
import { csharp, java, kotlin } from '@codemirror/legacy-modes/mode/clike';
import { go } from '@codemirror/legacy-modes/mode/go';
import { powerShell } from '@codemirror/legacy-modes/mode/powershell';
import { properties } from '@codemirror/legacy-modes/mode/properties';
import { shell } from '@codemirror/legacy-modes/mode/shell';
import { toml } from '@codemirror/legacy-modes/mode/toml';
import { vb } from '@codemirror/legacy-modes/mode/vb';

type Lang = LanguageSupport | StreamLanguage<unknown>;

const stream = (mode: Parameters<typeof StreamLanguage.define>[0]): Lang =>
	StreamLanguage.define(mode);

const BY_EXT: [string, () => Lang][] = [
	['ts tsx js jsx mjs cjs typescript javascript', () => javascript({ typescript: true, jsx: true })],
	['json jsonc', () => json()],
	['md markdown', () => markdown()],
	['rs rust', () => rust()],
	['py python', () => python()],
	['yaml yml', () => yaml()],
	['css', () => css()],
	['html htm svelte vue', () => html()],
	['xml svg xaml csproj vbproj fsproj props targets config resx', () => xml()],
	['sql', () => sql()],
	['c cc cpp cxx h hh hpp hxx c++', () => cpp()],
	['sh bash zsh ksh shell', () => stream(shell)],
	['cs csharp c#', () => stream(csharp)],
	['vb vbnet vb.net', () => stream(vb)],
	['ps1 psm1 powershell pwsh', () => stream(powerShell)],
	['java', () => stream(java)],
	['kt kts kotlin', () => stream(kotlin)],
	['go golang', () => stream(go)],
	['toml', () => stream(toml)],
	['ini properties .editorconfig .gitconfig', () => stream(properties)]
];

const makers = new Map<string, () => Lang>();
for (const [names, make] of BY_EXT) {
	for (const name of names.split(' ')) makers.set(name, make);
}
const made = new Map<() => Lang, Lang>();

/** By file extension or by the name on a code block; null when unknown. */
export function languageFor(ext: string): Lang | null {
	const make = makers.get(ext.toLowerCase());
	if (!make) return null;
	let lang = made.get(make);
	if (!lang) {
		lang = make();
		made.set(make, lang);
	}
	return lang;
}
