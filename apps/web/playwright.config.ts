import { defineConfig, devices } from '@playwright/test'

const baseURL = 'http://localhost:5174'

// Runs against the mock API. Each page load starts the mock afresh.
export default defineConfig({
  testDir: 'e2e',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  use: { baseURL, trace: 'retain-on-failure' },
  projects: [{ name: 'chromium', use: devices['Desktop Chrome'] }],
  webServer: {
    // The lock would stop this while `npm run dev` is running.
    command: 'npx vite --port 5174 --strictPort --bypass-lock',
    env: { VITE_MOCK: '1' },
    url: baseURL,
    reuseExistingServer: !process.env.CI,
  },
})
