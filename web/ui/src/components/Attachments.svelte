<script lang="ts">
  import Download from '@lucide/svelte/icons/download'
  import File from '@lucide/svelte/icons/file'
  import Paperclip from '@lucide/svelte/icons/paperclip'
  import X from '@lucide/svelte/icons/x'
  import { attachmentUrl } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import type { Attachment } from '../lib/types'
  import { ui } from '../lib/ui.svelte'

  let { attachments, add }: { attachments: Attachment[]; add: (files: Iterable<globalThis.File>) => Promise<void> } = $props()
  let input = $state<HTMLInputElement>()

  function size(bytes: number) {
    if (bytes < 1024) return `${bytes} B`
    return bytes < 1024 * 1024 ? `${(bytes / 1024).toFixed(1)} KB` : `${(bytes / 1024 / 1024).toFixed(1)} MB`
  }

  async function remove(attachment: Attachment) {
    if (await ui.confirm(`Remove “${attachment.filename}”?`, 'The stored copy is deleted.', 'Remove')) {
      await app.act('remove_attachment', { id: attachment.id })
    }
  }
</script>

<section>
  <div class="row"><h2 class="grow">Attachments</h2>
    <button class="icon" aria-label="Attach files" title="Attach files" onclick={() => input?.click()}><Paperclip size={14} /></button></div>
  <input type="file" multiple hidden bind:this={input} onchange={async () => { await add([...input!.files!]); input!.value = '' }} />
  {#each attachments as attachment (attachment.id)}
    <div class="file">
      {#if attachment.mime_type.startsWith('image/') && attachment.mime_type !== 'image/svg+xml'}
        <img src={attachmentUrl(attachment)} alt="" loading="lazy" />
      {:else}<span class="thumb"><File size={16} /></span>{/if}
      <a class="grow" href={attachmentUrl(attachment)} target="_blank" rel="noopener"><span class="cut">{attachment.filename}</span><span class="dim small">{size(attachment.size_bytes)}</span></a>
      <a class="icon" aria-label="Download {attachment.filename}" href={attachmentUrl(attachment)} download={attachment.filename}><Download size={14} /></a>
      <button class="icon" aria-label="Remove {attachment.filename}" onclick={() => remove(attachment)}><X size={14} /></button>
    </div>
  {/each}
</section>

<style>
  section { display: grid; gap: 5px; }
  .file { display: flex; align-items: center; gap: 8px; padding: 5px 6px; border-radius: 8px; background: color-mix(in srgb, currentColor 6%, transparent); }
  img, .thumb { width: 34px; height: 34px; border-radius: 6px; object-fit: cover; }
  .thumb { display: grid; place-items: center; background: color-mix(in srgb, currentColor 8%, transparent); }
  a { color: inherit; text-decoration: none; }
  a.grow { display: grid; }
</style>
