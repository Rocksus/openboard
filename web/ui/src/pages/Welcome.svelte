<!-- Signing in, and the two ways to get an account: setting up the server and joining with an invite. -->
<script lang="ts">
  import { ApiError, request } from '../lib/api'
  import { app } from '../lib/app.svelte'

  const gate = app.gate as 'setup' | 'join' | 'login'
  // After the #, which browsers don't send, so that the code stays out of proxies' logs.
  const code = location.hash.slice(1)

  let name = $state('')
  let password = $state('')
  let error = $state('')
  let busy = $state(false)
  /** Whose password the invite sets; empty for a new account. */
  let returning = $state('')
  let gone = $state(false)

  const TITLE = { setup: 'Set up OpenBoard', join: 'Join OpenBoard', login: 'Sign in' }
  const makes = gate !== 'login'

  if (gate === 'join') {
    request<{ name: string | null }>('POST', '/api/invited', { code }).then(
      (invited) => (returning = name = invited.name ?? ''),
      (problem) => {
        gone = true
        error = problem.message
      },
    )
  }

  async function submit(event: Event) {
    event.preventDefault()
    busy = true
    error = ''
    try {
      await request('POST', `/api/${gate}`, { name, password, code })
      if (gate === 'join') history.replaceState(null, '', '/')
      await app.start()
    } catch (problem) {
      error = (problem as ApiError).message
      busy = false
    }
  }
</script>

<main>
  <form class="form" onsubmit={submit}>
    <img src="/icon.png" alt="" width="72" height="72" />
    <h1>{returning ? 'Set a new password' : TITLE[gate]}</h1>
    {#if gate === 'setup'}<p class="dim">This server has no accounts yet. Yours is the first, and the admin’s: you can invite others later.</p>{/if}
    {#if gone}
      <p role="alert">{error}</p>
      <a class="button" href="/">Go to sign in</a>
    {:else}
      <!-- svelte-ignore a11y_autofocus -->
      <label><span class="name">Name</span><input class="field" name="username" autocomplete="username" autocapitalize="none" spellcheck="false" autofocus={!returning} required readonly={returning !== ''} bind:value={name} /></label>
      <label><span class="name">Password</span><input class="field" type="password" name="password" autocomplete={makes ? 'new-password' : 'current-password'} minlength={makes ? 8 : undefined} required bind:value={password} />
        {#if makes}<span class="dim small">At least 8 characters.</span>{/if}</label>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <button class="button primary" disabled={busy}>{returning ? 'Save and sign in' : makes ? 'Create account' : 'Sign in'}</button>
      {#if gate === 'login'}<p class="dim small">No account, or forgot the password? Ask an admin of this server for an invite link.</p>{/if}
    {/if}
  </form>
</main>

<style>
  main { height: 100dvh; display: grid; place-items: center; padding: 20px; overflow: auto; background: var(--window); color: var(--side-text); }
  form { width: min(100%, 330px); }
  img { border-radius: 17px; justify-self: center; }
  h1 { text-align: center; font-size: 22px; }
  .button { min-height: 34px; border-radius: 17px; }
  .error { color: var(--red); font-weight: 550; }
</style>
