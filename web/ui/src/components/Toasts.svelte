<script lang="ts">
  import X from '@lucide/svelte/icons/x'
  import { ui } from '../lib/ui.svelte'
</script>

<div class="toasts" role="status" aria-live="polite">
  {#each ui.toasts as toast (toast.id)}
    <div class={['toast', { error: toast.error }]}>
      <span class="grow">{toast.text}</span>
      {#if toast.action}<button class="do" onclick={() => { toast.action!.run(); ui.dismiss(toast.id) }}>{toast.action.title}</button>{/if}
      <button aria-label="Dismiss" onclick={() => ui.dismiss(toast.id)}><X size={14} /></button>
    </div>
  {/each}
</div>

<style>
  .toasts { position: fixed; inset: auto 0 max(18px, env(safe-area-inset-bottom)); z-index: 100; display: grid; justify-items: center; gap: 8px; padding: 0 12px; pointer-events: none; }
  .toast { display: flex; align-items: center; gap: 12px; max-width: 520px; padding: 9px 13px; border-radius: 11px; background: #2b2b2e; color: white; box-shadow: 0 8px 28px rgb(0 0 0 / 0.35); pointer-events: auto; overflow-wrap: anywhere; }
  .error { background: #b3261e; }
  .do { font-weight: 650; text-decoration: underline; text-underline-offset: 2px; }
</style>
