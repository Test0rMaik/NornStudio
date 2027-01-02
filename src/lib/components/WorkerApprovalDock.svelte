<!-- Chain worker approvals (Phase 11b): the worker turns of a chain park
     on the normal approval cards, but their events travel on the worker's
     own stream channel (`chat://{worker task id}`) — no view listens
     there. The store subscribes to exactly those channels while a worker
     is live; this dock renders the parked cards where the chain lives,
     the Agents view (user decision 2027-01-02: answering them by jumping
     to the chat was rejected as illogical), and the answer goes through
     the same decision command as a stream card. -->
<script lang="ts">
import { t } from '../i18n';
import { chat } from '../stores/chat.svelte';
import { agentApprovals, type AgentApproval } from '../stores/agentApprovals.svelte';
import { chatToolDecision } from '../ipc';
import { commandLine } from '../commandline';
import DiffText from './DiffText.svelte';

/** The card's "always" when it covers more than the line. */
const GRANT_LABELS: Record<string, string> = {
	read: 'chat.approvalAlwaysRead',
	send: 'chat.approvalAlwaysSend',
	ssh: 'chat.approvalAlwaysSsh',
	powershell: 'chat.approvalAlwaysPowershell',
	desktop: 'chat.approvalAlwaysDesktop'
};

/** Per-card deny reasons, keyed by approval id. */
let denyWhys = $state<Record<string, string>>({});

/** Answers a chain worker's parked approval through the same decision
 *  command as a stream card: the card clears optimistically and comes
 *  back when the answer fails to land. */
function resolve(
	card: AgentApproval,
	decision: 'allow' | 'always' | 'deny',
	reason = ''
): void {
	agentApprovals.remove(card.id);
	void chatToolDecision(card.id, decision, reason).catch(() => agentApprovals.restore(card));
	if (decision === 'always' && card.forFolder) {
		if (card.class === 'write') chat.writeAccess = true;
		else chat.commandAccess = true;
	}
}
</script>

{#if agentApprovals.pending.length > 0}
	<div class="pending-dock">
		{#each agentApprovals.pending as card (card.id)}
			<div class="approval-card">
				<p class="approval-title">
					{t('agents.workerApproval')} — {card.workerLabel}
				</p>
				{#if card.class === 'write'}
					<div class="approval-argv">
						<span class="approval-arg">{card.target}</span>
					</div>
					{#if card.sensitive}
						<p class="approval-note">{t('chat.approvalSensitiveNote')}</p>
					{/if}
					{#if card.diff?.text}
						<DiffText diff={card.diff} />
					{/if}
				{:else if card.class === 'command'}
					<!-- One quoted line per argument, exactly as the
					     stream card: boundaries stay visible. -->
					<div class="approval-argv">
						<span class="approval-arg">{commandLine(card.argv)}</span>
					</div>
				{:else}
					<div class="approval-argv">
						<span class="approval-arg">{card.target}</span>
					</div>
				{/if}
				{#if card.class === 'write' || card.class === 'command'}
					<p class="approval-cwd">{card.cwd}</p>
				{/if}
				<div class="approval-actions">
					<button class="approval-run" onclick={() => resolve(card, 'allow')}>
						{t(card.class === 'write' ? 'chat.approvalWrite' : 'chat.approvalRun')}
					</button>
					{#if card.always}
						<button onclick={() => resolve(card, 'always')}>
							{#if card.grantKind}
								{t(GRANT_LABELS[card.grantKind] ?? 'chat.approvalAlways').replace(
									'{host}',
									card.grantTarget ?? ''
								)}
							{:else}
								{t(
									card.class === 'write'
										? 'chat.approvalAlwaysWrite'
										: card.forFolder
											? 'chat.approvalAlwaysCommands'
											: 'chat.approvalAlways'
								)}
							{/if}
						</button>
					{/if}
					<button
						class="approval-deny"
						onclick={() => resolve(card, 'deny', denyWhys[card.id] ?? '')}
					>
						{t('chat.approvalDeny')}
					</button>
					<input
						class="approval-why"
						bind:value={denyWhys[card.id]}
						placeholder={t('chat.approvalWhy')}
						aria-label={t('chat.approvalWhy')}
						maxlength="500"
					/>
				</div>
			</div>
		{/each}
	</div>
{/if}

<style>
	/* Sticks to the bottom of the scrollport while the Agents page scrolls,
	   so a parked worker never waits unseen behind the task list. */
	.pending-dock {
		position: sticky;
		bottom: 8px;
		z-index: 5;
		max-height: 60%;
		overflow-y: auto;
		margin: 8px 0 0;
		border-radius: 12px;
		background: var(--bg-panel);
		box-shadow: 0 6px 18px rgba(0, 0, 0, 0.25);
	}
	.pending-dock > :global(div) {
		margin: 0;
	}
	.approval-card {
		border: 1px solid var(--border);
		border-radius: 8px;
		padding: 10px 12px;
		margin: 6px 0;
		display: flex;
		flex-direction: column;
		gap: 6px;
		background: var(--bg-elevated, var(--bg));
	}
	.approval-title {
		margin: 0;
		font-size: 12px;
		font-weight: 600;
	}
	.approval-argv {
		font-family: monospace;
		font-size: 12px;
		background: var(--bg-code, rgba(0, 0, 0, 0.25));
		border-radius: 4px;
		padding: 6px 8px;
		display: flex;
		flex-direction: column;
		gap: 2px;
	}
	.approval-arg {
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}
	.approval-cwd {
		margin: 0;
		font-size: 11px;
		color: var(--fg-muted);
		font-family: monospace;
		overflow-wrap: anywhere;
	}
	.approval-note {
		margin: 4px 0 0;
		font-size: 11px;
		color: var(--fg-muted);
	}
	.approval-actions {
		display: flex;
		gap: 8px;
	}
	.approval-actions button {
		font-size: 12px;
		padding: 4px 12px;
		border-radius: 6px;
	}
	.approval-run {
		font-weight: 600;
	}
	.approval-why {
		flex: 1;
		min-width: 0;
		height: 26px;
		padding: 0 8px;
		font-size: 12px;
	}
	.approval-deny {
		color: var(--fg-error);
	}
</style>