<!-- Every project: order, archive, and the way back from it. -->
<script lang="ts">
  import Ellipsis from '@lucide/svelte/icons/ellipsis'
  import Users from '@lucide/svelte/icons/users'
  import Modal from '../components/Modal.svelte'
  import ProjectIcon from '../components/ProjectIcon.svelte'
  import { app } from '../lib/app.svelte'
  import { projectMenu } from '../lib/menus'
  import type { Project } from '../lib/types'
  import { ui } from '../lib/ui.svelte'

  const archived = $derived(app.allProjects.filter((project) => project.archived))
  const go = (project: Project) => {
    ui.close()
    void app.openProject(project.id)
  }
</script>

{#snippet line(project: Project)}
  <div class="row line">
    <button class="row grow" onclick={() => go(project)}>
      <ProjectIcon icon={project.icon} size={18} /><strong class="cut">{project.name}</strong><span class="dim small">{project.key}</span>
      {#if project.people > 1}<span class="dim small row people"><Users size={12} />{project.people}</span>{/if}
    </button>
    <button class="icon" aria-label="{project.name} menu" aria-haspopup="menu" onclick={(event) => ui.openMenu(event, projectMenu(project))}><Ellipsis size={15} /></button>
  </div>
{/snippet}

<Modal title="Projects">
  {#each app.projects as project (project.id)}{@render line(project)}{:else}<p class="dim">No projects yet.</p>{/each}
  {#if archived.length > 0}<h2 class="dim">Archived</h2>{#each archived as project (project.id)}{@render line(project)}{/each}{/if}
  {#snippet footer()}<button class="button primary" onclick={() => ui.open({ kind: 'project', project: null })}>New project</button>{/snippet}
</Modal>

<style>
  .line { padding: 2px 4px 2px 8px; border-radius: 9px; }
  .line:hover { background: var(--faint); }
  .line .grow { min-height: 34px; }
  .people { gap: 3px; }
  h2 { margin: 16px 8px 6px; }
</style>
