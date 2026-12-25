<script lang="ts">
  import Database from '@lucide/svelte/icons/database'
  import LogOut from '@lucide/svelte/icons/log-out'
  import Palette from '@lucide/svelte/icons/palette'
  import Plug from '@lucide/svelte/icons/plug'
  import Tag from '@lucide/svelte/icons/tag'
  import User from '@lucide/svelte/icons/user'
  import Users from '@lucide/svelte/icons/users'
  import { untrack, type Component } from 'svelte'
  import Modal from '../components/Modal.svelte'
  import { logout } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import Account from './settings/Account.svelte'
  import Appearance from './settings/Appearance.svelte'
  import Connections from './settings/Connections.svelte'
  import Data from './settings/Data.svelte'
  import DefaultLabels from './settings/DefaultLabels.svelte'
  import People from './settings/People.svelte'

  let props: { pane?: string } = $props()
  const PANES: { id: string; title: string; icon: Component; view: Component; admin?: true }[] = [
    { id: 'appearance', title: 'Appearance', icon: Palette, view: Appearance },
    { id: 'labels', title: 'Default labels', icon: Tag, view: DefaultLabels },
    { id: 'connections', title: 'Connections', icon: Plug, view: Connections },
    { id: 'account', title: 'Account', icon: User, view: Account },
    { id: 'people', title: 'People', icon: Users, view: People, admin: true },
    { id: 'data', title: 'Data', icon: Database, view: Data, admin: true },
  ]
  const panes = PANES.filter((pane) => !pane.admin || app.user?.admin)
  let id = $state(untrack(() => props.pane) ?? 'appearance')
  const pane = $derived(panes.find((pane) => pane.id === id) ?? panes[0]!)

  async function leave() {
    await logout().catch(() => null)
    location.assign('/')
  }
</script>

<Modal title="Settings" width={780}>
  <div class="split">
    <nav aria-label="Settings">
      {#each panes as { id: other, title, icon: Icon } (other)}
        <button class={{ on: pane.id === other }} aria-current={pane.id === other ? 'page' : undefined} onclick={() => (id = other)}><Icon size={15} />{title}</button>
      {/each}
      <button onclick={leave}><LogOut size={15} />Sign out</button>
    </nav>
    <div class="form pane"><pane.view /></div>
  </div>
</Modal>

<style>
  .split { display: grid; grid-template-columns: 160px minmax(0, 1fr); gap: 24px; min-height: min(430px, 60dvh); }
  nav { display: flex; flex-direction: column; gap: 2px; }
  nav button { display: flex; align-items: center; gap: 9px; min-height: 32px; padding: 0 10px; border-radius: 8px; font-weight: 500; white-space: nowrap; }
  nav button:hover { background: var(--faint); }
  nav .on { background: color-mix(in srgb, var(--accent) 18%, transparent); }
  .pane { align-content: start; }
  @media (max-width: 640px) {
    .split { grid-template-columns: minmax(0, 1fr); gap: 14px; }
    nav { flex-direction: row; overflow-x: auto; }
  }
</style>
