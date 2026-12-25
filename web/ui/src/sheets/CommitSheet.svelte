<script lang="ts">
  import Modal from '../components/Modal.svelte'
  import type { CommitDetails } from '../lib/types'
  import { copy } from '../lib/ui.svelte'

  let { details }: { details: CommitDetails } = $props()
</script>

<Modal title="Commit {details.id.slice(0, 7)}" width={760}>
  <pre>{details.text}</pre>
  {#snippet footer()}
    {#if details.github_url}<a class="button" href={details.github_url} target="_blank" rel="noopener noreferrer">Open on GitHub</a>{/if}
    <button class="button" onclick={() => copy(details.id)}>Copy ID</button>
  {/snippet}
</Modal>

<style>
  pre { margin: 0; font: 12px/1.55 var(--mono); white-space: pre-wrap; overflow-wrap: anywhere; }
</style>
