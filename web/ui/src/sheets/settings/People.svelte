<!-- Accounts on this server, for its admin. -->
<script lang="ts">
  import Copyable from '../../components/Copyable.svelte'
  import { request, type User } from '../../lib/api'
  import { app } from '../../lib/app.svelte'
  import { ui } from '../../lib/ui.svelte'

  let users = $state.raw<User[]>([])
  let link = $state<{ url: string; name: string | null } | null>(null)

  const load = () => request<User[]>('GET', '/api/users').then((list) => (users = list), (error) => ui.fail(error))
  void load()

  async function invite(user: User | null) {
    try {
      const code = await request<string>('POST', '/api/invites', { user_id: user?.id ?? null })
      link = { url: `${location.origin}/join#${code}`, name: user?.name ?? null }
    } catch (error) {
      ui.fail(error)
    }
  }

  async function remove(user: User) {
    const text = 'Their tokens stop working at once. Projects only they own become the first admin’s. Their work stays.'
    if (!(await ui.confirm(`Remove ${user.name}?`, text, 'Remove'))) return
    await app.run(() => request('DELETE', `/api/users/${user.id}`))
    await load()
  }
</script>

<p class="dim">Nobody can sign up by themselves. Send someone an invite link; it works once, for 7 days.</p>
<button class="button primary" onclick={() => invite(null)}>Invite someone</button>
{#if link}
  <div class="part"><span class="name">{link.name ? `For ${link.name}, to set a new password` : 'For a new account'}</span><Copyable label="the invite link" text={link.url} /></div>
{/if}
<ul>
  {#each users as user (user.id)}
    <li class="row"><span class="grow cut">{user.name}{#if user.admin}{' '}<span class="dim">(admin)</span>{/if}</span>
      {#if user.id !== app.user?.id}
        <button class="button" onclick={() => invite(user)}>Reset password…</button>
        <button class="button" onclick={() => remove(user)}>Remove…</button>
      {/if}</li>
  {/each}
</ul>
<p class="dim small">You see only the projects shared with you, but backups and exports under Data hold everyone’s.</p>

<style>
  .button { justify-self: start; }
  ul { margin: 0; padding: 0; list-style: none; }
  li { min-height: 42px; border-bottom: 1px solid var(--border); }
</style>
