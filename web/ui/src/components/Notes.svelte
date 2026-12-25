<!-- Notes: formatted while reading, Markdown while editing. Saves after a pause and on leaving. -->
<script lang="ts">
  import { tick } from 'svelte'
  import { continueList, render, toggleBox, wrap } from '../lib/markdown'
  import { copy } from '../lib/ui.svelte'

  let { value, save, image = () => null, attach, live = false }: {
    value: string
    /** Gets the new text and the text the edit started from. */
    save: (text: string, from: string) => void
    image?: (storageKey: string) => string | null
    /** Stores a pasted picture and answers its Markdown. */
    attach?: (file: File) => Promise<string | null>
    /** Hands on every keystroke, for a form that saves by itself. */
    live?: boolean
  } = $props()

  let editing = $state(false)
  let draft = $state('')
  let area = $state<HTMLTextAreaElement>()
  let shown = $state<HTMLElement>()
  /** What the draft was last saved as, or started from. */
  let base = ''
  /** Holds the box as tall as the editor was, so leaving it doesn't move what's below. */
  let tall = $state(0)
  let pressed = false
  let timer: ReturnType<typeof setTimeout> | undefined
  const html = $derived(render(value, image))

  async function edit(event?: MouseEvent) {
    const target = event?.target as HTMLElement | undefined
    if (target?.closest('a, input, button') || getSelection()?.toString()) return
    base = draft = value
    editing = true
    await tick()
    area?.focus()
  }

  function flush() {
    clearTimeout(timer)
    if (!editing || draft === base) return
    save(draft, base)
    base = draft
  }

  function typed() {
    clearTimeout(timer)
    if (live) flush()
    else timer = setTimeout(flush, 2000)
  }

  function done() {
    flush()
    tall = area?.offsetHeight ?? 0
    editing = false
  }

  /** The press that takes the focus still has to land on what it was aimed at. */
  function left() {
    if (!pressed) return done()
    flush()
    addEventListener('pointerup', () => setTimeout(() => editing && document.activeElement !== area && done()), { once: true })
  }

  // Another task, or a closed panel, takes the editor away: what was typed is saved first.
  $effect(() => () => flush())

  function put(text: string, start: number, end = start) {
    draft = text
    typed()
    void tick().then(() => area?.setSelectionRange(start, end))
  }

  function keys(event: KeyboardEvent) {
    const { selectionStart: start, selectionEnd: end } = area!
    const mark = (event.metaKey || event.ctrlKey) && !event.altKey && { b: '**', i: '*' }[event.key.toLowerCase()]
    if (mark) {
      const next = wrap(draft, start, end, mark)
      put(next.text, next.start, next.end)
    } else if (event.key === 'Escape') {
      done()
    } else if (event.key === 'Enter' && !event.shiftKey && !event.isComposing && !event.metaKey && !event.ctrlKey && start === end) {
      const line = draft.lastIndexOf('\n', start - 1) + 1
      const next = continueList(draft.slice(line, start))
      if (next === undefined) return
      if (next === null) put(draft.slice(0, line) + draft.slice(start), line)
      else put(`${draft.slice(0, start)}\n${next}${draft.slice(end)}`, start + 1 + next.length)
    } else return
    event.preventDefault()
    event.stopPropagation()
  }

  async function paste(event: ClipboardEvent) {
    const file = [...(event.clipboardData?.files ?? [])].find((file) => file.type.startsWith('image/'))
    if (!file || !attach) return
    event.preventDefault()
    const at = area!.selectionStart
    const text = await attach(file)
    if (text) put(draft.slice(0, at) + text + draft.slice(at), at + text.length)
  }

  function click(event: MouseEvent) {
    const target = event.target as HTMLElement
    if (target instanceof HTMLInputElement && target.dataset.box) save(toggleBox(value, Number(target.dataset.box)), value)
    else if (target.dataset.copy !== undefined) void copy(target.parentElement!.querySelector('code')?.textContent ?? '')
    else void edit(event)
  }

  $effect(() => {
    void html
    const blocks = [...(shown?.querySelectorAll<HTMLElement>('code[data-language]') ?? [])]
    if (blocks.length === 0) return
    // Only notes with code load the highlighter.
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

<svelte:window onpagehide={flush} onpointerdowncapture={() => (pressed = true)} onpointerupcapture={() => (pressed = false)}
  onpointercancelcapture={() => (pressed = false)} />

{#if editing}
  <textarea class="field area" aria-label="Notes" bind:this={area} bind:value={draft} oninput={typed} onblur={left} onkeydown={keys} onpaste={paste}></textarea>
{:else}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div class="notes" role="group" tabindex="0" aria-label="Notes. Press Return to edit." bind:this={shown} style:min-height={tall ? `${tall}px` : undefined} onclick={click}
    onkeydown={(event) => event.key === 'Enter' && event.target === event.currentTarget && (event.preventDefault(), void edit())}>
    {#if value.trim()}{@html html}{:else}<p class="dim">Add notes…</p>{/if}
  </div>
{/if}

<style>
  .area { min-height: 180px; field-sizing: content; max-height: 60vh; font-family: var(--mono); font-size: 12.5px; }
  .notes { min-height: 120px; padding: 7px 11px; border: 1px solid transparent; border-radius: 8px; background: color-mix(in srgb, currentColor 5%, transparent); cursor: text; overflow-wrap: anywhere; line-height: 1.55; user-select: text; }
  .notes :global(:first-child) { margin-top: 0; }
  .notes :global(:is(p, ul, ol, blockquote, pre, table)) { margin: 0 0 9px; }
  .notes :global(:is(h1, h2, h3, h4, h5, h6)) { margin: 14px 0 6px; font-size: 14px; font-weight: 700; letter-spacing: 0; }
  .notes :global(h1) { font-size: 18px; }
  .notes :global(h2) { font-size: 16px; }
  .notes :global(:is(ul, ol)) { padding-left: 21px; }
  .notes :global(li.check) { list-style: none; margin-left: -20px; }
  .notes :global(li.check input) { width: 14px; height: 14px; margin: 0 7px 0 0; vertical-align: -2px; accent-color: var(--accent); cursor: pointer; }
  .notes :global(blockquote) { padding-left: 11px; border-left: 3px solid color-mix(in srgb, currentColor 25%, transparent); opacity: 0.8; }
  .notes :global(code) { padding: 1px 4px; border-radius: 4px; background: color-mix(in srgb, currentColor 9%, transparent); font-family: var(--mono); font-size: 12px; }
  .notes :global(pre) { position: relative; padding: 10px 12px; border-radius: 8px; background: color-mix(in srgb, currentColor 8%, transparent); overflow: auto; cursor: auto; }
  .notes :global(pre code) { padding: 0; background: none; }
  .notes :global(pre button) { position: absolute; top: 5px; right: 5px; padding: 1px 8px; border-radius: 6px; font-size: 11px; background: color-mix(in srgb, currentColor 12%, transparent); opacity: 0; }
  .notes :global(:is(pre:hover button, pre button:focus-visible)) { opacity: 1; }
  @media (pointer: coarse) { .notes :global(pre button) { opacity: 1; } }
  .notes :global(img) { max-width: 100%; border-radius: 7px; }
  .notes :global(table) { border-collapse: collapse; }
  .notes :global(:is(td, th)) { padding: 3px 8px; border: 1px solid color-mix(in srgb, currentColor 20%, transparent); }
  .notes :global(hr) { border: 0; border-top: 1px solid color-mix(in srgb, currentColor 20%, transparent); }
  .notes :global(:is(.hljs-keyword, .hljs-literal, .hljs-built_in, .hljs-tag, .hljs-name)) { color: light-dark(#ad3da4, #ff7ab2); }
  .notes :global(:is(.hljs-string, .hljs-regexp)) { color: light-dark(#c41a16, #ff8170); }
  .notes :global(:is(.hljs-number, .hljs-symbol)) { color: light-dark(#1c00cf, #d9c97c); }
  .notes :global(:is(.hljs-comment, .hljs-quote)) { opacity: 0.6; }
  .notes :global(:is(.hljs-title, .hljs-attr, .hljs-attribute, .hljs-type)) { color: light-dark(#0b6e99, #6bdfff); }
</style>
