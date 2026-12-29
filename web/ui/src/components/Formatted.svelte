<!-- Markdown as it reads, with highlighted code. -->
<script lang="ts">
  import { render } from '../lib/markdown'
  import { copy } from '../lib/ui.svelte'

  let { text, image = () => null, fixed = false }: {
    text: string
    image?: (storageKey: string) => string | null
    /** Its checklists only show. */
    fixed?: boolean
  } = $props()

  let shown = $state<HTMLElement>()
  const html = $derived(render(text, image))

  function click(event: MouseEvent) {
    const target = event.target as HTMLElement
    if (target.dataset.copy !== undefined) void copy(target.parentElement!.querySelector('code')?.textContent ?? '')
  }

  $effect(() => {
    void html
    for (const box of shown?.querySelectorAll('input') ?? []) box.disabled = fixed
    const blocks = [...(shown?.querySelectorAll<HTMLElement>('code[data-language]') ?? [])]
    if (blocks.length === 0) return
    // Only text with code loads the highlighter.
    void import('highlight.js/lib/common').then(({ default: highlighter }) => {
      for (const block of blocks) {
        const language = block.dataset.language!
        if (!highlighter.getLanguage(language)) continue
        // It escapes the text itself, and only adds spans.
        block.innerHTML = highlighter.highlight(block.textContent ?? '', { language }).value
      }
    })
  })
</script>

<!-- The clicks are on the copy buttons inside, which the keyboard reaches by themselves. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="formatted" bind:this={shown} onclick={click}>{@html html}</div>

<style>
  .formatted { overflow-wrap: anywhere; line-height: 1.55; user-select: text; }
  .formatted :global(:first-child) { margin-top: 0; }
  .formatted :global(:is(p, ul, ol, blockquote, pre, table)) { margin: 0 0 9px; }
  .formatted :global(:is(h1, h2, h3, h4, h5, h6)) { margin: 14px 0 6px; font-size: 14px; font-weight: 700; letter-spacing: 0; }
  .formatted :global(h1) { font-size: 18px; }
  .formatted :global(h2) { font-size: 16px; }
  .formatted :global(:is(ul, ol)) { padding-left: 21px; }
  .formatted :global(li.check) { list-style: none; margin-left: -20px; }
  .formatted :global(li.check input) { width: 14px; height: 14px; margin: 0 7px 0 0; vertical-align: -2px; accent-color: var(--accent); cursor: pointer; }
  .formatted :global(blockquote) { padding-left: 11px; border-left: 3px solid color-mix(in srgb, currentColor 25%, transparent); opacity: 0.8; }
  .formatted :global(code) { padding: 1px 4px; border-radius: 4px; background: color-mix(in srgb, currentColor 9%, transparent); font-family: var(--mono); font-size: 12px; }
  .formatted :global(pre) { position: relative; padding: 10px 12px; border-radius: 8px; background: color-mix(in srgb, currentColor 8%, transparent); overflow: auto; cursor: auto; }
  .formatted :global(pre code) { padding: 0; background: none; }
  .formatted :global(pre button) { position: absolute; top: 5px; right: 5px; padding: 1px 8px; border-radius: 6px; font-size: 11px; background: color-mix(in srgb, currentColor 12%, transparent); opacity: 0; }
  .formatted :global(:is(pre:hover button, pre button:focus-visible)) { opacity: 1; }
  @media (pointer: coarse) { .formatted :global(pre button) { opacity: 1; } }
  .formatted :global(img) { max-width: 100%; border-radius: 7px; }
  .formatted :global(table) { border-collapse: collapse; }
  .formatted :global(:is(td, th)) { padding: 3px 8px; border: 1px solid color-mix(in srgb, currentColor 20%, transparent); }
  .formatted :global(hr) { border: 0; border-top: 1px solid color-mix(in srgb, currentColor 20%, transparent); }
  .formatted :global(:is(.hljs-keyword, .hljs-literal, .hljs-built_in, .hljs-tag, .hljs-name)) { color: light-dark(#ad3da4, #ff7ab2); }
  .formatted :global(:is(.hljs-string, .hljs-regexp)) { color: light-dark(#c41a16, #ff8170); }
  .formatted :global(:is(.hljs-number, .hljs-symbol)) { color: light-dark(#1c00cf, #d9c97c); }
  .formatted :global(:is(.hljs-comment, .hljs-quote)) { opacity: 0.6; }
  .formatted :global(:is(.hljs-title, .hljs-attr, .hljs-attribute, .hljs-type)) { color: light-dark(#0b6e99, #6bdfff); }
</style>
