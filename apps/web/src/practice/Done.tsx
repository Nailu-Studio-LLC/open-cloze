import { useTranslation } from 'react-i18next'
import type { components } from '../api/schema.ts'
import { LearnMore } from '../components.tsx'
import { Link } from '../Link.tsx'

/** The end of a session. */
export function Done({
  practised,
  onMore,
}: {
  practised: number
  onMore: (summary: components['schemas']['Summary']) => void
}) {
  const { t } = useTranslation()
  return (
    <div className="panel">
      <h2 className="lead">{t('done.title')}</h2>
      {practised > 0 && <p>{t('done.practised', { count: practised })}</p>}
      <div className="actions">
        <Link className="button" href="/">
          {t('common.go_home')}
        </Link>
        <LearnMore onMore={onMore} />
      </div>
    </div>
  )
}
