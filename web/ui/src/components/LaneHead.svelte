<script lang="ts">
  import Ellipsis from '@lucide/svelte/icons/ellipsis'
  import Plus from '@lucide/svelte/icons/plus'
  import { laneMenu } from '../lib/menus'
  import { prefs, toggleFold } from '../lib/prefs.svelte'
  import type { Lane } from '../lib/types'
  import { ui } from '../lib/ui.svelte'
  import Glyph from './Glyph.svelte'

  let { lane, count, add }: { lane: Lane; count: number; add: () => void } = $props()
  const items = $derived(laneMenu(lane, () => toggleFold(lane.id), prefs.folded[lane.id] === true))
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="head" oncontextmenu={(event) => ui.openMenu(event, items)}>
  <Glyph status={lane.status} size={15} />
  <h2 class="cut">{lane.name}</h2>
  <span class="count">{count}</span>
  <span class="grow"></span>
  <button class="icon" aria-label="Add to {lane.name}" title="Add work item" onclick={add}><Plus size={15} /></button>
  <button class="icon" aria-label="{lane.name} menu" aria-haspopup="menu" onclick={(event) => ui.openMenu(event, items)}><Ellipsis size={15} /></button>
</div>

<style>
  .head { display: flex; align-items: center; gap: 8px; padding: 2px 0 6px 8px; min-width: 0; }
  .icon { width: 26px; height: 26px; }
</style>
