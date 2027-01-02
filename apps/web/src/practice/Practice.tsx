import { useEffect, useRef, type FormEvent, type KeyboardEvent } from 'react'
import { Trans, useTranslation } from 'react-i18next'
import { Failure, Sheet } from '../components.tsx'
import { Blank } from './Blank.tsx'
import { Done } from './Done.tsx'
import { dueIn } from './due.ts'
import { hintLeft } from './hint.ts'
import { canContinue, missed, words, type State } from './session.ts'
import { useAudio } from './useAudio.ts'
import { usePractice } from './usePractice.ts'

export function Practice() {
  const { t } = useTranslation()
  const practice = usePractice()
  const { state } = practice

  return (
    <>
      <SessionList state={state} />
      <Sheet busy={state.phase === 'loading'}>
        {state.phase === 'loading' && <p className="quiet">{t('common.loading')}</p>}
        {state.phase === 'load_failed' && state.failure && (
          <Failure code={state.failure} onRetry={practice.reload} />
        )}
        {state.phase === 'done' && (
          <Done practised={state.answered.length} onMore={practice.more} />
        )}
        {state.current && <Card practice={practice} />}
      </Sheet>
    </>
  )
}

function SessionList({ state }: { state: State }) {
  const { t } = useTranslation()
  const done = words(state)
  const misses = missed(state)
  return (
    <aside className="side" data-quiet={state.phase === 'question' || undefined}>
      <h1>{t('pages.practice')}</h1>
      <h2>{t('practice.session')}</h2>
      {misses > 0 && (
        <p className="missed">
          {t('practice.missed', { count: misses })} <small>{t('practice.missed_note')}</small>
        </p>
      )}
      {done.length > 0 ? (
        <ul>
          {done.map((word) => (
            <li key={word}>{word}</li>
          ))}
        </ul>
      ) : (
        misses === 0 && <p className="side-note">{t('practice.session_empty')}</p>
      )}
    </aside>
  )
}

function Card({ practice }: { practice: ReturnType<typeof usePractice> }) {
  const { t } = useTranslation()
  const { state, locked } = practice
  const { phase, current: item, reveal, text } = state
  const input = useRef<HTMLInputElement>(null)
  const audio = useAudio(reveal?.audio_url ?? null)

  // A new card, or a button that went away, must not leave the keyboard without a target.
  useEffect(() => {
    input.current?.focus()
  }, [phase, item])

  if (!item) return null
  const asking = phase === 'question'
  const showCue = state.hint || state.firstLetterCue
  const cueEnding = state.hint ? item.ending : ''
  const left = showCue ? hintLeft(text, item.first_letter, cueEnding) : null

  function submit(event: FormEvent) {
    event.preventDefault()
    if (asking) practice.send(false)
    else practice.next()
  }

  function hint() {
    practice.hint()
    input.current?.focus()
  }

  function onKeyDown(event: KeyboardEvent) {
    // Keys that confirm an input-method candidate. Safari only marks them with 229.
    if (event.nativeEvent.isComposing || event.keyCode === 229) return
    const key = event.key
    if (key === 'Enter' && event.repeat) {
      // Holding Enter must not run past the result.
      event.preventDefault()
    } else if (key === 'Enter' && event.shiftKey) {
      event.preventDefault()
      if (asking) practice.send(true)
    } else if (event.target !== input.current) {
      return
    } else if (key === '/' && asking) {
      event.preventDefault()
      hint()
    } else if (key === ' ' && reveal) {
      event.preventDefault()
      audio.replay()
    }
  }

  return (
    <form className="card" onSubmit={submit} onKeyDown={onKeyDown}>
      <div className="card-top">
        <p role="status">
          <Status state={state} />
        </p>
        <p>
          {t('practice.reviews_due', { count: state.summary.reviews_due })},{' '}
          {t('practice.new_left', { count: state.summary.new_left })}
        </p>
      </div>

      <p className="sentence">
        {item.before}
        <Blank
          ref={input}
          state={blankState(state)}
          answer={reveal?.answer ?? ''}
          hint={left}
          value={text}
          aria-label={t('practice.blank')}
          aria-describedby="sentence clue message"
          aria-invalid={asking && (state.nearMiss !== null || state.failure === 'empty_answer')}
          readOnly={locked || phase === 'correct' || phase === 'skipped'}
          onChange={(event) => practice.type(event.target.value)}
        />
        {item.after}
      </p>
      <span id="sentence" hidden>
        {item.before} {t('practice.blank_spoken')} {item.after}
      </span>

      <p className="clue" id="clue">
        <span className="pos">{item.pos}</span> {item.definition}
        <span aria-live="polite" aria-atomic="true">
          {showCue && (
            // In sight only when the blank cannot show it. Screen readers always get it.
            <span className={left === null ? 'hint' : 'hint visually-hidden'}>
              <Trans
                i18nKey={cueEnding ? 'practice.hint_text' : 'practice.hint_start'}
                values={{ start: item.first_letter, end: cueEnding }}
                components={{ l: <b /> }}
              />
            </span>
          )}
        </span>
      </p>

      <div className="message" id="message" role="alert">
        <Message state={state} />
      </div>

      {reveal && (
        <p className="after">
          {state.typed !== null && phase === 'wrong' && (
            <span>
              <Trans
                i18nKey="practice.you_typed"
                values={{ typed: state.typed }}
                components={{ w: <b className="error" /> }}
              />
            </span>
          )}
          <Credit credit={reveal.credit} />
          {audio.failed && <span>{t('practice.audio_failed')}</span>}
        </p>
      )}

      <div className="actions">
        {asking && (
          <>
            <button type="button" onClick={hint} disabled={state.hint || locked}>
              {t('practice.hint')} <kbd>{t('keys.slash')}</kbd>
            </button>
            <button type="button" onClick={() => practice.send(true)} disabled={locked}>
              {t('practice.give_up')} <kbd>{t('keys.shift_enter')}</kbd>
            </button>
          </>
        )}
        {reveal?.audio_url && !audio.failed && (
          <button
            type="button"
            onClick={() => {
              audio.replay()
              input.current?.focus()
            }}
          >
            {t('practice.play')} <kbd>{t('keys.space')}</kbd>
          </button>
        )}
        {phase === 'wrong' && <p>{t('practice.retype')}</p>}
        <button
          type="submit"
          className="primary"
          aria-disabled={!asking && !canContinue(state)}
        >
          {asking
            ? t(state.failure && locked ? 'practice.send_again' : 'practice.check')
            : t('practice.next')}{' '}
          <kbd>{t('keys.enter')}</kbd>
        </button>
      </div>
    </form>
  )
}

