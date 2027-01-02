import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import App from './App.tsx'
import './i18n/index.ts'
import './styles.css'

// `VITE_MOCK=1` serves a fake API from the browser. Builds without it drop this.
if (import.meta.env.VITE_MOCK === '1') {
  const { worker } = await import('./mocks/browser.ts')
  await worker.start({ onUnhandledFrame: 'bypass' })
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
