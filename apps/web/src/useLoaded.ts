import { useEffect, useEffectEvent, useState } from 'react'
import type { Result } from './api/call.ts'

/** Loads something when the page opens, and again on `reload`. */
export function useLoaded<T>(load: () => Promise<Result<T>>) {
  const [result, setResult] = useState<Result<T>>()
  const [round, setRound] = useState(0)
  const start = useEffectEvent(load)

  useEffect(() => {
    let current = true
    void start().then((loaded) => {
      if (current) setResult(loaded)
    })
    return () => {
      current = false
    }
  }, [round])

  return {
    result,
    reload: () => {
      setResult(undefined)
      setRound(round + 1)
    },
  }
}
