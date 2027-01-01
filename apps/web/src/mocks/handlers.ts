// A fake API that keeps its state in memory until the page reloads.
// It grades simply: the exact word, the two near misses below, or wrong.
import { HttpResponse } from 'msw'
import { http } from 'msw/http'
import type { components } from '../api/schema.ts'
import { cards, type MockCard } from './cards.ts'

type Schemas = components['schemas']

const MINUTE = 60_000
const DAY = 24 * 60 * MINUTE

// The only answers that get a second try, by word id.
const NEAR_MISSES: Record<
  string,
  { answer: string; reason: Schemas['NearMissReason'] }
> = {
  subtle: { answer: 'subtel', reason: 'typo' },
  criterion: { answer: 'criterion', reason: 'other_form' },
}

const STATUS: Record<Schemas['ErrorCode'], number> = {
  invalid_request: 400,
  empty_answer: 400,
  bad_origin: 403,
  bad_host: 403,
  not_found: 404,
  card_not_due: 409,
  unknown_card: 422,
  invalid_settings: 422,
  internal: 500,
}

function initialState() {
  return {
    progress: new Map<string, 'new' | 'due' | 'done'>(
      cards.map((c) => [c.word_id, c.review ? 'due' : 'new']),
    ),
    replies: new Map<string, Schemas['AttemptResponse']>(),
    settings: {
      new_per_day: 10,
      time_zone: 'UTC',
      language: 'en',
    } satisfies Schemas['Settings'],
    introduced: 0,
    extraNew: 0,
  }
}

let state = initialState()

export function resetMocks() {
  state = initialState()
}

const fail = (code: Schemas['ErrorCode']) =>
  HttpResponse.json<Schemas['ErrorBody']>(
    { error: { code } },
    { status: STATUS[code] },
  )

const withProgress = (progress: 'new' | 'due') =>
  cards.filter((c) => state.progress.get(c.word_id) === progress)

function summary(): Schemas['Summary'] {
  const allowed =
    state.settings.new_per_day + state.extraNew - state.introduced
  return {
    reviews_due: withProgress('due').length,
    new_left: Math.max(0, Math.min(allowed, withProgress('new').length)),
  }
}

function queue(exclude: string[]): Schemas['Queue'] {
  const wanted = (c: MockCard) => !exclude.includes(c.word_id)
  const unseen = withProgress('new')
  // Excluded new words still use up the allowance: the client holds them.
  const held = unseen.filter((c) => !wanted(c)).length
  const fresh = unseen
    .filter(wanted)
    .slice(0, Math.max(0, summary().new_left - held))

  const items = [...withProgress('due').filter(wanted), ...fresh]
    .slice(0, 20)
    .map((c) => ({
      word_id: c.word_id,
      sentence_id: c.sentence_id,
      before: c.before,
      after: c.after,
      first_letter: c.answer.charAt(0),
      pos: c.pos,
      definition: c.definition,
      is_new: state.progress.get(c.word_id) === 'new',
    }))
  return { items }
}

