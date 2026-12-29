<!-- Notes: formatted while reading, Markdown while editing. Saves after a pause and on leaving. -->
<script lang="ts">
  import { tick } from 'svelte'
  import { continueList, toggleBox, wrap } from '../lib/markdown'
  import Formatted from './Formatted.svelte'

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
  /** What the draft was last saved as, or started from. */
  let base = ''
  /** Holds the box as tall as the editor was, so leaving it doesn't move what's below. */
  let tall = $state(0)
  let pressed = false
  let timer: ReturnType<typeof setTimeout> | undefined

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
    else void edit(event)
  }
</script>

<svelte:window onpagehide={flush} onpointerdowncapture={() => (pressed = true)} onpointerupcapture={() => (pressed = false)}
  onpointercancelcapture={() => (pressed = false)} />

{#if editing}
  <textarea class="field area" aria-label="Notes" bind:this={area} bind:value={draft} oninput={typed} onblur={left} onkeydown={keys} onpaste={paste}></textarea>
{:else}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div class="notes" role="group" tabindex="0" aria-label="Notes. Press Return to edit." style:min-height={tall ? `${tall}px` : undefined} onclick={click}
    onkeydown={(event) => event.key === 'Enter' && event.target === event.currentTarget && (event.preventDefault(), void edit())}>
    {#if value.trim()}<Formatted text={value} {image} />{:else}<p class="dim">Add notes…</p>{/if}
  </div>
{/if}

<style>
  .area { min-height: 180px; field-sizing: content; max-height: 60vh; font-family: var(--mono); font-size: 12.5px; }
  .notes { min-height: 120px; padding: 7px 11px; border: 1px solid transparent; border-radius: 8px; background: color-mix(in srgb, currentColor 5%, transparent); cursor: text; }
</style>
