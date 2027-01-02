import { Trans, useTranslation } from 'react-i18next'
import { call } from '../api/call.ts'
import { api } from '../api/client.ts'
import { Failure, LearnMore, Sheet } from '../components.tsx'
import { navigate } from '../router.ts'
import { useLoaded } from '../useLoaded.ts'

const KEYS = [
  ['enter', 'check'],
  ['slash', 'first_letter'],
  ['shift_enter', 'give_up'],
  ['space', 'play'],
] as const

export function Home() {
  const { t } = useTranslation()
  const { result, reload } = useLoaded(() => call(api.GET('/api/practice/summary')))
  const start = () => navigate('/practice')

  return (
    <>
      <aside className="side" data-page="home">
        <h1>{t('pages.home')}</h1>
        <h2>{t('keys.title')}</h2>
        <dl className="keys">
          {KEYS.map(([key, action]) => (
            <div key={key}>
              <dt>
                <kbd>{t(`keys.${key}`)}</kbd>
              </dt>
              <dd>{t(`keys.${action}`)}</dd>
            </div>
          ))}
        </dl>
      </aside>
      <Sheet busy={!result}>
        {!result && <p className="quiet">{t('common.loading')}</p>}
        {result && 'failure' in result && <Failure code={result.failure} onRetry={reload} />}
        {result && 'data' in result && (
          <div className="panel">
            <Counts {...result.data} />
            <div className="actions">
              {result.data.reviews_due + result.data.new_left > 0 ? (
                <button type="button" className="primary" onClick={start} autoFocus>
                  {t('home.start')} <kbd>{t('keys.enter')}</kbd>
                </button>
              ) : (
                <LearnMore onMore={start} />
              )}
            </div>
          </div>
        )}
      </Sheet>
    </>
  )
}

function Counts({ reviews_due, new_left }: { reviews_due: number; new_left: number }) {
  const { t } = useTranslation()
  if (reviews_due + new_left === 0) return <p className="lead">{t('home.nothing')}</p>
  const components = { n: <span className="strapped" /> }
  return (
    <div className="counts">
      <p>
        <Trans i18nKey="home.reviews_due" count={reviews_due} components={components} />
      </p>
      <p>
        <Trans i18nKey="home.new_left" count={new_left} components={components} />
      </p>
    </div>
  )
}