const normalise = (text: string) =>
  text.trim().toLowerCase().replace(/[’‘`]/g, "'")

function attempt(body: Schemas['AttemptRequest']) {
  const found = cards.find(
    (c) => c.word_id === body.word_id && c.sentence_id === body.sentence_id,
  )
  if (!found) return fail('unknown_card')

  const answer = normalise(body.answer ?? '')
  if (!body.gave_up && answer === '') return fail('empty_answer')

  const earlier = state.replies.get(body.review_id)
  if (earlier) return HttpResponse.json(earlier)

  const progress = state.progress.get(found.word_id)
  if (progress === 'done') return fail('card_not_due')

  const correct = !body.gave_up && answer === normalise(found.answer)
  const near = NEAR_MISSES[found.word_id]
  if (!body.gave_up && !body.second_try && answer === near?.answer) {
    return HttpResponse.json<Schemas['AttemptResponse']>({
      outcome: 'near_miss',
      reason: near.reason,
    })
  }

  if (progress === 'new') state.introduced += 1
  state.progress.set(found.word_id, correct ? 'done' : 'due')

  // Rough stand-ins for the real schedule.
  const wait = !correct ? 0 : body.hint_used ? 14 * 60 * MINUTE : 5 * DAY
  const reply: Schemas['AttemptResponse'] = {
    outcome: correct ? 'correct' : 'wrong',
    answer: found.answer,
    sentence: found.before + found.answer + found.after,
    audio_url: found.audio_url,
    credit: {
      author: 'Sample author',
      url: 'https://example.com/sentence',
      licence: 'CC BY 2.0 FR',
    },
    due_at: new Date(Date.now() + wait).toISOString(),
    repeat_after: correct ? null : 5,
  }
  state.replies.set(body.review_id, reply)
  return HttpResponse.json(reply)
}

function isTimeZone(timeZone: string) {
  try {
    new Intl.DateTimeFormat('en', { timeZone })
    return true
  } catch {
    return false
  }
}

function patchSettings(patch: Schemas['SettingsPatch']) {
  const next = {
    new_per_day: patch.new_per_day ?? state.settings.new_per_day,
    time_zone: patch.time_zone ?? state.settings.time_zone,
    language: patch.language ?? state.settings.language,
  }
  const valid =
    Number.isInteger(next.new_per_day) &&
    next.new_per_day >= 0 &&
    next.new_per_day <= 100 &&
    isTimeZone(next.time_zone) &&
    next.language === 'en'
  if (!valid) return fail('invalid_settings')
  state.settings = next
  return HttpResponse.json(next)
}

/** A short beep as a WAV file, so that sample cards have something to play. */
function beep() {
  const rate = 8000
  const samples = rate / 4
  const view = new DataView(new ArrayBuffer(44 + samples))
  const text = (at: number, value: string) =>
    [...value].forEach((ch, i) => view.setUint8(at + i, ch.charCodeAt(0)))
  text(0, 'RIFF')
  view.setUint32(4, 36 + samples, true)
  text(8, 'WAVEfmt ')
  view.setUint32(16, 16, true) // Format chunk size.
  view.setUint16(20, 1, true) // PCM.
  view.setUint16(22, 1, true) // Mono.
  view.setUint32(24, rate, true)
  view.setUint32(28, rate, true) // Bytes a second.
  view.setUint16(32, 1, true) // Bytes a sample.
  view.setUint16(34, 8, true) // Bits a sample.
  text(36, 'data')
  view.setUint32(40, samples, true)
  for (let i = 0; i < samples; i++) {
    const wave = Math.sin((2 * Math.PI * 440 * i) / rate)
    view.setUint8(44 + i, 128 + Math.round(40 * wave))
  }
  return view.buffer
}

export const handlers = [
  http.get('*/api/me', () =>
    HttpResponse.json<Schemas['Me']>({ mode: 'local', email: null }),
  ),
  http.get('*/api/practice/summary', () => HttpResponse.json(summary())),
  http.get('*/api/practice/queue', ({ request }) => {
    const exclude = new URL(request.url).searchParams.get('exclude')
    return HttpResponse.json(queue(exclude?.split(',') ?? []))
  }),
  http.post('*/api/practice/attempts', async ({ request }) =>
    attempt((await request.json()) as Schemas['AttemptRequest']),
  ),
  http.post('*/api/practice/more-new', () => {
    // All 10 are available even if the daily limit was lowered below what is
    // used up.
    const used = state.introduced - state.settings.new_per_day
    state.extraNew = Math.max(state.extraNew, used) + 10
    return HttpResponse.json(summary())
  }),
  http.get('*/api/settings', () => HttpResponse.json(state.settings)),
  http.patch('*/api/settings', async ({ request }) =>
    patchSettings((await request.json()) as Schemas['SettingsPatch']),
  ),
  http.get('*/audio/:file', ({ params }) =>
    params.file === 'missing.mp3'
      ? new HttpResponse(null, { status: 404 })
      : new HttpResponse(beep(), { headers: { 'Content-Type': 'audio/wav' } }),
  ),
]
