<!-- A command or a secret to take elsewhere. -->
<script lang="ts">
  import Copy from '@lucide/svelte/icons/copy'
  import { copy } from '../lib/ui.svelte'

  let { text, label }: { text: string; label: string } = $props()
</script>

<div class="copy">
  <code>{text}</code>
  <button type="button" class="icon" aria-label="Copy {label}" title="Copy" onclick={() => copy(text)}><Copy size={14} /></button>
</div>

<style>
  .copy { display: flex; align-items: center; gap: 6px; padding: 5px 5px 5px 11px; border-radius: 9px; background: var(--faint); }
  code { flex: 1; min-width: 0; font-family: var(--mono); font-size: 12px; white-space: pre-wrap; overflow-wrap: anywhere; user-select: all; }
</style>
