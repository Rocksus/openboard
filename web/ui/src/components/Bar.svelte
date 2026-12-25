<script lang="ts">
  import { percent } from '../lib/board'

  let { done, total, color }: { done: number; total: number; color?: string } = $props()
</script>

<div class="bar" role="progressbar" aria-label="Done" aria-valuenow={percent(done, total)} aria-valuemin={0} aria-valuemax={100}>
  <div style:width="{percent(done, total)}%" style:background={color}></div>
</div>
