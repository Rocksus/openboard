<!-- Who has a project. Owners add people and change what they are; anyone can leave. -->
<script lang="ts">
  import X from '@lucide/svelte/icons/x'
  import { untrack } from 'svelte'
  import Modal from '../components/Modal.svelte'
  import { request, type User } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import type { Member, Project } from '../lib/types'
  import { ui } from '../lib/ui.svelte'

  let props: { project: Project } = $props()
  const project = untrack(() => props.project)
  const path = `/api/projects/${project.id}/members`
  let members = $state.raw<Member[]>([])
  let users = $state.raw<User[]>([])
  let name = $state('')
  let owner = $state(false)

  const mine = $derived(app.allProjects.find((other) => other.id === project.id)?.owner ?? false)
  const others = $derived(users.filter((user) => !members.some((member) => member.name === user.name)))

  $effect(() => {
    Promise.all([request<Member[]>('GET', path), request<User[]>('GET', '/api/users')]).then(
      ([list, everyone]) => ([members, users] = [list, everyone]),
      (error) => ui.fail(error),
    )
  })

  async function change(work: () => Promise<Member[]>) {
    const now = await app.run(work)
    if (now) members = now
    return now !== null
  }
  const put = (name: string, owner: boolean) => change(() => request('POST', path, { name, owner }))

  async function remove(member: Member) {
    const leaving = member.name === app.user?.name
    const text = leaving ? 'An owner has to add you to get it back.' : 'They lose the project at once. Their work in it stays.'
    if (!(await ui.confirm(leaving ? `Leave “${project.name}”?` : `Remove ${member.name}?`, text, leaving ? 'Leave' : 'Remove'))) return
    if ((await change(() => request('DELETE', `${path}/${encodeURIComponent(member.name)}`))) && leaving) ui.close()
  }
</script>

<Modal title={mine ? `Share “${project.name}”` : `People in “${project.name}”`} width={500}>
  <div class="form">
    {#if mine}
      <form class="row add" onsubmit={async (event) => { event.preventDefault(); if (await put(name, owner)) name = '' }}>
        <input class="field" data-first list="people" aria-label="User name" placeholder="User name" autocomplete="off" autocapitalize="none" bind:value={name} />
        <datalist id="people">{#each others as user (user.id)}<option value={user.name}></option>{/each}</datalist>
        <select class="field role" aria-label="Role" bind:value={owner}><option value={false}>Member</option><option value={true}>Owner</option></select>
        <button class="button primary" disabled={!name.trim()}>Add</button>
      </form>
    {/if}
    <ul>
      {#each members as member (member.name)}
        <li class="row">
          <span class="face">{member.name[0]!.toUpperCase()}</span>
          <span class="grow cut">{member.name}{#if member.name === app.user?.name}{' '}<span class="dim">(you)</span>{/if}</span>
          {#if mine}
            <select class="field role" aria-label="Role of {member.name}" value={member.owner} onchange={async (event) => { const select = event.currentTarget; if (!(await put(member.name, select.value === 'true'))) select.value = String(member.owner) }}>
              <option value={false}>Member</option><option value={true}>Owner</option>
            </select>
          {:else}<span class="dim">{member.owner ? 'Owner' : 'Member'}</span>{/if}
          {#if mine || member.name === app.user?.name}
            <button class="icon" aria-label={member.name === app.user?.name ? 'Leave the project' : `Remove ${member.name}`} onclick={() => remove(member)}><X size={14} /></button>
          {/if}
        </li>
      {/each}
    </ul>
    <p class="dim small">Members work on the board: work items, lanes, labels, and modules. Owners also change its settings, share, archive, and delete it.</p>
    {#if mine && others.length === 0 && users.length > 0}
      <p class="dim small">{app.user?.admin ? 'Everyone here already has it. Invite more people in Settings, under People.' : 'Everyone here already has it. An admin can invite more people.'}</p>
    {/if}
  </div>
</Modal>

<style>
  .role { width: 106px; flex: none; }
  ul { margin: 0; padding: 0; list-style: none; display: grid; gap: 4px; }
  li { min-height: 40px; }
  .face { display: grid; place-items: center; width: 28px; height: 28px; border-radius: 50%; background: color-mix(in srgb, var(--accent) 22%, transparent); font-weight: 650; }
</style>
