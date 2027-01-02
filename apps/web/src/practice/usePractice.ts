import { useEffect, useEffectEvent, useReducer } from 'react'
import { call } from '../api/call.ts'
import { api } from '../api/client.ts'
import { held, initial, isLocked, needsCards, reduce, type AttemptRequest } from './session.ts'

/** Runs the session's requests. Returns its state and what the user can do. */
export function usePractice() {
  const [state, dispatch] = useReducer(reduce, initial)
  const wanted = needsCards(state)

  const load = useEffectEvent(async (signal: AbortSignal) => {
    const exclude = held(state).join(',') || undefined
    // Counts are kept by the session, so they are only needed when it waits.
    const counts =
      state.phase === 'loading' && call(api.GET('/api/practice/summary', { signal }))
    const queue = await call(
      api.GET('/api/practice/queue', { params: { query: { exclude } }, signal }),
    )
    const summary = await counts
    if (signal.aborted) return
    if ('failure' in queue) {
      dispatch({ type: 'load_failed', code: queue.failure })
    } else if (summary && 'failure' in summary) {
      dispatch({ type: 'load_failed', code: summary.failure })
    } else {
      dispatch({
        type: 'loaded',
        items: queue.data.items,
        summary: summary ? summary.data : undefined,
      })
    }
  })
  useEffect(() => {
    if (!wanted) return
    const controller = new AbortController()
    void load(controller.signal)
    return () => controller.abort()
  }, [wanted])

  const post = useEffectEvent(async (body: AttemptRequest, isCurrent: () => boolean) => {
    const result = await call(api.POST('/api/practice/attempts', { body }))
    if (!isCurrent()) return
    if ('failure' in result) dispatch({ type: 'send_failed', code: result.failure })
    else dispatch({ type: 'replied', reply: result.data })
  })
  const { sending, pending } = state
  useEffect(() => {
    if (!sending || !pending) return
    let current = true
    void post(pending, () => current)
    return () => {
      current = false
    }
  }, [sending, pending])

  return {
    state,
    locked: isLocked(state),
    type: (text: string) => dispatch({ type: 'type', text }),
    hint: () => dispatch({ type: 'hint' }),
    send: (gaveUp: boolean) =>
      dispatch({ type: 'send', gaveUp, reviewId: crypto.randomUUID() }),
    next: () => dispatch({ type: 'next' }),
    reload: () => dispatch({ type: 'reload' }),
    more: (summary: { reviews_due: number; new_left: number }) =>
      dispatch({ type: 'more', summary }),
  }
}
