import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vitest/config'

// `npm run dev` serves the page with hot reload; run the server beside it (`cargo run` in web/server).
const server = 'http://127.0.0.1:8080'

export default defineConfig({
  plugins: [svelte()],
  server: { proxy: { '/api': server, '/mcp': server } },
  build: {
    target: 'es2023',
    // The first with light-dark(). For older ones it gets rewritten in a way that a color-scheme
    // from a variable, as the project themes set it, doesn't reach.
    cssTarget: ['chrome123', 'firefox120', 'safari17.5'],
    assetsInlineLimit: 0,
  },
  test: { environment: 'jsdom', include: ['src/**/*.test.ts'] },
})
