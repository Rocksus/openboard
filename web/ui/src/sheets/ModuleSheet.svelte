<script lang="ts">
  import { untrack } from 'svelte'
  import Modal from '../components/Modal.svelte'
  import { app } from '../lib/app.svelte'
  import type { Module } from '../lib/types'
  import { ui } from '../lib/ui.svelte'

  let props: { module: Module | null } = $props()
  const module = untrack(() => props.module)
  let name = $state(module?.name ?? '')
  let description = $state(module?.description ?? '')

  async function save() {
    const saved = module
      ? await app.act('update_module', { module: { ...module, name, description } })
      : await app.act('create_module', { project_id: app.projectId, name, description })
    if (saved) ui.close()
  }
</script>

<Modal title={module ? 'Edit module' : 'New module'}>
  <form id="module" class="form" onsubmit={(event) => (event.preventDefault(), void save())}>
    <label><span class="name">Name</span><input class="field" data-first autocomplete="off" bind:value={name} /></label>
    <label><span class="name">Description</span><textarea class="field" rows="4" bind:value={description}></textarea></label>
  </form>
  {#snippet footer()}
    <button class="button" onclick={() => ui.close()}>Cancel</button>
    <button class="button primary" form="module" disabled={!name.trim()}>{module ? 'Save' : 'Create'}</button>
  {/snippet}
</Modal>
