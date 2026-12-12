<script lang="ts">
/**
 * Agents & Rules: nothing to configure yet — same empty state as Workspace,
 * ready for the day agent behaviour or rule options become settings.
 */
import { t } from '../../i18n';
import SettingsSection from './SettingsSection.svelte';
import EmptyState from './EmptyState.svelte';
</script>

<SettingsSection title={t('settings.agentsRules')} subtitle={t('settings.agentsRulesHint')}>
	<EmptyState title={t('settings.agentsEmpty')} hint={t('settings.agentsEmptyHint')} />
</SettingsSection>