<!-- Backups, export, and import of everything, for the admin. -->
<script lang="ts">
  import { request } from '../../lib/api'
  import { app } from '../../lib/app.svelte'
  import { stamp } from '../../lib/dates'
  import { pickFile } from '../../lib/menus'
  import { ui } from '../../lib/ui.svelte'

  interface Backups { folder: string; count: number; last: number | null }

  let backups = $state.raw<Backups | null>(null)
  let busy = $state(false)
  const load = (method: 'GET' | 'POST') => request<Backups>(method, '/api/backups').then((now) => (backups = now), (error) => ui.fail(error))
  void load('GET')

  async function backUp() {
    busy = true
    await load('POST')
    busy = false
  }

  async function importFile(mode: 'merge' | 'replace') {
    const file = await pickFile('.json')
    if (!file) return
    const text = 'Every project on this server, everyone’s, is deleted first and replaced by what is in the file.'
    if (mode === 'replace' && !(await ui.confirm(`Replace everything with “${file.name}”?`, text, 'Replace'))) return
    busy = true
    const done = await app.act<{ projects: number; tasks: number }>('import_json', { json: await file.text(), mode })
    if (done) ui.toast(`Imported ${done.projects} projects and ${done.tasks} work items`)
    busy = false
  }
</script>

<div class="part"><span class="name">Backups</span>
  <p class="dim">One a day, the newest 14 kept{#if backups}, in <code>{backups.folder}</code>. {backups.last ? `Last ${stamp(backups.last)}.` : 'None yet.'}{/if}</p>
  <button class="button" disabled={busy} onclick={backUp}>Back up now</button></div>
<div class="part"><span class="name">Export</span>
  <p class="dim">All projects as one file, which every OpenBoard app can import. Attached files aren’t in it.</p>
  <a class="button" href="/api/export" download>Export everything</a></div>
<div class="part"><span class="name">Import</span>
  <p class="dim">An export file from here or from an app. New projects become yours; items with the same ID are overwritten.</p>
  <div class="row"><button class="button" disabled={busy} onclick={() => importFile('merge')}>Import…</button><button class="button" disabled={busy} onclick={() => importFile('replace')}>Replace everything…</button></div></div>

<style>
  .part { display: grid; gap: 7px; justify-items: start; }
  a.button { color: inherit; text-decoration: none; }
  code { font-family: var(--mono); font-size: 12px; overflow-wrap: anywhere; }
</style>
