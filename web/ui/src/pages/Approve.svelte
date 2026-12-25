<!-- Where `openboard-cli login` sends the browser: approving gives that command a token. -->
<script lang="ts">
  import Terminal from '@lucide/svelte/icons/square-terminal'
  import { request } from '../lib/api'
  import { app } from '../lib/app.svelte'

  let code = $state(app.approving ?? '')
  let name = $state<string | null>(null)
  let error = $state('')
  let done = $state(false)

  async function step(path: string, then: (answer: { name: string }) => void) {
    error = ''
    try {
      then(await request('POST', path, { code }))
    } catch (problem) {
      error = (problem as Error).message
      name = null
    }
  }
  const look = () => step('/api/cli/see', (answer) => (name = answer.name))
  if (app.approving) void look()

  function leave() {
    history.replaceState(null, '', '/')
    app.approving = null
  }
</script>

<main>
  <div class="form">
    <span class="sign"><Terminal size={44} strokeWidth={1.5} /></span>
    {#if done}
      <h1>Signed in</h1>
      <p class="dim">Go back to the terminal. You can take this access away in Settings, under Connections.</p>
      <button class="button primary" onclick={leave}>Open OpenBoard</button>
    {:else if name !== null}
      <h1>Let this command in?</h1>
      <p><strong>{name}</strong> asks to work on your projects as <strong>{app.user?.name}</strong>. Approve only if you just ran it and it shows this code:</p>
      <p class="code">{code.toUpperCase()}</p>
      <button class="button primary" onclick={() => step('/api/cli/approve', () => (done = true))}>Approve</button>
      <button class="button" onclick={leave}>Cancel</button>
    {:else}
      <h1>Sign in a command</h1>
      <form class="form" onsubmit={(event) => (event.preventDefault(), void look())}>
        <label><span class="name">The code the command shows</span><input class="field" autocapitalize="characters" autocomplete="off" placeholder="ABCD-EFGH" required bind:value={code} /></label>
        <button class="button primary">Continue</button>
      </form>
      <button class="button" onclick={leave}>Cancel</button>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </div>
</main>

<style>
  main { height: 100dvh; display: grid; place-items: center; padding: 20px; background: var(--window); color: var(--side-text); }
  .form { width: min(100%, 360px); }
  .sign { justify-self: center; opacity: 0.8; }
  h1 { text-align: center; font-size: 22px; }
  .code { text-align: center; font: 700 24px var(--mono); letter-spacing: 0.08em; }
  .button { min-height: 34px; border-radius: 17px; }
  .error { color: var(--red); font-weight: 550; }
</style>
