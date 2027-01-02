// Just enough routing for a few pages without parameters.
import { useSyncExternalStore } from 'react'

function subscribe(onChange: () => void) {
  addEventListener('popstate', onChange)
  return () => removeEventListener('popstate', onChange)
}

export const usePath = () => useSyncExternalStore(subscribe, () => location.pathname)

export function navigate(path: string) {
  if (path !== location.pathname) history.pushState(null, '', path)
  dispatchEvent(new PopStateEvent('popstate'))
}
