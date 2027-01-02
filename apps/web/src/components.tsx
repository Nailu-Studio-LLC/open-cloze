// Parts that more than one page uses.
import { useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { call, type FailureCode } from './api/call.ts'
import { api } from './api/client.ts'
import type { components } from './api/schema.ts'

/** The white sheet that holds a page's content. */
export function Sheet({ busy, children }: { busy?: boolean; children: ReactNode }) {
  return (
    <main className="sheet" id="content" tabIndex={-1} aria-busy={busy || undefined}>
      {children}
    </main>
  )
}

export function Failure({ code, onRetry }: { code: FailureCode; onRetry: () => void }) {
  const { t } = useTranslation()
  return (
    <div className="panel">
      <p className="lead" role="alert">
        {t(`errors.${code}`)}
      </p>
      <div className="actions near">
        <button type="button" className="primary" onClick={onRetry} autoFocus>
          {t('common.retry')}
        </button>
      </div>
    </div>
  )
}

/** Adds 10 new words to today. */
export function LearnMore({
  onMore,
}: {
  onMore: (summary: components['schemas']['Summary']) => void
}) {
  const { t } = useTranslation()
  const [state, setState] = useState<'idle' | 'busy' | 'none' | FailureCode>('idle')

  async function add() {
    if (state === 'busy') return
    setState('busy')
    const result = await call(api.POST('/api/practice/more-new'))
    if ('failure' in result) setState(result.failure)
    else if (result.data.new_left === 0) setState('none')
    else onMore(result.data)
  }

  if (state === 'none') return <p role="status">{t('done.no_more')}</p>
  return (
    <>
      {state !== 'idle' && state !== 'busy' && (
        <p role="alert" className="error">
          {t(`errors.${state}`)}
        </p>
      )}
      <button
        type="button"
        className="primary"
        onClick={() => void add()}
        aria-disabled={state === 'busy'}
        autoFocus
      >
        {t('done.more')}
      </button>
    </>
  )
}