function blankState({ phase, typed }: State) {
  if (phase === 'wrong') return typed === null ? 'gave_up' : 'wrong'
  return phase === 'correct' ? 'correct' : 'question'
}

/** The line above the sentence. Screen readers hear it when it changes. */
function Status({ state: { phase, current, reveal, typed } }: { state: State }) {
  const { t } = useTranslation()
  if (phase === 'skipped') return null
  if (!reveal) return t(current?.is_new ? 'practice.new' : 'practice.review')
  if (phase === 'correct') {
    const { unit, count } = dueIn(new Date(reveal.due_at))
    return (
      <>
        <b>{t('practice.correct')}</b> {t(`due.${unit}`, { count })}
      </>
    )
  }
  return (
    <>
      <b className="error">{t(typed === null ? 'practice.gave_up' : 'practice.wrong')}</b>{' '}
      <span className="visually-hidden">
        {t('practice.answer_is', { answer: reveal.answer })}
      </span>{' '}
      {reveal.repeat && t('due.session')}
    </>
  )
}

/** What needs the user's attention, under the clue. */
function Message({ state }: { state: State }) {
  const { t } = useTranslation()
  const { phase, failure, nearMiss, reveal, text } = state
  if (phase === 'wrong' && reveal) {
    // The faint answer is hidden once the typed text leaves it.
    const strayed = !reveal.answer.toLowerCase().startsWith(text.toLowerCase())
    return strayed && !canContinue(state)
      ? t('practice.answer_is', { answer: reveal.answer })
      : null
  }
  if (failure) {
    return (
      <>
        {t(`errors.${failure}`)} {state.pending && t('practice.answer_kept')}
      </>
    )
  }
  return phase === 'question' && nearMiss ? t(`near_miss.${nearMiss}`) : null
}

function Credit({
  credit: { author, licence, url },
}: {
  credit: NonNullable<State['reveal']>['credit']
}) {
  const { t } = useTranslation()
  const text = t('practice.credit', { author, licence })
  if (!url) return <span>{text}</span>
  return (
    <a href={url} target="_blank" rel="noreferrer">
      {text}
    </a>
  )
}
