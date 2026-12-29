<script lang="ts">
  import Paperclip from '@lucide/svelte/icons/paperclip'
  import { app } from '../lib/app.svelte'
  import type { Attachment } from '../lib/types'
  import { ui } from '../lib/ui.svelte'
  import FileRow from './FileRow.svelte'

  let { attachments, add }: { attachments: Attachment[]; add: (files: Iterable<File>) => Promise<void> } = $props()
  let input = $state<HTMLInputElement>()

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
    <FileRow {attachment} remove={() => remove(attachment)} />
  {/each}
</section>

<style>
  section { display: grid; gap: 5px; }
</style>
