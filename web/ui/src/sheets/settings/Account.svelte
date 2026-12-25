<script lang="ts">
  import { request } from '../../lib/api'
  import { app } from '../../lib/app.svelte'
  import { ui } from '../../lib/ui.svelte'

  let old = $state('')
  let next = $state('')

  async function save() {
    try {
      await request('POST', '/api/me/password', { old, new: next })
      old = next = ''
      ui.toast('Password changed. Other browsers are signed out.')
    } catch (error) {
      ui.fail(error)
    }
  }
</script>

<p>Signed in as <strong>{app.user?.name}</strong>{app.user?.admin ? ', an admin' : ''}.</p>
<form class="form" onsubmit={(event) => (event.preventDefault(), void save())}>
  <input type="text" name="username" autocomplete="username" value={app.user?.name} hidden />
  <label class="part"><span class="name">Current password</span><input class="field" type="password" autocomplete="current-password" required bind:value={old} /></label>
  <label class="part"><span class="name">New password</span><input class="field" type="password" autocomplete="new-password" minlength="8" required bind:value={next} /></label>
  <button class="button primary" disabled={!old || !next}>Change password</button>
</form>
<p class="dim small">Tokens stay as they are; revoke them under Connections.</p>

<style>
  .button { justify-self: start; }
</style>
