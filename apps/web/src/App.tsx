import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { call } from './api/call.ts'
import { api } from './api/client.ts'
import { Sheet } from './components.tsx'
import { Credits } from './pages/Credits.tsx'
import { Home } from './pages/Home.tsx'
import { Settings } from './pages/Settings.tsx'
import { Practice } from './practice/Practice.tsx'
import { Link } from './Link.tsx'
import { usePath } from './router.ts'

const PAGES = {
  '/': { name: 'home', Page: Home },
  '/practice': { name: 'practice', Page: Practice },
  '/settings': { name: 'settings', Page: Settings },
  '/credits': { name: 'credits', Page: Credits },
} as const

const NAV = ['/practice', '/settings', '/credits'] as const

// "Today" depends on the time zone, so the server must have it before any page asks.
// If this fails, the pages still load, and report their own errors.
let sentTimeZone: Promise<unknown> | undefined
const sendTimeZone = () =>
  (sentTimeZone ??= call(
    api.PATCH('/api/settings', {
      body: { time_zone: Intl.DateTimeFormat().resolvedOptions().timeZone },
    }),
  ))

function App() {
  const { t } = useTranslation()
  const path = usePath()
  const [ready, setReady] = useState(false)
  const route = path in PAGES ? PAGES[path as keyof typeof PAGES] : undefined
  const page = t(`pages.${route?.name ?? 'not_found'}`)

  useEffect(() => {
    void sendTimeZone().then(() => setReady(true))
  }, [])

  useEffect(() => {
    document.title = path === '/' ? t('app.name') : t('app.title', { page })
  }, [path, page, t])

  // After a link, start reading at the new page, unless it put the focus somewhere itself.
  const shownPath = useRef(path)
  useEffect(() => {
    if (shownPath.current === path) return
    shownPath.current = path
    const content = document.getElementById('content')
    if (content && !content.contains(document.activeElement)) content.focus()
  }, [path])

  return (
    <div className="shell">
      <a className="skip" href="#content">
        {t('app.skip')}
      </a>
      <header>
        <Link className="logo" href="/" aria-current={path === '/' ? 'page' : undefined}>
          {t('app.name')}
        </Link>
        <nav aria-label={t('app.nav')}>
          {NAV.map((href) => (
            <Link key={href} href={href} aria-current={path === href ? 'page' : undefined}>
              {t(`pages.${PAGES[href].name}`)}
            </Link>
          ))}
        </nav>
      </header>
      {!ready ? (
        <Sheet busy>
          <p className="quiet">{t('common.loading')}</p>
        </Sheet>
      ) : route ? (
        <route.Page />
      ) : (
        <NotFound />
      )}
    </div>
  )
}

function NotFound() {
  const { t } = useTranslation()
  return (
    <Sheet>
      <div className="panel">
        <h1 className="lead">{t('pages.not_found')}</h1>
        <div className="actions near">
          <Link className="button primary" href="/">
            {t('common.go_home')}
          </Link>
        </div>
      </div>
    </Sheet>
  )
}

export default App
