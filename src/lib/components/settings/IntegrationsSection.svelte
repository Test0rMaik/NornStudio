<script lang="ts">
/**
 * Integrations: the GitHub connection (server URL from the module's schema
 * plus a live Connected badge) and the MCP servers. Both are module/
 * feature surfaces; the settings page only shows their controls and status —
 * the token vault and repository list stay on the GitHub page.
 */
import { onMount } from 'svelte';
import { t } from '../../i18n';
import { githubAuthStatus } from '../../ipc';
import { moduleName, sectionSchemas } from './settingsSections';
import SettingsSection from './SettingsSection.svelte';
import SettingGroup from './SettingGroup.svelte';
import SettingRow from './SettingRow.svelte';
import SchemaSetting from './SchemaSetting.svelte';
import McpSettings from '../../components/McpSettings.svelte';

let githubConnected = $state<boolean | null>(null);
onMount(() => {
	githubAuthStatus()
		.then((s) => (githubConnected = s.token_present))
		.catch(() => (githubConnected = false));
});

const githubName = $derived(moduleName({ id: 'core.github', name: 'GitHub' }));
const integrationSchemas = $derived(sectionSchemas('integrations'));
</script>

<SettingsSection
	title={t('settings.integrations')}
	subtitle={t('settings.integrationsHint')}
>
	<SettingGroup>
		<SettingRow
			label={githubName}
			hint={t('settings.githubHint')}
			badge={githubConnected === null ? undefined : githubConnected ? t('settings.connected') : t('settings.notConnected')}
			badgeTone={githubConnected ? 'ok' : 'neutral'}
		/>
		{#each integrationSchemas as row (row.moduleId + row.schema.key)}
			<SchemaSetting moduleId={row.moduleId} schema={row.schema} />
		{/each}
	</SettingGroup>

	<div class="mcp-block">
		<p class="group-label">{t('mcp.title')}</p>
		<McpSettings />
	</div>
</SettingsSection>

<style>
	.mcp-block {
		display: flex;
		flex-direction: column;
	}
	.group-label {
		font-size: 11px;
		font-weight: 600;
		letter-spacing: 0.05em;
		text-transform: uppercase;
		color: var(--fg-muted);
		margin: 0 0 8px;
	}
</style>