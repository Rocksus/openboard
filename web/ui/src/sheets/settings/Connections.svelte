<!-- Tokens for agents and the command, and how to use one. -->
<script lang="ts">
  import Copyable from '../../components/Copyable.svelte'
  import { request } from '../../lib/api'
  import { ago, stamp } from '../../lib/dates'
  import { ui } from '../../lib/ui.svelte'

  interface Token { id: string; name: string; created_at: number; used_at: number | null }

  let tokens = $state.raw<Token[]>([])
  let name = $state('')
  let made = $state('')

  const load = () => request<Token[]>('GET', '/api/me/tokens').then((list) => (tokens = list), (error) => ui.fail(error))
  void load()

  async function create() {
    try {
      made = await request<string>('POST', '/api/me/tokens', { name })
      name = ''
    } catch (error) {
      ui.fail(error)
    }
    await load()
  }

  async function revoke(token: Token) {
    if (!(await ui.confirm(`Revoke “${token.name}”?`, 'What uses it is signed out at once.', 'Revoke'))) return
    await request('DELETE', `/api/me/tokens/${token.id}`).catch((error) => ui.fail(error))
    await load()
  }

  const secret = $derived(made || 'YOUR_TOKEN')
  const claude = $derived(`claude mcp add --transport http openboard ${location.origin}/mcp --header "Authorization: Bearer ${secret}"`)
  const other = $derived(JSON.stringify({ mcpServers: { openboard: { type: 'http', url: `${location.origin}/mcp`, headers: { Authorization: `Bearer ${secret}` } } } }, null, 2))
</script>

<p class="dim">An agent or a command with a token works as you, on the projects you have. It can’t share projects or change accounts.</p>
<div class="part"><span class="name">Command line</span>
  <Copyable label="the sign-in command" text="openboard-cli login {location.origin}" />
  <span class="dim small">Opens this page to approve it; no token to copy. An agent on that machine can then use <code>openboard-cli mcp</code>.</span></div>

<form class="part" onsubmit={(event) => (event.preventDefault(), void create())}>
  <label class="name" for="token">New token</label>
  <div class="row"><input id="token" class="field" autocomplete="off" placeholder="What it is for, like “Claude on the laptop”" bind:value={name} /><button class="button primary" disabled={!name.trim()}>Create</button></div>
</form>
{#if made}
  <div class="part made"><strong>Copy it now. It isn’t shown again.</strong><Copyable label="the token" text={made} /></div>
{/if}
<details open={made !== ''}>
  <summary class="name">Connect an agent over MCP</summary>
  <div class="form">
    <div class="part"><span class="small dim">Claude Code</span><Copyable label="the Claude Code command" text={claude} /></div>
    <div class="part"><span class="small dim">Others, in their MCP settings</span><Copyable label="the MCP settings" text={other} /></div>
  </div>
</details>
{#if tokens.length > 0}
  <div class="part"><span class="name">Tokens</span>
    <ul>
      {#each tokens as token (token.id)}
        <li class="row"><span class="grow cut">{token.name}</span><span class="dim small" title="Created {stamp(token.created_at)}">{token.used_at ? `used ${ago(token.used_at)}` : 'never used'}</span><button class="button" onclick={() => revoke(token)}>Revoke</button></li>
      {/each}
    </ul></div>
{/if}

<style>
  .part { display: grid; gap: 5px; }
  .made { padding: 12px; border-radius: 11px; background: color-mix(in srgb, var(--green) 16%, transparent); }
  details .form { margin-top: 10px; }
  summary { cursor: pointer; }
  code { font-family: var(--mono); }
  ul { margin: 0; padding: 0; list-style: none; }
  li { min-height: 38px; border-bottom: 1px solid var(--border); }
</style>
