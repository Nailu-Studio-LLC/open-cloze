// A placeholder that proves the API connection. Replace it with the real screens.
import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { api } from './api/client.ts'
import type { components } from './api/schema.ts'

function App() {
  const { t } = useTranslation()
  const [summary, setSummary] = useState<components['schemas']['Summary']>()
  const [failed, setFailed] = useState<components['schemas']['ErrorCode']>()

  useEffect(() => {
    api.GET('/api/practice/summary').then(
      ({ data, error }) => {
        if (data) setSummary(data)
        // The dev proxy answers without a code when the server is down.
        else setFailed(error?.error?.code ?? 'internal')
      },
      () => setFailed('internal'),
    )
  }, [])

  if (failed) return <p>{t(`errors.${failed}`)}</p>
  if (!summary) return <p>{t('home.loading')}</p>
  return (
    <>
      <p>{t('home.reviews_due', { count: summary.reviews_due })}</p>
      <p>{t('home.new_left', { count: summary.new_left })}</p>
    </>
  )
}

export default App
