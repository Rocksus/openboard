<!-- Links to other work items and to evidence, and the read-only ones connectors keep. -->
<script lang="ts">
  import ExternalLink from '@lucide/svelte/icons/external-link'
  import Plus from '@lucide/svelte/icons/plus'
  import X from '@lucide/svelte/icons/x'
  import { app } from '../lib/app.svelte'
  import type { ItemLink, OutsideLink, Task } from '../lib/types'
  import { copy, ui } from '../lib/ui.svelte'

  let { task, links, outside, others }: { task: Task; links: ItemLink[]; outside: OutsideLink[]; others: Record<string, Task> } = $props()

  const isWeb = (text: string) => /^https?:\/\//i.test(text)
  const word = (link: ItemLink) =>
    link.kind === 'relates' ? 'Relates to' : link.kind === 'evidence' ? 'Evidence' : link.source_item === task.id ? 'Blocks' : 'Blocked by'
  const other = (link: ItemLink) => others[(link.source_item === task.id ? link.target_item : link.source_item) ?? '']
</script>

<section>
  <div class="row"><h2 class="grow">Links</h2>
    <button class="icon" aria-label="Add link" title="Add link" onclick={() => ui.open({ kind: 'link', task })}><Plus size={14} /></button></div>
  {#each links as link (link.id)}
    {const item = $derived(other(link))}
    <div class="link">
      <span class="dim small word">{word(link)}</span>
      {#if item}
        <button class={['grow cut', { done: item.status === 'done' }]} onclick={() => app.openTask(item)}><span class="dim">{app.key(item)}</span> {item.title}</button>
      {:else if link.target_ref && isWeb(link.target_ref)}
        <a class="grow cut" href={link.target_ref} target="_blank" rel="noopener noreferrer">{link.target_ref}</a>
      {:else if link.target_ref}
        <button class="grow cut" title="Copy" onclick={() => copy(link.target_ref!)}>{link.target_ref}</button>
      {:else}
        <span class="grow cut dim">A work item in a project you don’t have</span>
      {/if}
      <button class="icon" aria-label="Remove link" onclick={() => app.act('delete_item_link', { id: link.id })}><X size={13} /></button>
    </div>
  {/each}
  {#each outside as link (link.id)}
    <div class="link">
      <span class="dim small word">{link.connector}</span>
      {#if isWeb(link.url)}<a class="grow cut" href={link.url} target="_blank" rel="noopener noreferrer">{link.outside_id} <ExternalLink size={11} /></a>
      {:else}<button class="grow cut" title="Copy" onclick={() => copy(link.outside_id)}>{link.outside_id}</button>{/if}
    </div>
  {/each}
</section>

<style>
  section { display: grid; gap: 3px; }
  .link { display: flex; align-items: center; gap: 8px; min-height: 28px; }
  .word { width: 66px; flex: none; }
  .link button.grow:hover { text-decoration: underline; }
  .done { text-decoration: line-through; opacity: 0.6; }
</style>
