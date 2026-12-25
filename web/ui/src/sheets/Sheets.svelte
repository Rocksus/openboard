<!-- The one open sheet (ui.sheet). -->
<script lang="ts">
  import { ui } from '../lib/ui.svelte'
  import CommitSheet from './CommitSheet.svelte'
  import LinkSheet from './LinkSheet.svelte'
  import ModuleSheet from './ModuleSheet.svelte'
  import Palette from './Palette.svelte'
  import ProjectSheet from './ProjectSheet.svelte'
  import ProjectsSheet from './ProjectsSheet.svelte'
  import SettingsSheet from './SettingsSheet.svelte'
  import ShareSheet from './ShareSheet.svelte'
  import TaskSheet from './TaskSheet.svelte'
</script>

{#key ui.sheet}
  {#if ui.sheet?.kind === 'task'}<TaskSheet task={ui.sheet.task} laneId={ui.sheet.laneId} />
  {:else if ui.sheet?.kind === 'project'}<ProjectSheet project={ui.sheet.project} />
  {:else if ui.sheet?.kind === 'projects'}<ProjectsSheet />
  {:else if ui.sheet?.kind === 'share'}<ShareSheet project={ui.sheet.project} />
  {:else if ui.sheet?.kind === 'module'}<ModuleSheet module={ui.sheet.module} />
  {:else if ui.sheet?.kind === 'link'}<LinkSheet task={ui.sheet.task} />
  {:else if ui.sheet?.kind === 'commit'}<CommitSheet details={ui.sheet.details} />
  {:else if ui.sheet?.kind === 'settings'}<SettingsSheet pane={ui.sheet.pane} />
  {:else if ui.sheet?.kind === 'palette'}<Palette />{/if}
{/key}
