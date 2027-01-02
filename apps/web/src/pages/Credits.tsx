import { Trans, useTranslation } from 'react-i18next'
import { Sheet } from '../components.tsx'

// Keep in step with content/LICENCES.md.
const SECTIONS = {
  words: {
    nawl: 'https://www.newgeneralservicelist.com/new-academic-word-list',
    ngsl: 'https://www.newgeneralservicelist.com/new-general-service-list',
    licence: 'https://creativecommons.org/licenses/by-sa/4.0/',
  },
  sentences: {
    tatoeba: 'https://tatoeba.org/',
    licence: 'https://creativecommons.org/licenses/by/2.0/fr/',
  },
  audio: {
    kokoro: 'https://huggingface.co/hexgrad/Kokoro-82M',
    licence: 'https://www.apache.org/licenses/LICENSE-2.0',
  },
  fonts: {
    besley: 'https://github.com/indestructible-type/Besley',
    public: 'https://github.com/uswds/public-sans',
    licence: 'https://openfontlicense.org/',
  },
  code: {
    licence: 'https://www.gnu.org/licenses/agpl-3.0.html',
    repo: 'https://github.com/Nailu-Studio-LLC/open-cloze',
  },
} as const

export function Credits() {
  const { t } = useTranslation()
  return (
    <>
      <aside className="side">
        <h1 className="side-title">{t('pages.credits')}</h1>
      </aside>
      <Sheet>
        <dl className="credits">
          {(Object.keys(SECTIONS) as (keyof typeof SECTIONS)[]).map((name) => (
            <div key={name}>
              <dt>{t(`credits.${name}`)}</dt>
              <dd>
                <Trans
                  i18nKey={`credits.${name}_text`}
                  components={Object.fromEntries(
                    // `Trans` fills in the text of each link. It cannot use names of HTML
                    // elements without content, such as `source`.
                    Object.entries(SECTIONS[name]).map(([tag, url]) => [
                      tag,
                      <a key={tag} href={url} />,
                    ]),
                  )}
                />
              </dd>
            </div>
          ))}
        </dl>
      </Sheet>
    </>
  )
}
