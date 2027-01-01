import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// The object form keeps the browser's Host header, which the server checks.
const server = { target: 'http://127.0.0.1:8080' }

export default defineConfig({
  plugins: [react()],
  server: { proxy: { '/api': server, '/audio': server } },
})
