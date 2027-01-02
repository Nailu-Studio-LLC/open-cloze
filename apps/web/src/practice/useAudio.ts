import { useEffect, useEffectEvent, useRef, useState } from 'react'

/** Plays a clip once when it appears, and again on request. */
export function useAudio(url: string | null) {
  const audio = useRef<HTMLAudioElement>(null)
  const [failedUrl, setFailedUrl] = useState<string>()

  const play = useEffectEvent((clip: HTMLAudioElement) => {
    clip.currentTime = 0
    clip.play().catch((error: unknown) => {
      // Skipped clips and blocked autoplay are not faults: the button still works.
      const name = error instanceof DOMException ? error.name : ''
      if (name !== 'AbortError' && name !== 'NotAllowedError' && url) setFailedUrl(url)
    })
  })

  useEffect(() => {
    if (!url) return
    const clip = new Audio(url)
    audio.current = clip
    play(clip)
    return () => {
      clip.pause()
      audio.current = null
    }
  }, [url])

  return {
    failed: url !== null && url === failedUrl,
    replay: () => {
      const clip = audio.current
      if (!clip) return
      clip.currentTime = 0
      clip.play().catch(() => {})
    },
  }
}
