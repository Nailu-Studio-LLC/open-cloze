import type { components } from './schema.ts'

/** An error code from the server, or `network` if there was no proper reply. */
export type FailureCode = components['schemas']['ErrorCode'] | 'network'

export type Result<T> = { data: T } | { failure: FailureCode }

/** Waits for a request, and turns every way to fail into a code. */
export async function call<T>(
  request: Promise<{ data?: T; error?: components['schemas']['ErrorBody'] }>,
): Promise<Result<T>> {
  try {
    const { data, error } = await request
    if (data !== undefined) return { data }
    // A proxy answers without a code when the server is down.
    return { failure: error?.error?.code ?? 'network' }
  } catch {
    return { failure: 'network' }
  }
}
