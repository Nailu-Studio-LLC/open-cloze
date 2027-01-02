import react from '@vitejs/plugin-react'
import { defineConfig } from 'vitest/config'

// The object form keeps the browser's Host header, which the server checks.
const server = { target: 'http://127.0.0.1:8080' }

export default defineConfig({
  plugins: [react()],
  server: { proxy: { '/api': server, '/audio': server } },
  // `public` only holds the mock's service worker, which real builds must not ship.
  build: { copyPublicDir: process.env.VITE_MOCK === '1' },
  // The tests in `e2e` run in a browser, with Playwright.
  test: { include: ['src/**/*.test.ts'] },
})
