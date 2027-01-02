import { describe, expect, test } from 'vitest'
import {
  canContinue,
  held,
  initial,
  missed,
  needsCards,
  reduce,
  words,
  type Action,
  type AttemptResponse,
  type PracticeItem,
  type State,
} from './session.ts'

const item = (word_id: string, is_new = true): PracticeItem => ({
  word_id,
  sentence_id: `${word_id}-1`,
  before: 'A ',
  after: '.',
  first_letter: word_id.charAt(0),
  ending: word_id.slice(-1),
  pos: 'noun',
  definition: 'something',
  is_new,
})

const reply = (
  word_id: string,
  outcome: 'correct' | 'wrong',
  repeat: PracticeItem | null = { ...item(word_id, false), sentence_id: 'two' },
): AttemptResponse => ({
  outcome,
  answer: word_id,
  sentence: `A ${word_id}.`,
  audio_url: null,
  credit: { author: 'a', url: '', licence: 'l' },
  due_at: '2027-01-02T00:00:00Z',
  repeat: outcome === 'wrong' && repeat ? { after: 5, item: repeat } : null,
})

const run = (state: State, ...actions: Action[]) => actions.reduce(reduce, state)

/** A session that has just received these cards. */
const start = (...items: PracticeItem[]) =>
  run(initial, {
    type: 'loaded',
    items,
    summary: {
      reviews_due: items.filter((i) => !i.is_new).length,
      new_left: items.filter((i) => i.is_new).length,
    },
  })

const send: Action = { type: 'send', gaveUp: false, reviewId: 'r1' }

/** Answers the current card, then moves on. */
function answer(state: State, outcome: 'correct' | 'wrong') {
  const word = state.current!.word_id
  const revealed = run(state, { type: 'type', text: word }, send, {
    type: 'replied',
    reply: reply(word, outcome),
  })
  return run(revealed, { type: 'type', text: word }, { type: 'next' })
}

describe('order', () => {
  test('shows the first card', () => {
    const state = start(item('a'), item('b'))
    expect(state.phase).toBe('question')
    expect(state.current?.word_id).toBe('a')
  })

  test('a failed word returns after five other cards, with its new sentence', () => {
    let state = start(...'abcdefgh'.split('').map((w) => item(w)))
    state = answer(state, 'wrong')
    const seen = []
    for (let i = 0; i < 6; i++) {
      seen.push(state.current!.word_id)
      if (i < 5) state = answer(state, 'correct')
    }
    expect(seen).toEqual(['b', 'c', 'd', 'e', 'f', 'a'])
    expect(state.current?.sentence_id).toBe('two')
  })

  test('a failed word returns early when nothing else is left', () => {
    let state = answer(start(item('a'), item('b')), 'wrong')
    state = answer(state, 'correct')
    // More cards could still arrive, so it waits for the server first.
    expect(state.phase).toBe('loading')
    state = run(state, { type: 'loaded', items: [] })
    expect(state.current?.word_id).toBe('a')
    expect(state.phase).toBe('question')
  })

  test('asks the server once more before it is done', () => {
    let state = run(start(item('a')), { type: 'loaded', items: [] })
    state = answer(state, 'correct')
    expect(state.phase).toBe('loading')
    expect(needsCards(state)).toBe(true)
    expect(run(state, { type: 'loaded', items: [] }).phase).toBe('done')
    expect(run(state, { type: 'loaded', items: [item('z')] }).current?.word_id).toBe('z')
  })
})

describe('loading', () => {
  test('refills before the queue is empty, and holds every unfinished word', () => {
    let state = start(...'abcdefg'.split('').map((w) => item(w)))
    expect(needsCards(state)).toBe(false)
    state = answer(state, 'wrong')
    expect(needsCards(state)).toBe(true)
    expect(held(state).sort()).toEqual('abcdefg'.split(''))
  })

  test('ignores words it already holds', () => {
    const state = run(start(item('a'), item('b')), {
      type: 'loaded',
      items: [item('b'), item('c')],
    })
    expect(state.queue.map((i) => i.word_id)).toEqual(['b', 'c'])
  })

  test('a failed refill is silent until no cards are left', () => {
    let state = run(start(item('a'), item('b')), { type: 'load_failed', code: 'network' })
    expect(state.phase).toBe('question')
    expect(needsCards(state)).toBe(false)
    state = answer(state, 'correct')
    expect(needsCards(state)).toBe(true)
    state = answer(state, 'correct')
    state = run(state, { type: 'load_failed', code: 'network' })
    expect(state.phase).toBe('load_failed')
    expect(run(state, { type: 'reload' }).phase).toBe('loading')
  })

  test('ten more words start a finished session again', () => {
    let state = run(initial, { type: 'loaded', items: [] })
    expect(state.phase).toBe('done')
    state = run(state, { type: 'more', summary: { reviews_due: 0, new_left: 10 } })
    expect(state.phase).toBe('loading')
    expect(needsCards(state)).toBe(true)
  })
})

