// One practice session, as a pure state machine. Requests are in usePractice.ts.
import type { components } from '../api/schema.ts'
import type { FailureCode } from '../api/call.ts'

type Schemas = components['schemas']
export type PracticeItem = Schemas['PracticeItem']
export type AttemptRequest = Schemas['AttemptRequest']
export type AttemptResponse = Schemas['AttemptResponse']
type Summary = Schemas['Summary']

/** Ask for more cards when this few are left, so that there is no wait. */
const REFILL_AT = 5

type Phase =
  | 'loading'
  | 'load_failed'
  | 'question'
  | 'correct'
  | 'wrong'
  /** The server refused the card, for example because another tab answered it. */
  | 'skipped'
  | 'done'

export interface State {
  phase: Phase
  current: PracticeItem | null
  queue: PracticeItem[]
  /** Failed words, and how many other cards to show before each. */
  repeats: { item: PracticeItem; wait: number }[]
  /** The server has no more cards for now. */
  exhausted: boolean
  /** Do not ask for cards again until the user does something. */
  refillFailed: boolean
  summary: Summary

  text: string
  hint: boolean
  /** Reveals the first letter after an alternative near miss, without marking a hint used. */
  firstLetterCue: boolean
  secondTry: boolean
  nearMiss: Schemas['NearMissReason'] | null
  sending: boolean
  failure: FailureCode | null
  /** The attempt that was sent. A retry must send exactly the same one. */
  pending: AttemptRequest | null
  reveal: Schemas['Reveal'] | null
  /** The graded answer. `null` after giving up. */
  typed: string | null

  /** Answered words, oldest first. */
  answered: { word_id: string; word: string; correct: boolean }[]
}

export type Action =
  | { type: 'loaded'; items: PracticeItem[]; summary?: Summary }
  | { type: 'load_failed'; code: FailureCode }
  | { type: 'reload' }
  | { type: 'type'; text: string }
  | { type: 'hint' }
  | { type: 'send'; gaveUp: boolean; reviewId: string }
  | { type: 'replied'; reply: AttemptResponse }
  | { type: 'send_failed'; code: FailureCode }
  | { type: 'next' }
  | { type: 'more'; summary: Summary }

const freshCard = {
  text: '',
  hint: false,
  firstLetterCue: false,
  secondTry: false,
  nearMiss: null,
  sending: false,
  failure: null,
  pending: null,
  reveal: null,
  typed: null,
} satisfies Partial<State>

export const initial: State = {
  phase: 'loading',
  current: null,
  queue: [],
  repeats: [],
  exhausted: false,
  refillFailed: false,
  summary: { reviews_due: 0, new_left: 0 },
  ...freshCard,
  answered: [],
}

export function reduce(state: State, action: Action): State {
  switch (action.type) {
    case 'loaded': {
      const holding = new Set(held(state))
      const items = action.items.filter((item) => !holding.has(item.word_id))
      const next = {
        ...state,
        queue: [...state.queue, ...items],
        exhausted: items.length === 0,
        refillFailed: false,
        summary: action.summary ?? state.summary,
      }
      return state.phase === 'loading' ? showNext(next) : next
    }
    case 'load_failed':
      return state.phase === 'loading'
        ? { ...state, phase: 'load_failed', failure: action.code }
        : { ...state, refillFailed: true }
    case 'reload':
      return { ...state, phase: 'loading', failure: null }
    case 'type':
      if (isLocked(state)) return state
      return { ...state, text: action.text, failure: null }
    case 'hint':
      if (state.phase !== 'question' || isLocked(state)) return state
      return { ...state, hint: true }
    case 'send':
      return send(state, action.gaveUp, action.reviewId)
    case 'replied':
      return replied(state, action.reply)
    case 'send_failed':
      if (action.code === 'card_not_due' || action.code === 'unknown_card') {
        return {
          ...state,
          ...freshCard,
          phase: 'skipped',
          failure: action.code,
        }
      }
      return { ...state, sending: false, failure: action.code }
    case 'next':
      if (!canContinue(state)) return state
      return showNext({ ...state, refillFailed: false })
    case 'more':
      return {
        ...state,
        phase: 'loading',
        exhausted: false,
        summary: action.summary,
      }
  }
}

/** Whether an attempt is on its way, or failed and has to be sent again. */
export const isLocked = (state: State) => state.pending !== null

/** The words that the server must not send again. */
export const held = (state: State) => [
  ...(state.phase === 'question' && state.current ? [state.current.word_id] : []),
  ...state.queue.map((item) => item.word_id),
  ...state.repeats.map(({ item }) => item.word_id),
]

