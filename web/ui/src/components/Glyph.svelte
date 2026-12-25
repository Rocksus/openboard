<!-- The small drawn signs: a status, a type, a priority, or a color dot. -->
<script lang="ts">
  import Bug from '@lucide/svelte/icons/bug'
  import SquareArrowUpRight from '@lucide/svelte/icons/square-arrow-up-right'
  import SquareCheck from '@lucide/svelte/icons/square-check'
  import Sparkles from '@lucide/svelte/icons/sparkles'
  import { app } from '../lib/app.svelte'
  import { token } from '../lib/theme'
  import { KIND_TITLE, PRIORITY_TITLE, STATUS_TITLE, type Kind, type Priority, type Status } from '../lib/types'

  let { status, kind, priority, dot, size = 16, faded = false }: {
    status?: Status
    kind?: Kind
    priority?: Priority
    dot?: string
    size?: number
    faded?: boolean
  } = $props()

  const KINDS = {
    task: [SquareCheck, 'blue'],
    feature: [Sparkles, 'indigo'],
    improvement: [SquareArrowUpRight, 'green'],
    bug: [Bug, 'red'],
  } as const
  const BARS: Record<Priority, [count: number, color: string]> = {
    urgent: [4, 'red'],
    high: [4, 'orange'],
    medium: [3, 'yellow'],
    low: [2, 'blue'],
    none: [0, 'gray'],
  }
  const color = (name: string) => token(faded ? 'gray' : name, app.dark)
</script>

{#if status}
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" role="img" aria-label={STATUS_TITLE[status]}>
    {#if status === 'done'}
      <circle cx="8" cy="8" r="7" fill={token('green', app.dark)} />
      <path d="M4.8 8.2 7 10.4l4.2-4.6" stroke="white" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
    {:else}
      <circle cx="8" cy="8" r="6.2" stroke={status === 'doing' ? token('orange', app.dark) : 'currentColor'} stroke-width="1.5"
        opacity={status === 'doing' ? 1 : 0.65} stroke-dasharray={status === 'backlog' ? '2.4 2.1' : undefined} />
      {#if status === 'doing'}<path d="M8 1.8a6.2 6.2 0 0 1 0 12.4Z" fill={token('orange', app.dark)} />{/if}
    {/if}
  </svg>
{:else if kind}
  {const [Icon, name] = $derived(KINDS[kind])}
  <span class="kind" style:--c={color(name)} style:width="{size + 4}px" style:height="{size + 4}px" title={KIND_TITLE[kind]}>
    <Icon size={size - 3} strokeWidth={2.2} aria-label={KIND_TITLE[kind]} />
  </span>
{:else if priority}
  {const [count, name] = $derived(BARS[priority])}
  <svg width={size} height={size} viewBox="0 0 16 16" role="img" aria-label={PRIORITY_TITLE[priority]} style:color={color(name)}>
    {#if priority === 'urgent'}
      <rect x="1.5" y="1.5" width="13" height="13" rx="3" fill="currentColor" />
      <path d="M8 4.6v4" stroke="white" stroke-width="1.8" stroke-linecap="round" /><circle cx="8" cy="11.3" r="1.05" fill="white" />
    {:else}
      {#each [0, 1, 2, 3] as i (i)}
        <rect x={1 + i * 3.8} y={10 - i * 2.7} width="2.6" height={4 + i * 2.7} rx="0.9" fill="currentColor" opacity={i < count ? 1 : 0.28} />
      {/each}
    {/if}
  </svg>
{:else}
  <span class="dot" style:background={token(dot ?? 'gray', app.dark)}></span>
{/if}

<style>
  .kind { display: inline-grid; place-items: center; border-radius: 5px; color: var(--c); background: color-mix(in srgb, var(--c) 15%, transparent); flex: none; }
  .dot { width: 8px; height: 8px; border-radius: 50%; flex: none; }
</style>
