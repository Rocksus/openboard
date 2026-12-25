<script lang="ts" module>
  import { SYMBOLS } from '../lib/symbols'

  const paths = new Map(SYMBOLS)

  /** Names from older versions come without `.fill`; a name without a drawing shows the folder. */
  const pathOf = (name: string) =>
    paths.get(name) ?? paths.get(`${name}.fill`) ?? paths.get(name.replace(/\.fill$/, '')) ?? paths.get('folder.fill')!

  const isEmoji = (icon: string) => /^[^\x00-\x7f]/.test(icon) || /^[0-9#*]\ufe0f?\u20e3/.test(icon)
</script>

<script lang="ts">
  let { icon, size = 16 }: { icon: string; size?: number } = $props()
</script>

{#if isEmoji(icon)}
  <span style:font-size="{size * 0.9}px" style:width="{size}px" style:height="{size}px" aria-hidden="true">{icon}</span>
{:else}
  <svg width={size} height={size} viewBox="0 0 256 256" fill="currentColor" aria-hidden="true"><path d={pathOf(icon)} /></svg>
{/if}

<style>
  span { display: inline-grid; place-items: center; line-height: 1; flex: none; }
</style>
