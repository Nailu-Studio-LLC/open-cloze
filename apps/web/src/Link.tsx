import type { ComponentProps, MouseEvent } from 'react'
import { navigate } from './router.ts'

/** A link to one of our own pages, without a page load. */
export function Link({ href, ...props }: ComponentProps<'a'> & { href: string }) {
  function onClick(event: MouseEvent) {
    // Let the browser open new tabs and windows.
    if (event.button || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) {
      return
    }
    event.preventDefault()
    navigate(href)
  }
  return <a href={href} onClick={onClick} {...props} />
}
