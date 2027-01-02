import { setupServer } from 'msw/node'
import { afterAll, afterEach, beforeAll, describe, expect, test } from 'vitest'
import { api } from '../api/client.ts'
import type { components } from '../api/schema.ts'
import { cards, type MockSentence } from './cards.ts'
import { handlers, resetMocks } from './handlers.ts'

type Attempt = components['schemas']['AttemptRequest']

const server = setupServer(...handlers)
beforeAll(() => server.listen({ onUnhandledFrame: 'error' }))
afterEach(() => resetMocks())
afterAll(() => server.close())

const queueItems = async (exclude?: string) =>
  (await api.GET('/api/practice/queue', { params: { query: { exclude } } }))
    .data!.items

const summary = async () => (await api.GET('/api/practice/summary')).data!

const attempt = (wordId: string, fields: Partial<Attempt> = {}) => {
  const card = cards.find((c) => c.word_id === wordId)!
  const [sentence] = card.sentences
  return api.POST('/api/practice/attempts', {
    body: {
      review_id: crypto.randomUUID(),
      word_id: card.word_id,
      sentence_id: sentence.sentence_id,
      answer: sentence.answer,
      gave_up: false,
      hint_used: false,
      second_try: false,
      ...fields,
    },
  })
}

test('a typo gets one retry, then the word is failed', async () => {
  const { data: queue } = await api.GET('/api/practice/queue')
  const card = queue!.items.find((c) => c.word_id === 'subtle')!
  const send = (second_try: boolean) =>
    api.POST('/api/practice/attempts', {
      body: {
        review_id: crypto.randomUUID(),
        word_id: card.word_id,
        sentence_id: card.sentence_id,
        answer: 'subtel',
        gave_up: false,
        hint_used: false,
        second_try,
      },
    })
  expect((await send(false)).data).toEqual({
    outcome: 'near_miss',
    reason: 'typo',
  })
  expect((await send(true)).data).toMatchObject({
    outcome: 'wrong',
    answer: 'subtle',
    repeat: { after: 5 },
  })
})

test('another form of the word gets one retry, then it is failed', async () => {
  const first = await attempt('criterion', { answer: 'criterion' })
  expect(first.data).toEqual({ outcome: 'near_miss', reason: 'other_form' })
  const second = await attempt('criterion', {
    answer: 'criterion',
    second_try: true,
  })
  expect(second.data).toMatchObject({
    outcome: 'wrong',
    answer: 'criteria',
    repeat: { after: 5 },
  })
})

test('an alternative word gets one retry, then it is failed', async () => {
  const first = await attempt('obtain', { answer: 'get' })
  expect(first.data).toEqual({ outcome: 'near_miss', reason: 'alternative' })
  const second = await attempt('obtain', {
    answer: 'get',
    second_try: true,
  })
  expect(second.data).toMatchObject({
    outcome: 'wrong',
    answer: 'Obtain',
    repeat: { after: 5 },
  })
})

describe('the sample cards', () => {
  const sentences = cards.flatMap((c) => c.sentences)
  const full = (s: MockSentence) => s.before + s.answer + s.after

  test('cover the layouts the screens must handle', () => {
    expect(cards).toHaveLength(12)
    expect(sentences.some((s) => s.before === '')).toBe(true)
    expect(sentences.some((s) => /^\W*$/.test(s.after))).toBe(true)
    expect(sentences.some((s) => full(s).split(/\s+/).length === 16)).toBe(true)
    expect(cards.some((c) => c.definition.length > 100)).toBe(true)
    expect(sentences.some((s) => s.audio_url === null)).toBe(true)
    expect(sentences.some((s) => s.audio_url === '/audio/missing.mp3')).toBe(
      true,
    )
    expect(cards.some((c) => c.sentences.length > 1)).toBe(true)
  })

  test('have unique ids and never give the answer away', () => {
    expect(new Set(cards.map((c) => c.word_id)).size).toBe(cards.length)
    const ids = sentences.map((s) => s.sentence_id)
    expect(new Set(ids).size).toBe(sentences.length)
    for (const card of cards) {
      for (const sentence of card.sentences) {
        const shown = `${sentence.before} ${sentence.after} ${card.definition}`
        expect(shown.toLowerCase()).not.toContain(sentence.answer.toLowerCase())
      }
    }
  })

  test('are served without the answer', async () => {
    for (const item of await queueItems()) {
      expect(Object.keys(item).sort()).toEqual([
        'after',
        'before',
        'definition',
        'ending',
        'first_letter',
        'is_new',
        'pos',
        'sentence_id',
        'word_id',
      ])
    }
  })
})

