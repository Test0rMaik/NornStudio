<script lang="ts">
/**
 * Workspace: the project work base (0.33.0). The section grew its first
 * option, so the old empty state is gone — future options appear here as
 * rows and groups, the registry idea made visible.
 */
import { pathPicker } from '../../stores/pathPicker.svelte';
import { t } from '../../i18n';
import { settings } from '../../stores/settings.svelte';
import SettingsSection from './SettingsSection.svelte';
import SettingGroup from './SettingGroup.svelte';
import SettingRow from './SettingRow.svelte';

/** The picker only produces absolute paths; setWorkBase refuses the rest. */
async function pickBase(): Promise<void> {
	const folder = await pathPicker.pick({ mode: 'folder', title: t('settings.workBaseSet') });
	if (typeof folder !== 'string') return;
	settings.setWorkBase(folder);
}
</script>

<SettingsSection title={t('settings.workspace')} subtitle={t('settings.workspaceHint')}>
	<SettingGroup>
		<SettingRow label={t('settings.workBase')} hint={t('settings.workBaseHint')}>
			{#if settings.workBase}
				<span class="path" title={settings.workBase}>{settings.workBase}</span>
				<button type="button" onclick={() => void pickBase()}>
					{t('settings.workBaseChange')}
				</button>
				<button type="button" class="link" onclick={() => settings.setWorkBase('')}>
					{t('settings.workBaseClear')}
				</button>
			{:else}
				<button type="button" onclick={() => void pickBase()}>
					{t('settings.workBaseSet')}
				</button>
			{/if}
		</SettingRow>
	</SettingGroup>
</SettingsSection>

<style>
	.path {
		font-size: 12px;
		color: var(--fg-muted);
		max-width: 320px;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.link {
		padding: 0;
		border: none;
		background: none;
		font-size: 12px;
		color: var(--accent);
	}
</style>