describe('answers', () => {
  test('a near miss keeps the text and allows one more try', () => {
    const state = run(start(item('abcde')), { type: 'type', text: 'abcd' }, send, {
      type: 'replied',
      reply: { outcome: 'near_miss', reason: 'typo' },
    })
    expect(state).toMatchObject({
      phase: 'question',
      text: 'abcd',
      nearMiss: 'typo',
      secondTry: true,
      firstLetterCue: false,
      pending: null,
    })
  })

  test('an alternative near miss clears the text and reveals the first letter without marking hint used', () => {
    const afterNearMiss = run(start(item('obtain')), { type: 'type', text: 'get' }, send, {
      type: 'replied',
      reply: { outcome: 'near_miss', reason: 'alternative' },
    })
    expect(afterNearMiss).toMatchObject({
      phase: 'question',
      text: '',
      nearMiss: 'alternative',
      secondTry: true,
      firstLetterCue: true,
      hint: false,
      pending: null,
    })

    const retried = run(afterNearMiss, { type: 'type', text: 'obtain' }, send)
    expect(retried.pending).toMatchObject({
      answer: 'obtain',
      second_try: true,
      hint_used: false,
    })
  })

  test('after an alternative near miss, hint upgrades to hint_used and network failure keeps the retry', () => {
    const afterNearMiss = run(start(item('obtain')), { type: 'type', text: 'get' }, send, {
      type: 'replied',
      reply: { outcome: 'near_miss', reason: 'alternative' },
    })

    // Pressing / upgrades firstLetterCue to a full hint (hint_used: true).
    const hinted = run(afterNearMiss, { type: 'hint' }, { type: 'type', text: 'obtain' }, send)
    expect(hinted.hint).toBe(true)
    expect(hinted.pending).toMatchObject({
      answer: 'obtain',
      second_try: true,
      hint_used: true,
    })

    // A network failure on the unhinted retry keeps text, firstLetterCue, and pending unchanged.
    const sent = run(afterNearMiss, { type: 'type', text: 'obtain' }, send)
    const failed = run(sent, { type: 'send_failed', code: 'network' })
    expect(failed).toMatchObject({
      phase: 'question',
      text: 'obtain',
      firstLetterCue: true,
      hint: false,
      failure: 'network',
      pending: sent.pending,
    })
    expect(failed.pending).toMatchObject({ second_try: true, hint_used: false })
    const resent = run(failed, { type: 'send', gaveUp: false, reviewId: 'r2' })
    expect(resent.pending).toEqual(sent.pending)
  })

  test('a retry after a network failure sends the same attempt', () => {
    const sent = run(start(item('a')), { type: 'type', text: 'a' }, { type: 'hint' }, send)
    const failed = run(
      sent,
      { type: 'send_failed', code: 'network' },
      // Nothing may change what was sent.
      { type: 'type', text: 'other' },
      { type: 'hint' },
    )
    expect(failed).toMatchObject({ phase: 'question', text: 'a', failure: 'network' })
    const again = run(failed, { type: 'send', gaveUp: true, reviewId: 'r2' })
    expect(again.pending).toEqual(sent.pending)
    expect(again.pending).toMatchObject({ review_id: 'r1', answer: 'a', gave_up: false })
    expect(again.sending).toBe(true)
  })

  test('giving up sends no answer', () => {
    const state = run(start(item('a')), { type: 'type', text: 'x' }, {
      type: 'send',
      gaveUp: true,
      reviewId: 'r1',
    })
    expect(state.pending).toMatchObject({ answer: null, gave_up: true })
  })

  test('a blank answer is not sent', () => {
    const state = run(start(item('a')), { type: 'type', text: '  ' }, send)
    expect(state.sending).toBe(false)
    expect(state.failure).toBe('empty_answer')
  })

  test('a second send while one is under way does nothing', () => {
    const state = run(start(item('a')), { type: 'type', text: 'a' }, send)
    expect(run(state, send)).toBe(state)
  })

  test('a wrong answer must be typed once before the next card', () => {
    const state = run(start(item('Abc'), item('b')), { type: 'type', text: 'x' }, send, {
      type: 'replied',
      reply: reply('Abc', 'wrong'),
    })
    expect(state).toMatchObject({ phase: 'wrong', text: '', typed: 'x' })
    expect(canContinue(state)).toBe(false)
    expect(run(state, { type: 'next' })).toBe(state)
    const typed = run(state, { type: 'type', text: ' abC ' })
    expect(canContinue(typed)).toBe(true)
    expect(run(typed, { type: 'next' }).current?.word_id).toBe('b')
  })

  test.each(['card_not_due', 'unknown_card'] as const)('%s skips the card', (code) => {
    const state = run(start(item('a'), item('b')), { type: 'type', text: 'a' }, send, {
      type: 'send_failed',
      code,
    })
    expect(state.phase).toBe('skipped')
    expect(words(state)).toEqual([])
    expect(run(state, { type: 'next' }).current?.word_id).toBe('b')
  })
})

describe('the session list', () => {
  test('counts missed words without naming them', () => {
    let state = start(item('a'), item('b'), item('c'))
    state = answer(state, 'correct')
    state = answer(state, 'wrong')
    expect(words(state)).toEqual(['a'])
    expect(missed(state)).toBe(1)
  })

  test('hides a word that is being asked again', () => {
    let state = answer(start(item('a')), 'correct')
    state = run(state, { type: 'loaded', items: [item('a', false)] })
    expect(state.current?.word_id).toBe('a')
    expect(words(state)).toEqual([])
  })

  test('a missed word that cannot return is not counted', () => {
    const state = run(start(item('a')), { type: 'type', text: 'x' }, send, {
      type: 'replied',
      reply: reply('a', 'wrong', null),
    })
    expect(missed(state)).toBe(0)
  })
})

test('keeps the counts up to date', () => {
  let state = start(item('a', false), item('b'), item('c'))
  expect(state.summary).toEqual({ reviews_due: 1, new_left: 2 })
  state = answer(state, 'correct')
  expect(state.summary).toEqual({ reviews_due: 0, new_left: 2 })
  state = answer(state, 'wrong')
  expect(state.summary).toEqual({ reviews_due: 1, new_left: 1 })
})
