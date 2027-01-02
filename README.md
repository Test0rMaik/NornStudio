# Norn Studio

A fast, standalone desktop development environment that puts AI agents and
LLM models from multiple providers — Claude, OpenAI, Gemini, Ollama, and any
OpenAI-compatible endpoint (including remote llama.cpp hosts) — to work on
your code: chat turns can read and write files in an open workspace, search
and fetch the web, run shell commands behind per-command approval, and draw
on reusable skills and instruction rules.

![Norn Studio: explorer tree on the left, a chat turn with its tool lines and a finished answer in the middle](assets/screenshots/studio.png)

Built with [Tauri 2](https://tauri.app) (Rust) and
[SvelteKit 3](https://svelte.dev) (Svelte 5, strict TypeScript). One binary,
one start: the Rust backend and the UI load together; every feature ships as
an **extensible module** you can activate and configure in
Settings → Modules.

## What's in it

### Chat & models

- **Provider registry** — per-conversation provider/model selection; local AI
  tools (Ollama, llama.cpp, LM Studio, ComfyUI, Imagination Studio) are
  discovered and probed on the machine and registered hosts, and become
  providers in one click. The model picker knows which servers answer: a
  model of a silent server is greyed out and cannot be picked.
- **Context guard** — a live slot/throughput strip, per-conversation context
  windows probed from the local servers, and auto-compaction that keeps long
  conversations inside the window.
- **Approval & decision cards** — every command waits for an explicit
  approval card (or a per-conversation auto-approve toggle); the model can
  park a turn on an option card and ask a real question; messages typed
  while a turn runs queue up and go out when it ends.
- **Skills & rules** — Markdown skill documents invoked in chat with `/name`;
  three instruction scopes injected into every turn (the global
  `~/.agents/AGENTS.md`, the open project's `AGENTS.md` / `NORN.md`, and
  per-provider instructions).
- **Checkpoints & memory** — up to ten rewind snapshots per conversation,
  taken before every auto-compaction, and an optional per-conversation
  memory doc.

### Working on code

- **Workspace file tools** — with a folder open, the model lists, reads and
  writes files through a tool loop; it changes single passages
  (`edit_file`) instead of writing whole files, and every change shows up
  live in the explorer tree.
- **Change review & undo** — every write is journaled with a kept backup, so
  the review pane shows its diff and takes it back.
- **Editor & source control** — CodeMirror 6 with syntax highlighting for
  eleven languages in both themes; a GitHub-style SCM pane (stage, commit,
  diff, branch switch, pull/push) and a repository page with the commit
  graph and the origin repo's open pull requests and issues. GitHub
  credentials live in the same vault as provider keys and never leave the
  machine.
- **Project workspaces** — register folders as projects; each keeps its own
  chats, tabs, default model and last view. Chat tabs stream in parallel,
  reorder by drag, and close with middle-click.
- **In-app picker** — folder and file choices happen in an in-app dialog
  (path bar, folder browser, name field) instead of the native one, so
  choosing works the same on every Linux machine.

![The in-app folder picker: path bar, folder browser, and the Open here / Cancel buttons](assets/screenshots/picker.png)

### Agents

- **Agent chains** — one launch runs the goal as a team: a planner reads the
  workspace and splits it into parallel workers under the usual approval
  cards, and an optional reviewer checks the combined diff. The Agents view
  renders the task tree and its approvals.
- **Follow view & audits** — the live task tree (conversation → task → tool
  steps, per-task stop), specialist review workflows, and a stack-aware
  audit pipeline whose findings open in the editor at the line.

### Tools & reach

- **Terminal & web preview** — a panel shows the output of the commands the
  model runs; a panel beside the chat drives a real browser in a desktop or
  phone view, which the model reads, clicks, types through and screenshots.
- **MCP servers** — tools of outside MCP servers (program or HTTP address)
  join the tool loop; every call asks first, "always" holds for one tool in
  one conversation.
- **Web access behind a strict guard** — `web_search` and `web_fetch` with
  http/https only, every DNS answer checked against private/link-local/
  metadata space, the chosen address pinned on the connection, redirects
  re-guarded hop by hop.
- **Image generation** — a `generate_image` tool renders images on the
  connected ComfyUI server across five verified diffusion families and
  returns the saved file's path.

## Development

```sh
npm install          # frontend dependencies (use npm ci for reproducible builds)
npm run dev:debug    # run the app with mandatory debugging (inspector + log)
npm run check        # svelte-check (strict TypeScript)
npm run tauri build  # release bundle (.deb / .AppImage / .rpm on Linux)
```

Quality gates (run before every commit):

```sh
cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && cargo audit
npm run check && npm audit --audit-level=high
```

## Branches & releases

- **`develop`** is the integration branch: all work, pull requests and issue
  fixes land here; it is the repository's default branch.
- **`main`** only advances via controlled releases merged from `develop` —
  never with everyday commits. A release is a reviewed PR `develop` → `main`.

### In-app updates (maintainers)

The release job signs the packages the updater can install in place
(AppImage, NSIS, MSI) with a minisign key and attaches a `latest.json`
feed; the app offers them from the About page. Auto-update works from the
release AFTER the one that ships this step — the packages it replaces carry
no updater yet, so releases up to 0.49.0 keep the manual flow.

- **Key:** `~/.config/norn-updater/norn-updater.key{,.pub}`, generated with
  `minisign -G -W` (minisign 2 — SLH-DSA, no password). Do NOT use
  `tauri signer generate`: its key format is unreadable by the minisign CLI
  and its signatures are rejected. The public key is the base64 of the
  `.pub` file in `tauri.conf.json` (`plugins.updater.pubkey`); `scripts/
  sign-update.sh` reads it from there and verifies every signature with it
  before the feed is written.
- **Secret:** `UPDATE_SIGNING_KEY` = the file contents of the private key,
  set as a repository secret. Only the release job sees it; the build jobs
  never do. A release without the secret fails closed — no unsigned feed
  ever ships.
- **Backup:** keep the private key offline (password manager). Lost key =
  no future in-app updates, only manual ones.
- **Testing:** a debug build takes any feed address via `NORN_UPDATE_URL`.

## License

MIT