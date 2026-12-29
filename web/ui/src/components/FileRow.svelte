<script lang="ts">
  import Download from '@lucide/svelte/icons/download'
  import File from '@lucide/svelte/icons/file'
  import X from '@lucide/svelte/icons/x'
  import { attachmentUrl, isPicture } from '../lib/api'
  import type { Attachment } from '../lib/types'

  let { attachment, remove }: { attachment: Attachment; remove?: () => void } = $props()

  function size(bytes: number) {
    if (bytes < 1024) return `${bytes} B`
    return bytes < 1024 * 1024 ? `${(bytes / 1024).toFixed(1)} KB` : `${(bytes / 1024 / 1024).toFixed(1)} MB`
  }
</script>

<div class="file">
  {#if isPicture(attachment)}
    <img src={attachmentUrl(attachment)} alt="" loading="lazy" />
  {:else}<span class="thumb"><File size={16} /></span>{/if}
  <a class="grow" href={attachmentUrl(attachment)} target="_blank" rel="noopener"><span class="cut">{attachment.filename}</span><span class="dim small">{size(attachment.size_bytes)}</span></a>
  <a class="icon" aria-label="Download {attachment.filename}" href={attachmentUrl(attachment)} download={attachment.filename}><Download size={14} /></a>
  {#if remove}<button class="icon" aria-label="Remove {attachment.filename}" onclick={remove}><X size={14} /></button>{/if}
</div>

<style>
  .file { display: flex; align-items: center; gap: 8px; padding: 5px 6px; border-radius: 8px; background: color-mix(in srgb, currentColor 6%, transparent); }
  img, .thumb { width: 34px; height: 34px; border-radius: 6px; object-fit: cover; }
  .thumb { display: grid; place-items: center; background: color-mix(in srgb, currentColor 8%, transparent); }
  a { color: inherit; text-decoration: none; }
  a.grow { display: grid; }
</style>
