<!-- The one open question (ui.question): a yes or no, or a short text. -->
<script lang="ts">
  import { ui } from '../lib/ui.svelte'
  import Modal from './Modal.svelte'

  const question = ui.question!
  const asks = question.value !== undefined
  let value = $state(question.value ?? '')
  const ready = $derived(!asks || value.trim() !== '')
</script>

<div class="over">
  <Modal title={question.title} width={400} close={() => ui.answer(null)}>
    <form class="form" id="ask" onsubmit={(event) => (event.preventDefault(), ready && ui.answer(value))}>
      {#if question.text}<p class="dim">{question.text}</p>{/if}
      {#if asks}<input class="field" data-first aria-label={question.title} bind:value onfocus={(event) => event.currentTarget.select()} />{/if}
    </form>
    {#snippet footer()}
      <button class="button" onclick={() => ui.answer(null)}>Cancel</button>
      <button class="button {question.danger ? 'danger' : 'primary'}" form="ask" type="submit" disabled={!ready} data-first={asks ? undefined : ''}>{question.confirm}</button>
    {/snippet}
  </Modal>
</div>

<style>
  .over { position: relative; z-index: 60; }
</style>
