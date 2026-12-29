<!-- A task's log: what agents and people say about the work as it goes, newest first. -->
<script module lang="ts">
  /** What was typed and not added yet, by task: the panel goes away with every click on another card. */
  const drafts = new Map<string, { text: string; files: File[] }>()
</script>

<script lang="ts">
  import Paperclip from '@lucide/svelte/icons/paperclip'
  import Trash from '@lucide/svelte/icons/trash-2'
  import X from '@lucide/svelte/icons/x'
  import { attachmentUrl, call, isPicture, upload } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { ago, stamp } from '../lib/dates'
  import type { Attachment, LogEntry, Task } from '../lib/types'
  import { ui } from '../lib/ui.svelte'
  import FileRow from './FileRow.svelte'
  import Formatted from './Formatted.svelte'

  let { task, log, attachments, image }: {
    task: Task
    log: LogEntry[]
    /** All of the task's; each entry picks out its own. */
    attachments: Attachment[]
    image: (storageKey: string) => string | null
  } = $props()

  // The panel is made anew for every task, so these stay with the one they were typed for.
  // svelte-ignore state_referenced_locally
  let text = $state(drafts.get(task.id)?.text ?? '')
  // svelte-ignore state_referenced_locally
  let files = $state.raw(drafts.get(task.id)?.files ?? [])
  let adding = $state(false)
  let input = $state<HTMLInputElement>()

  $effect(() => void drafts.set(task.id, { text, files }))

  export function take(more: Iterable<File>) {
    files = [...files, ...more]
  }

  async function add() {
    if (adding || !text.trim()) return
    adding = true
    try {
      const entry = await call<LogEntry>('add_log_entry', { task_id: task.id, text })
      text = ''
      // The entry is there from here on; a file that doesn't go up stays, for the next one.
      const left: File[] = []
      for (const file of files) {
        try {
          await upload<Attachment>(task.id, file, file.name || 'image.png', entry.id)
        } catch (error) {
          left.push(file)
          ui.fail(error)
        }
      }
      files = left
    } catch (error) {
      ui.fail(error)
    }
    adding = false
    await app.reload()
  }

  async function remove(entry: LogEntry) {
    if (await ui.confirm('Delete this entry?', 'Its text and files are deleted for everyone. This can’t be undone.', 'Delete')) {
      await app.act('delete_log_entry', { id: entry.id })
    }
  }

  function keys(event: KeyboardEvent) {
    if (event.key === 'Enter' && (event.metaKey || event.ctrlKey) && !event.isComposing) {
      event.preventDefault()
      void add()
    } else if (event.key === 'Escape') {
      event.stopPropagation()
      ;(event.currentTarget as HTMLElement).blur()
    }
  }

  function paste(event: ClipboardEvent) {
    const pasted = [...(event.clipboardData?.files ?? [])]
    if (pasted.length === 0) return
    event.preventDefault()
    take(pasted)
  }
</script>

<div class="write">
  <textarea class="field" rows="2" aria-label="New log entry" placeholder="Add to the log…" bind:value={text} disabled={adding} onkeydown={keys} onpaste={paste}></textarea>
  <input type="file" multiple hidden bind:this={input} onchange={() => { take([...input!.files!]); input!.value = '' }} />
  {#each files as file, index (file)}
    <div class="row small waiting"><Paperclip size={12} /><span class="cut grow">{file.name || 'image.png'}</span>
      <button class="icon" aria-label="Don’t attach {file.name}" disabled={adding} onclick={() => (files = files.filter((_, at) => at !== index))}><X size={12} /></button></div>
  {/each}
  <div class="row">
    <button class="icon" aria-label="Attach files" title="Attach files" disabled={adding} onclick={() => input?.click()}><Paperclip size={14} /></button>
    <span class="grow"></span>
    <button class="button primary" disabled={adding || !text.trim()} title="⌘Return or Ctrl Return" onclick={add}>{adding ? 'Adding…' : 'Add'}</button>
  </div>
</div>

{#if log.length === 0}
  <p class="dim">Nothing here yet. Agents write down what they did and decided, with files to show it.</p>
{:else}
  <ol>
    {#each log as entry (entry.id)}
      {const own = $derived(attachments.filter((attachment) => attachment.log_id === entry.id))}
      <li>
        <div class="row small">
          <strong class="cut">{entry.actor || 'OpenBoard'}</strong>
          <span class="dim grow" title={stamp(entry.created_at)}>{ago(entry.created_at)}</span>
          <button class="icon delete" aria-label="Delete this entry" title="Delete" onclick={() => remove(entry)}><Trash size={13} /></button>
        </div>
        <Formatted text={entry.text} {image} fixed />
        {#each own as attachment (attachment.id)}
          {#if isPicture(attachment)}
            <a class="picture" href={attachmentUrl(attachment)} target="_blank" rel="noopener" title={attachment.filename}><img src={attachmentUrl(attachment)} alt={attachment.filename} loading="lazy" /></a>
          {:else}<FileRow {attachment} />{/if}
        {/each}
      </li>
    {/each}
  </ol>
{/if}

<style>
  .write { display: grid; gap: 6px; }
  .write textarea { field-sizing: content; min-height: 56px; max-height: 40vh; }
  .waiting { padding-left: 6px; border-radius: 8px; background: color-mix(in srgb, currentColor 6%, transparent); }
  ol { margin: 0; padding: 0; list-style: none; }
  li { display: grid; gap: 6px; padding: 8px 0 12px; border-top: 1px solid var(--border); }
  .delete { opacity: 0; }
  :is(li:hover, li:focus-within) .delete { opacity: 0.7; }
  @media (pointer: coarse) { .delete { opacity: 0.7; } }
  .picture { justify-self: start; }
  .picture img { display: block; max-width: 100%; max-height: 220px; border-radius: 8px; border: 1px solid var(--border); }
</style>
