<script lang="ts">
  import X from '@lucide/svelte/icons/x'
  import type { Snippet } from 'svelte'
  import { ui } from '../lib/ui.svelte'

  let { title, width = 480, top = false, close = () => ui.close(), children, footer }: {
    title: string
    width?: number
    /** Near the top without a title bar, for the command palette. */
    top?: boolean
    close?: () => void
    children: Snippet
    footer?: Snippet
  } = $props()

  let box = $state<HTMLElement>()

  $effect(() => {
    const before = document.activeElement as HTMLElement | null
    if (!box!.contains(before)) {
      ;(box!.querySelector<HTMLElement>('[data-first]') ?? box!).focus()
    }
    return () => before?.isConnected && before.focus({ preventScroll: true })
  })

  function keys(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.stopPropagation()
      close()
    } else if (event.key === 'Tab') {
      const stops = [...box!.querySelectorAll<HTMLElement>('button, input, textarea, select, a[href], [tabindex="0"]')].filter(
        (element) => !element.matches(':disabled') && element.offsetParent !== null,
      )
      const [first, last] = [stops[0], stops.at(-1)]
      if (event.shiftKey ? document.activeElement === first || document.activeElement === box : document.activeElement === last) {
        event.preventDefault()
        ;(event.shiftKey ? last : first)?.focus()
      }
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class={['behind', { top }]} onpointerdown={(event) => event.target === event.currentTarget && close()}>
  <div class="modal" role="dialog" aria-modal="true" aria-label={title} tabindex="-1" bind:this={box} style:width="{width}px" onkeydown={keys}>
    {#if !top}
      <header>
        <h2 class="grow cut">{title}</h2>
        <button class="icon" aria-label="Close" onclick={close}><X size={16} /></button>
      </header>
    {/if}
    <div class={['body', { flush: top }]}>{@render children()}</div>
    {#if footer}<footer>{@render footer()}</footer>{/if}
  </div>
</div>

<style>
  .behind { position: fixed; inset: 0; z-index: 50; display: grid; place-items: center; padding: 16px; background: rgb(0 0 0 / 0.32); }
  .behind.top { place-items: start center; padding-top: min(14vh, 120px); }
  .modal { display: flex; flex-direction: column; max-width: 100%; max-height: 100%; border-radius: 16px; background: var(--page-flat); color: var(--text); box-shadow: 0 0 0 1px var(--border), 0 24px 70px rgb(0 0 0 / 0.4); outline: none; overflow: hidden; }
  header { display: flex; align-items: center; padding: 12px 12px 4px 20px; }
  header h2 { font-size: 15px; }
  .body { padding: 10px 20px 20px; overflow: auto; min-height: 0; }
  .flush { padding: 0; display: flex; flex-direction: column; }
  footer { display: flex; align-items: center; justify-content: flex-end; gap: 8px; padding: 12px 20px; border-top: 1px solid var(--border); }
</style>
