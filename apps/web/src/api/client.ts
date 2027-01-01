import createClient from 'openapi-fetch'
import type { paths } from './schema.ts'

export const api = createClient<paths>({
  // The API is on the same origin. Node has no `location`, and needs a full URL.
  baseUrl: typeof location === 'undefined' ? 'http://localhost' : location.origin,
  // Looked up on each call, so that mocks started later still apply.
  fetch: (request) => globalThis.fetch(request),
})
