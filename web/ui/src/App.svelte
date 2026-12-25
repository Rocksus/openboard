<script lang="ts">
  import PanelLeft from '@lucide/svelte/icons/panel-left'
  import Ask from './components/Ask.svelte'
  import BoardBar from './components/BoardBar.svelte'
  import Menu from './components/Menu.svelte'
  import ProjectIcon from './components/ProjectIcon.svelte'
  import Sidebar from './components/Sidebar.svelte'
  import TaskPanel from './components/TaskPanel.svelte'
  import Toasts from './components/Toasts.svelte'
  import { app } from './lib/app.svelte'
  import { keepPrefs, prefs } from './lib/prefs.svelte'
  import { themeVariables } from './lib/theme'
  import { ui } from './lib/ui.svelte'
  import Approve from './pages/Approve.svelte'
  import Archived from './pages/Archived.svelte'
  import Board from './pages/Board.svelte'
  import Home from './pages/Home.svelte'
  import Labels from './pages/Labels.svelte'
  import List from './pages/List.svelte'
  import Modules from './pages/Modules.svelte'
  import Overview from './pages/Overview.svelte'
  import Welcome from './pages/Welcome.svelte'
  import Sheets from './sheets/Sheets.svelte'

  const system = matchMedia('(prefers-color-scheme: dark)')
  const small = matchMedia('(max-width: 900px)')
  let narrow = $state(small.matches)
  app.systemDark = system.matches

  $effect(() => {
    const listeners = new AbortController()
    system.addEventListener('change', () => (app.systemDark = system.matches), { signal: listeners.signal })
    small.addEventListener('change', () => (narrow = small.matches), { signal: listeners.signal })
    return () => listeners.abort()
  })
  keepPrefs()
  void app.start()

  const shown = $derived(app.gate === 'open' && app.approving === null)
  const theme = $derived(app.preview ?? (shown && app.page !== 'home' ? app.project : null))

  $effect(() => {
    const root = document.documentElement
    for (const [name, value] of Object.entries(themeVariables(theme, app.dark, prefs.accent))) root.style.setProperty(name, value)
    root.toggleAttribute('data-dark', app.dark)
  })
  $effect(() => {
    if (!shown || app.reading) return
    document.title = app.page === 'home' || !app.project ? 'OpenBoard' : `${app.project.name} · OpenBoard`
    if (location.pathname + location.search !== app.address) history.pushState(null, '', app.address)
  })

  function keys(event: KeyboardEvent) {
    if (!shown) return
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
      event.preventDefault()
      if (!ui.question) ui.open({ kind: 'palette' })
    } else if (event.key === 'Escape' && !ui.menu) {
      // A dialog handles it itself while it has the focus, which goes when the focused button is
      // disabled or removed.
      if (ui.question) ui.answer(null)
      else if (ui.sheet) ui.close()
      else if (ui.drawer) ui.drawer = false
      else app.selectedId = null
    }
  }
</script>

<svelte:window onkeydown={keys} onpopstate={() => app.gate === 'open' && void app.readAddress()} />

{#if app.gate === 'offline'}
  <main class="alone"><div class="empty"><h2>The server can’t be reached</h2><button class="button primary" onclick={() => app.start()}>Try again</button></div></main>
{:else if app.gate === 'setup' || app.gate === 'login' || app.gate === 'join'}
  <Welcome />
{:else if app.gate === 'open' && app.approving !== null}
  <Approve />
{:else if shown}
  {const side = $derived(narrow ? ui.drawer : prefs.sidebar)}
  <div class={['shell', { narrow }]}>
    {#if side}
      {#if narrow}<button class="shade" aria-label="Close the sidebar" onclick={() => (ui.drawer = false)}></button>{/if}
      <Sidebar />
    {/if}
    <main class={{ whole: !side || narrow }}>
      {#if narrow || !prefs.sidebar}
        <div class="top row">
          <button class="icon" aria-label="Show the sidebar" onclick={() => (narrow ? (ui.drawer = true) : (prefs.sidebar = true))}><PanelLeft size={17} /></button>
          {#if app.page !== 'home' && app.project}<ProjectIcon icon={app.project.icon} size={17} /><strong class="cut">{app.project.name}</strong>{:else}<strong>Home</strong>{/if}
        </div>
      {/if}
      {#if !app.online}<p class="offline small" role="status">The server can’t be reached. Trying again…</p>{/if}
      {#if app.page === 'home'}<Home />
      {:else if app.loadedProject === app.projectId}
        {#if app.page === 'overview'}<Overview />
        {:else if app.page === 'board'}<BoardBar />{#if app.board.layout === 'list'}<List />{:else}<Board />{/if}
        {:else if app.page === 'modules'}<Modules />
        {:else if app.page === 'labels'}<Labels />
        {:else}<Archived />{/if}
      {/if}
    </main>
    {#if app.selected && app.page === 'board'}
      <div class="panel">{#key app.selected.id}<TaskPanel task={app.selected} />{/key}</div>
    {/if}
  </div>
  <Sheets />
{/if}
{#if ui.menu}{#key ui.menu}<Menu />{/key}{/if}
{#if ui.question}{#key ui.question}<Ask />{/key}{/if}
<Toasts />

<style>
  .shell { position: relative; isolation: isolate; height: 100dvh; display: flex; background: var(--window); color: var(--side-text); }
  /* The theme's grain, over the window's color and under everything on it. */
  .shell::before { content: ''; position: absolute; inset: 0; z-index: -1; opacity: var(--grain); mix-blend-mode: overlay; pointer-events: none; background: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='160' height='160'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='.9' numOctaves='2'/%3E%3CfeColorMatrix values='0 0 0 0 .5 0 0 0 0 .5 0 0 0 0 .5 0 0 0 3 -1'/%3E%3C/filter%3E%3Crect width='160' height='160' filter='url(%23n)'/%3E%3C/svg%3E"); }
  main { flex: 1; min-width: 0; display: flex; flex-direction: column; margin: 8px 8px 8px 0; border-radius: 12px; overflow: hidden; background: var(--page); color: var(--text); box-shadow: 0 0 0 1px var(--border), 0 2px 10px rgb(0 0 0 / 0.08); }
  main.whole { margin-left: 8px; }
  main.alone { height: 100dvh; margin: 0; border-radius: 0; }
  .top { padding: 6px 12px 6px 8px; border-bottom: 1px solid var(--border); }
  .offline { padding: 6px 16px; background: var(--orange); color: black; font-weight: 550; }
  .panel { flex: 0 0 372px; display: grid; min-height: 0; }
  .shade { position: fixed; inset: 0; z-index: 39; background: rgb(0 0 0 / 0.35); }
  .narrow main { margin: 0; border-radius: 0; box-shadow: none; }
  .narrow .panel { position: fixed; inset: 0; z-index: 30; background: var(--window); }
</style>
