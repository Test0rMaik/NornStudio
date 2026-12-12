<script lang="ts">
/**
 * About: the app version and the per-module version table — the version
 * numbers moved here when Modules became switches-only.
 */
import { onMount } from 'svelte';
import { t } from '../../i18n';
import { appInfo, type AppInfo } from '../../ipc';
import { allModules } from '../../modules/registry';
import { moduleName } from './settingsSections';
import SettingsSection from './SettingsSection.svelte';
import SettingGroup from './SettingGroup.svelte';
import SettingRow from './SettingRow.svelte';

let info = $state<AppInfo | null>(null);
onMount(() => {
	appInfo()
		.then((i) => (info = i))
		.catch(() => {});
});

const modules = $derived(allModules());
</script>

<SettingsSection title={t('settings.about')} subtitle={t('settings.aboutHint')}>
	<SettingGroup>
		{#if info}
			<SettingRow label={t('settings.appVersion')}>
				<span class="muted">{info.name} {info.version}</span>
			</SettingRow>
		{/if}
	</SettingGroup>

	<SettingGroup label={t('settings.moduleVersions')}>
		{#each modules as mod (mod.id)}
			<SettingRow label={moduleName(mod)}>
				<span class="muted">v{mod.version}</span>
			</SettingRow>
		{/each}
	</SettingGroup>
</SettingsSection>

<style>
	.muted {
		font-size: 12px;
		color: var(--fg-muted);
	}
</style>