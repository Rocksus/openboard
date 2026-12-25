<!-- The one open menu (ui.menu). A submenu takes the menu's place, which works with a finger too. -->
<script lang="ts">
  import Check from '@lucide/svelte/icons/check'
  import ChevronLeft from '@lucide/svelte/icons/chevron-left'
  import ChevronRight from '@lucide/svelte/icons/chevron-right'
  import { tick } from 'svelte'
  import { ui, type MenuItem } from '../lib/ui.svelte'
  import Glyph from './Glyph.svelte'

  const menu = ui.menu!
  let inside = $state.raw<MenuItem | null>(null)
  let box = $state<HTMLElement>()
  let left = $state(menu.x)
  let top = $state(menu.y)
  const items = $derived(inside?.children?.() ?? menu.items())
  const checks = $derived(items.some((item) => item.checked !== undefined))
  const before = document.activeElement as HTMLElement | null

  $effect(() => {
    void inside
    void tick().then(() => {
      if (!box) return
      const { width, height } = box.getBoundingClientRect()
      left = Math.max(8, Math.min(menu.x, innerWidth - width - 8))
      const above = (menu.anchor?.top ?? menu.y) - height - 4
      top = menu.y + height <= innerHeight - 8 ? menu.y : above >= 8 ? above : Math.max(8, innerHeight - height - 8)
      box.querySelector<HTMLElement>('button:not(:disabled)')?.focus({ preventScroll: true })
    })
  })

  function close() {
    ui.menu = null
    if (before?.isConnected) before.focus({ preventScroll: true })
  }

  function pick(item: MenuItem) {
    if (item.children) {
      inside = item
      return
    }
    if (!item.keep) close()
    item.run?.()
  }

  function keys(event: KeyboardEvent) {
    const buttons = [...box!.querySelectorAll<HTMLElement>('button:not(:disabled)')]
    const at = buttons.indexOf(document.activeElement as HTMLElement)
    const to = (index: number) => buttons.at(index % buttons.length)?.focus()
    if (event.key === 'ArrowDown') to(at + 1)
    else if (event.key === 'ArrowUp') to(at - 1)
    else if (event.key === 'Home') to(0)
    else if (event.key === 'End') to(-1)
    else if (event.key === 'ArrowLeft' && inside) inside = null
    else if (event.key === 'ArrowRight') (document.activeElement as HTMLElement).dataset.more && (document.activeElement as HTMLElement).click()
    else if (event.key === 'Escape' || event.key === 'Tab') close()
    else if (event.key.length === 1 && !event.metaKey && !event.ctrlKey && event.key !== ' ') {
      const letter = event.key.toLowerCase()
      const starts = (button: HTMLElement) => button.textContent!.trim().toLowerCase().startsWith(letter)
      ;[...buttons.slice(at + 1), ...buttons.slice(0, at + 1)].find(starts)?.focus()
    } else return
    event.preventDefault()
    event.stopPropagation()
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="behind" onclick={close} oncontextmenu={(event) => (event.preventDefault(), close())}></div>
<div class="menu" role="menu" tabindex="-1" bind:this={box} style:left="{left}px" style:top="{top}px" onkeydown={keys}>
  {#if inside}
    <button class="item back" role="menuitem" onclick={() => (inside = null)}><ChevronLeft size={14} />{inside.title}</button>
  {:else if menu.title}
    <div class="title dim small">{menu.title}</div>
  {/if}
  {#each items as item, index (index)}
    {#if item.title === '-'}
      <hr />
    {:else}
      {const Icon = $derived(item.icon)}
      <button
        class={['item', { danger: item.danger }]} disabled={item.disabled} data-more={item.children ? '' : undefined}
        role={item.checked === undefined ? 'menuitem' : 'menuitemcheckbox'} aria-checked={item.checked}
        onclick={() => pick(item)}
      >
        {#if checks}<span class="mark">{#if item.checked}<Check size={14} strokeWidth={2.6} />{/if}</span>{/if}
        {#if Icon}<Icon size={14} />{/if}
        {#if item.dot}<Glyph dot={item.dot} />{/if}
        <span class="grow cut">{item.title}</span>
        {#if item.children}<ChevronRight size={14} opacity={0.5} />{/if}
      </button>
    {/if}
  {/each}
</div>

<style>
  .behind { position: fixed; inset: 0; z-index: 90; }
  .menu { position: fixed; z-index: 91; min-width: 190px; max-width: min(320px, calc(100vw - 16px)); max-height: calc(100dvh - 16px); overflow: auto; padding: 5px; border-radius: 11px; background: color-mix(in srgb, var(--card) 96%, var(--text)); color: var(--text); box-shadow: 0 0 0 1px var(--border), 0 12px 36px rgb(0 0 0 / 0.28); outline: none; }
  .title { padding: 4px 9px; }
  .item { display: flex; align-items: center; gap: 8px; width: 100%; min-height: 28px; padding: 3px 9px; border-radius: 7px; }
  .item:hover:not(:disabled), .item:focus { background: var(--accent); color: white; outline: none; }
  .danger { color: var(--red); }
  .danger:hover:not(:disabled), .danger:focus { background: var(--red); }
  .back { font-weight: 650; }
  .mark { width: 14px; display: inline-flex; flex: none; }
  hr { margin: 5px 9px; border: 0; border-top: 1px solid var(--border); }
  @media (pointer: coarse) { .item { min-height: 40px; } }
</style>