test('a correct answer reveals the card and removes it', async () => {
  const before = await summary()
  const { data } = await attempt('subtle', { answer: '  SUBTLE ' })
  expect(data).toMatchObject({
    outcome: 'correct',
    answer: 'subtle',
    repeat: null,
  })
  expect((await queueItems()).map((c) => c.word_id)).not.toContain('subtle')
  const after = await summary()
  expect(after.reviews_due + after.new_left).toBe(
    before.reviews_due + before.new_left - 1,
  )
})

test('giving up fails the word, which stays due', async () => {
  const { data } = await attempt('subtle', { answer: null, gave_up: true })
  expect(data).toMatchObject({ outcome: 'wrong', repeat: { after: 5 } })
  expect((await queueItems()).map((c) => c.word_id)).toContain('subtle')
})

test('a failed word comes back with another sentence', async () => {
  const wrong = { answer: 'wrong' }
  const { data: first } = await attempt('subtle', wrong)
  const queued = (await queueItems()).find((c) => c.word_id === 'subtle')
  expect(queued).toMatchObject({ sentence_id: 'subtle-mock-2', is_new: false })
  expect(first).toMatchObject({ repeat: { after: 5, item: queued } })

  // The one seen longest ago is next.
  const { data: second } = await attempt('subtle', {
    ...wrong,
    sentence_id: 'subtle-mock-2',
  })
  expect(second).toMatchObject({
    repeat: { item: { sentence_id: 'subtle-mock' } },
  })
})

test('a failed word with one sentence gets it again', async () => {
  const { data } = await attempt('obtain', { answer: 'wrong' })
  expect(data).toMatchObject({
    repeat: { after: 5, item: { sentence_id: 'obtain-mock', is_new: false } },
  })
})

test('excluded words are left out', async () => {
  const ids = (await queueItems('subtle,obtain')).map((c) => c.word_id)
  expect(ids).not.toContain('subtle')
  expect(ids).not.toContain('obtain')
})

test('the daily limit and "more new" work', async () => {
  await api.PATCH('/api/settings', { body: { new_per_day: 2 } })
  expect((await summary()).new_left).toBe(2)
  expect((await queueItems()).filter((c) => c.is_new)).toHaveLength(2)
  const { data } = await api.POST('/api/practice/more-new')
  expect(data!.new_left).toBeGreaterThan(2)
})

test('excluded new words use up the daily allowance', async () => {
  await api.PATCH('/api/settings', { body: { new_per_day: 2 } })
  const fresh = async (exclude?: string) =>
    (await queueItems(exclude)).filter((c) => c.is_new).map((c) => c.word_id)
  const [first, second] = await fresh()
  expect(await fresh(first)).toEqual([second])
  expect(await fresh(`${first},${second}`)).toEqual([])
})

test('"more new" gives 10 words after the limit is lowered', async () => {
  for (const id of ['obtain', 'criterion', 'diminish']) await attempt(id)
  await api.PATCH('/api/settings', { body: { new_per_day: 0 } })
  expect((await summary()).new_left).toBe(0)
  const unseen = cards.filter((c) => !c.review).length - 3
  const { data } = await api.POST('/api/practice/more-new')
  expect(data!.new_left).toBe(Math.min(10, unseen))
})

describe('errors use the API codes', () => {
  test('a blank answer', async () => {
    const { error, response } = await attempt('subtle', { answer: '  ' })
    expect(response.status).toBe(400)
    expect(error).toEqual({ error: { code: 'empty_answer' } })
  })

  test('a word answered twice', async () => {
    await attempt('subtle')
    const { error, response } = await attempt('subtle')
    expect(response.status).toBe(409)
    expect(error).toEqual({ error: { code: 'card_not_due' } })
  })

  test('an unknown card', async () => {
    const { error, response } = await attempt('subtle', { sentence_id: 'no' })
    expect(response.status).toBe(422)
    expect(error).toEqual({ error: { code: 'unknown_card' } })
  })

  test.each([
    { new_per_day: 101 },
    { new_per_day: -1 },
    { time_zone: 'Mars/Base' },
    { language: 'zz' },
  ])('bad settings %o', async (body) => {
    const { error, response } = await api.PATCH('/api/settings', { body })
    expect(response.status).toBe(422)
    expect(error).toEqual({ error: { code: 'invalid_settings' } })
    expect((await api.GET('/api/settings')).data).toEqual({
      new_per_day: 10,
      time_zone: 'UTC',
      language: 'en',
    })
  })
})

test('a retried request returns the same result', async () => {
  for (const answer of ['wrong', 'subtle']) {
    const review_id = crypto.randomUUID()
    const first = await attempt('subtle', { review_id, answer })
    const second = await attempt('subtle', { review_id, answer })
    expect(second.data).toEqual(first.data)
  }
})

test('sample audio plays, except the clip that is meant to fail', async () => {
  const ok = await fetch('http://localhost/audio/sample.mp3')
  expect(ok.headers.get('content-type')).toBe('audio/wav')
  expect((await fetch('http://localhost/audio/missing.mp3')).status).toBe(404)
})
