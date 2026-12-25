<!-- A property's value as a button that opens its choices. -->
<script lang="ts">
  import ChevronsUpDown from '@lucide/svelte/icons/chevrons-up-down'
  import type { Snippet } from 'svelte'
  import { ui, type MenuItem } from '../lib/ui.svelte'

  let { label, items, children }: { label: string; items: () => MenuItem[]; children: Snippet } = $props()
</script>

<button type="button" class="pick" aria-haspopup="menu" aria-label={label} onclick={(event) => ui.openMenu(event, items)}>
  {@render children()}
  <ChevronsUpDown size={12} opacity={0.55} />
</button>

<style>
  .pick { display: inline-flex; align-items: center; gap: 6px; max-width: 100%; min-height: 28px; padding: 2px 8px; border-radius: 8px; background: color-mix(in srgb, currentColor 8%, transparent); font-weight: 500; }
  .pick:hover { background: color-mix(in srgb, currentColor 14%, transparent); }
</style>