export const needsCards = (state: State) =>
  state.phase === 'loading' ||
  (state.phase !== 'load_failed' &&
    state.phase !== 'done' &&
    state.queue.length <= REFILL_AT &&
    !state.exhausted &&
    !state.refillFailed)

/** How many words were missed and not answered correctly since. */
export const missed = (state: State) =>
  state.answered.filter((entry) => !entry.correct).length

/** Correctly answered words, newest first, without the word being asked. */
export const words = (state: State) =>
  state.answered
    .filter(
      (entry) =>
        entry.correct &&
        !(state.phase === 'question' && entry.word_id === state.current?.word_id),
    )
    // A word can start its sentence, so drop the capital.
    .map((entry) => entry.word.toLowerCase())
    .reverse()

/** Whether the next card may be shown. */
export function canContinue({ phase, text, reveal }: State) {
  if (phase === 'wrong') return normalise(text) === normalise(reveal?.answer ?? '')
  return phase === 'correct' || phase === 'skipped'
}

/** The same differences that the server ignores when it grades. */
const normalise = (text: string) =>
  text.trim().toLowerCase().replace(/[’‘`]/g, "'")

function send(state: State, gaveUp: boolean, review_id: string): State {
  if (state.phase !== 'question' || state.sending || !state.current) return state
  if (state.pending) return { ...state, sending: true, failure: null }
  if (!gaveUp && state.text.trim() === '') {
    return { ...state, failure: 'empty_answer' }
  }
  return {
    ...state,
    sending: true,
    failure: null,
    pending: {
      review_id,
      word_id: state.current.word_id,
      sentence_id: state.current.sentence_id,
      answer: gaveUp ? null : state.text,
      gave_up: gaveUp,
      hint_used: state.hint,
      second_try: state.secondTry,
    },
  }
}

function replied(state: State, reply: AttemptResponse): State {
  const { current, pending } = state
  if (!current || !pending) return state
  if (reply.outcome === 'near_miss') {
    const alternative = reply.reason === 'alternative'
    return {
      ...state,
      text: alternative ? '' : state.text,
      firstLetterCue: state.firstLetterCue || alternative,
      sending: false,
      pending: null,
      secondTry: true,
      nearMiss: reply.reason,
    }
  }

  const correct = reply.outcome === 'correct'
  const { reviews_due, new_left } = state.summary
  const others = state.answered.filter((e) => e.word_id !== current.word_id)
  const gone = !correct && !reply.repeat
  return {
    ...state,
    ...freshCard,
    phase: reply.outcome,
    text: correct ? reply.answer : '',
    typed: pending.answer ?? null,
    reveal: reply,
    repeats: reply.repeat
      ? [...state.repeats, { item: reply.repeat.item, wait: reply.repeat.after }]
      : state.repeats,
    answered: gone
      ? others
      : [...others, { word_id: current.word_id, word: reply.answer, correct }],
    // The server counts the same way: a failed word is due again at once.
    summary: {
      reviews_due: Math.max(
        0,
        reviews_due + (correct ? 0 : 1) - (current.is_new ? 0 : 1),
      ),
      new_left: Math.max(0, new_left - (current.is_new ? 1 : 0)),
    },
  }
}

/** Picks the next card: a repeat that is ready, the queue, then early repeats. */
function showNext(state: State): State {
  const ready = state.repeats.find(({ wait }) => wait <= 0)
  if (ready) return show(state, ready.item)
  if (state.queue.length > 0) return show(state, state.queue[0])
  if (!state.exhausted) {
    return { ...state, ...freshCard, phase: 'loading', current: null }
  }
  if (state.repeats.length > 0) {
    const first = state.repeats.reduce((a, b) => (b.wait < a.wait ? b : a))
    return show(state, first.item)
  }
  // Words can become due during a session, so ask once more before the end.
  return state.phase === 'loading'
    ? { ...state, ...freshCard, phase: 'done', current: null }
    : { ...state, ...freshCard, phase: 'loading', current: null, exhausted: false }
}

const show = (state: State, item: PracticeItem): State => ({
  ...state,
  ...freshCard,
  phase: 'question',
  current: item,
  queue: state.queue.filter((other) => other !== item),
  repeats: state.repeats
    .filter((repeat) => repeat.item !== item)
    .map((repeat) => ({ ...repeat, wait: repeat.wait - 1 })),
})
