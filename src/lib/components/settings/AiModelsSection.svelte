<script lang="ts">
/**
 * AI & Models: the local-server scan (status + "Scan now"), the tools
 * module's scan options (its manifest declares them here), and the door to
 * the provider manager. The scan rows render from the schema, so a module
 * adding a scan option later shows up without touching this file.
 */
import { t } from '../../i18n';
import { tools } from '../../stores/tools.svelte';
import { sectionSchemas } from './settingsSections';
import SettingsSection from './SettingsSection.svelte';
import SettingGroup from './SettingGroup.svelte';
import SettingRow from './SettingRow.svelte';
import SchemaSetting from './SchemaSetting.svelte';
import ProviderManager from '../../views/ProviderManager.svelte';

let providersOpen = $state(false);

const scanSchemas = $derived(sectionSchemas('ai'));

/** Live status line: what the last scan found; when this session has no
 *  results yet, the persisted stamp says when the last one ran; otherwise
 *  that none ever ran. */
const serverStatus = $derived.by(() => {
	if (tools.scanning) return t('tools.scanning');
	if (tools.lastScanAt !== null && tools.tools.length > 0) {
		return t('settings.detected').replace('{n}', String(tools.tools.length));
	}
	if (tools.lastScanAt !== null) {
		return t('settings.lastScanned').replace(
			'{time}',
			new Date(tools.lastScanAt).toLocaleString()
		);
	}
	return t('settings.neverScanned');
});
</script>

<SettingsSection title={t('settings.aiModels')} subtitle={t('settings.aiModelsHint')}>
	<SettingGroup>
		<SettingRow label={t('settings.localServers')} hint={t('settings.localServersHint')}>
			<span class="status">{serverStatus}</span>
			<button type="button" disabled={tools.scanning} onclick={() => void tools.scan()}>
				{t('settings.scanNow')}
			</button>
		</SettingRow>
		{#each scanSchemas as row (row.moduleId + row.schema.key)}
			<SchemaSetting moduleId={row.moduleId} schema={row.schema} />
		{/each}
	</SettingGroup>

	<SettingGroup>
		<SettingRow label={t('settings.providers')} hint={t('settings.providersHint')}>
			<button type="button" onclick={() => (providersOpen = true)}>
				{t('settings.manageProviders')}
			</button>
		</SettingRow>
	</SettingGroup>
</SettingsSection>

{#if providersOpen}
	<ProviderManager onclose={() => (providersOpen = false)} />
{/if}

<style>
	.status {
		font-size: 12px;
		color: var(--fg-muted);
		white-space: nowrap;
	}
</style>