import { useState, type FormEvent } from 'react'
import { Trans, useTranslation } from 'react-i18next'
import { call, type FailureCode } from '../api/call.ts'
import { api } from '../api/client.ts'
import type { components } from '../api/schema.ts'
import { Failure, Sheet } from '../components.tsx'
import { useLoaded } from '../useLoaded.ts'

export function Settings() {
  const { t } = useTranslation()
  const { result, reload } = useLoaded(() => call(api.GET('/api/settings')))
  return (
    <>
      <aside className="side">
        <h1 className="side-title">{t('pages.settings')}</h1>
      </aside>
      <Sheet busy={!result}>
        {!result && <p className="quiet">{t('common.loading')}</p>}
        {result && 'failure' in result && <Failure code={result.failure} onRetry={reload} />}
        {result && 'data' in result && <SettingsForm settings={result.data} />}
      </Sheet>
    </>
  )
}

function SettingsForm({ settings }: { settings: components['schemas']['Settings'] }) {
  const { t } = useTranslation()
  const [value, setValue] = useState(String(settings.new_per_day))
  const [status, setStatus] = useState<'idle' | 'saving' | 'saved' | 'invalid' | FailureCode>(
    'idle',
  )
  const failed = status !== 'idle' && status !== 'saving' && status !== 'saved'

  async function save(event: FormEvent) {
    event.preventDefault()
    if (status === 'saving') return
    const new_per_day = Number(value)
    const valid = /^\d+$/.test(value.trim()) && new_per_day <= 100
    if (!valid) return setStatus('invalid')
    setStatus('saving')
    const result = await call(api.PATCH('/api/settings', { body: { new_per_day } }))
    setStatus('failure' in result ? result.failure : 'saved')
  }

  return (
    <form className="panel" onSubmit={(event) => void save(event)} noValidate>
      <label htmlFor="new-per-day">{t('settings.new_per_day')}</label>
      <input
        id="new-per-day"
        className="field"
        type="text"
        inputMode="numeric"
        autoComplete="off"
        value={value}
        aria-describedby="new-per-day-help settings-status"
        aria-invalid={status === 'invalid'}
        onChange={(event) => {
          setValue(event.target.value)
          setStatus('idle')
        }}
      />
      <p id="new-per-day-help" className="quiet">
        {t('settings.new_per_day_help')}
      </p>
      <p className="quiet">
        <Trans
          i18nKey="settings.time_zone"
          values={{ zone: settings.time_zone }}
          components={{ z: <b /> }}
        />
      </p>
      <div className="actions near">
        <button type="submit" className="primary" aria-disabled={status === 'saving'}>
          {t(status === 'saving' ? 'settings.saving' : 'settings.save')}
        </button>
        <p id="settings-status" role="status" className={failed ? 'error' : undefined}>
          {status === 'saved' && t('settings.saved')}
          {status === 'invalid' && t('settings.invalid')}
          {failed && status !== 'invalid' && t(`errors.${status}`)}
        </p>
      </div>
    </form>
  )
}
