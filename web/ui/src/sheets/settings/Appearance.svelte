<script lang="ts">
  import { app } from '../../lib/app.svelte'
  import { prefs } from '../../lib/prefs.svelte'
  import { COLORS, token } from '../../lib/theme'
</script>

<label><span class="name">Appearance</span>
  <select class="field" bind:value={prefs.appearance}><option value="system">Same as the system</option><option value="light">Light</option><option value="dark">Dark</option></select></label>
<div class="part"><span class="name">Accent</span>
  <div class="row" role="radiogroup" aria-label="Accent">
    {#each COLORS as color (color)}<button class={['swatch', { on: prefs.accent === color }]} role="radio" aria-checked={prefs.accent === color} aria-label={color} style:background={token(color, app.dark)} onclick={() => (prefs.accent = color)}></button>{/each}
  </div></div>
<label class="row"><input type="checkbox" bind:checked={prefs.newAtTop} />Add new work items at the top of a lane</label>
<label class="row"><input type="checkbox" bind:checked={prefs.confirmDelete} />Ask before deleting a work item</label>
<p class="dim small">These are this browser’s own.</p>

<style>
  .swatch { width: 24px; height: 24px; border-radius: 50%; }
  .on { outline: 2px solid currentColor; outline-offset: 2px; }
  label.row { display: flex; }
</style>
