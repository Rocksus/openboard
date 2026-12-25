<script lang="ts">
  import Trash from '@lucide/svelte/icons/trash-2'
  import ProjectIcon from '../components/ProjectIcon.svelte'
  import { PICKER, SYMBOLS } from '../lib/symbols'

  let { icon, pick }: { icon: string; pick: (icon: string) => void } = $props()
  let tab = $state<'emoji' | 'icon'>('emoji')
  let query = $state('')
  const emoji = import('../lib/emoji.json').then((file) => file.default as unknown as { name: string; items: [string, string][] }[])
  const symbols = SYMBOLS.slice(0, PICKER).map(([name]) => name)
  const words = $derived(query.toLowerCase().split(/\s+/).filter(Boolean))
  const fits = (name: string) => words.every((word) => name.toLowerCase().includes(word))
</script>

<div class="picker">
  <div class="row">
    <button type="button" class={['button', { on: tab === 'emoji' }]} onclick={() => (tab = 'emoji')}>Emoji</button>
    <button type="button" class={['button', { on: tab === 'icon' }]} onclick={() => (tab = 'icon')}>Icon</button>
    <input class="field" type="search" aria-label="Search icons" placeholder="Search" bind:value={query} />
    <button type="button" class="icon" aria-label="No icon" title="No icon" onclick={() => pick('')}><Trash size={15} /></button>
  </div>
  <div class="all">
    {#if tab === 'icon'}
      <div class="grid">{#each symbols.filter(fits) as name (name)}<button type="button" class={{ on: icon === name }} aria-label={name.replaceAll('.', ' ')} onclick={() => pick(name)}><ProjectIcon icon={name} size={20} /></button>{/each}</div>
    {:else}
      {#await emoji then groups}
        {#each groups as group (group.name)}
          {const items = $derived(group.items.filter(([, name]) => fits(name)))}
          {#if items.length > 0}
            <p class="dim small">{group.name}</p>
            <div class="grid">{#each items as [sign, name] (sign)}<button type="button" class={{ on: icon === sign }} title={name} aria-label={name} onclick={() => pick(sign)}>{sign}</button>{/each}</div>
          {/if}
        {/each}
      {/await}
    {/if}
  </div>
</div>

<style>
  .picker { display: grid; gap: 8px; padding: 10px; border-radius: 11px; background: var(--faint); }
  .all { height: 210px; overflow: auto; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(36px, 1fr)); }
  .grid button { display: grid; place-items: center; height: 36px; border-radius: 7px; font-size: 20px; content-visibility: auto; }
  .grid button:hover, .grid .on { background: color-mix(in srgb, currentColor 14%, transparent); }
  p { padding: 6px 2px 2px; }
</style>
