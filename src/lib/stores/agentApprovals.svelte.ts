/** Chain-worker approvals (Phase 11b). A chain's worker turns park on the
 *  normal approval cards, but their events travel on the WORKER's stream
 *  channel (`chat://{worker task id}`) — no chat view listens there. This
 *  store subscribes to exactly those channels while a worker is live and
 *  re-surfaces the cards in the launching conversation's chat tab, where
 *  the existing decision command (`chatToolDecision`) answers them.
 *
 *  Event-driven by design: the `agent://tasks` snapshot tells it which
 *  worker turns exist, and each worker's own channel delivers its parked
 *  cards. No `$effect` — stores sync through explicit methods only. */

import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { agentTasksSnapshot, type AgentTask, type FileDiff } from '../ipc';

export type ApprovalClass = 'write' | 'command' | 'browse' | 'tool';

/** One worker approval card, mapped from the wire event. */
export interface AgentApproval {
	/** The approval id (`{worker channel}:{n}`) — what the decision answers. */
	id: string;
	/** The launching conversation the card belongs to. */
	conversation: string | null;
	/** The worker task that parked on it. */
	workerId: string;
	/** The worker's label (its assignment title). */
	workerLabel: string;
	class: ApprovalClass;
	target: string;
	argv: string[];
	cwd: string;
	always: boolean;
	forFolder: boolean;
	grantKind: string | null;
	grantTarget: string | null;
	diff: FileDiff | null;
	sensitive: boolean;
	/** Asks in every mode: a switch to auto does not answer it. */
	held: boolean;
}

/** The wire shape of `ChatEvent::ApprovalRequest` (snake_case). */
interface WireApproval {
	id: string;
	class: ApprovalClass;
	target: string;
	argv: string[];
	cwd: string;
	always: boolean;
	for_folder: boolean;
	grant_kind: string | null;
	grant_target: string | null;
	diff: FileDiff | null;
	sensitive: boolean;
	held?: boolean;
}

class AgentApprovalsStore {
	/** Cards waiting for the user, in arrival order. */
	pending = $state<AgentApproval[]>([]);

	/** worker task id → unlisten; one listener per live worker. The
	 *  placeholder entry claims the slot while `listen` resolves, so a
	 *  second snapshot cannot start a duplicate listener. */
	private listeners = new Map<string, UnlistenFn>();

	constructor() {
		void listen<AgentTask[]>('agent://tasks', (event) => this.sync(event.payload)).catch(
			() => undefined
		);
		// Late attach: a worker that parked before this page loaded.
		void agentTasksSnapshot()
			.then((tasks) => this.sync(tasks))
			.catch(() => undefined);
	}

	private static isLive(task: AgentTask): boolean {
		return task.status === 'running' || task.status === 'waiting_approval';
	}

	/** Reconcile listeners + cards with the latest task snapshot. */
	private sync(tasks: AgentTask[]): void {
		const liveWorkers = new Map<string, AgentTask>();
		for (const task of tasks) {
			if (task.kind === 'worker' && AgentApprovalsStore.isLive(task)) {
				liveWorkers.set(task.id, task);
			}
		}
		// Workers gone (finished, failed, stopped): their channel's cards
		// die with the parked turn — Rust purges them — so a card kept
		// here would answer into nothing.
		for (const [id, unlisten] of this.listeners) {
			if (!liveWorkers.has(id)) {
				unlisten();
				this.listeners.delete(id);
			}
		}
		for (const [id, task] of liveWorkers) {
			if (this.listeners.has(id)) continue;
			this.listeners.set(id, () => undefined);
			const workerId = id;
			const conversation = task.conversation;
			const label = task.label;
			void listen<{ type: string }>(`chat://${workerId}`, (event) => {
				if (event.payload.type !== 'approval_request') return;
				const wire = event.payload as unknown as WireApproval;
				this.push({
					id: wire.id,
					conversation,
					workerId,
					workerLabel: label,
					class: wire.class,
					target: wire.target,
					argv: wire.argv,
					cwd: wire.cwd,
					always: wire.always,
					forFolder: wire.for_folder,
					grantKind: wire.grant_kind,
					grantTarget: wire.grant_target,
					diff: wire.diff,
					sensitive: wire.sensitive,
					held: wire.held === true
				});
			})
				.then((unlisten) => {
					this.listeners.set(workerId, unlisten);
				})
				.catch(() => this.listeners.delete(workerId));
		}
		this.pending = this.pending.filter((card) => liveWorkers.has(card.workerId));
	}

	private push(card: AgentApproval): void {
		if (this.pending.some((x) => x.id === card.id)) return;
		this.pending = [...this.pending, card];
	}

	/** The card leaves when its answer goes out (the view clears it
	 *  optimistically and restores it when the decision fails). */
	remove(id: string): void {
		this.pending = this.pending.filter((x) => x.id !== id);
	}

	/** Puts a card back after a failed decision. */
	restore(card: AgentApproval): void {
		this.push(card);
	}
}

export const agentApprovals = new AgentApprovalsStore();