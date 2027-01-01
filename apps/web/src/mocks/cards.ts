// Hand-written sample cards. Each one is here to exercise a screen layout or state.
//
// How to reach each state (grading is in handlers.ts):
//   correct       any card: type its `answer` below
//   typo          "subtle" card: type `subtel`
//   other form    "criteria" card: type `criterion`
//   wrong         a second near miss, anything else, or giving up
//   failed audio  "diminish" card: answer it, right or wrong, then play
//   no audio      "ambiguous" card: answer it, right or wrong
export interface MockCard {
  word_id: string
  sentence_id: string
  before: string
  answer: string
  after: string
  pos: string
  definition: string
  /** `true` if the card starts as a due review, not a new word. */
  review: boolean
  /** A `/audio` path the mock serves, `missing.mp3` to fail, or `null`. */
  audio_url: string | null
}

function card(
  word_id: string,
  pos: string,
  definition: string,
  [before, answer, after]: [string, string, string],
  extra: Partial<Pick<MockCard, 'review' | 'audio_url'>> = {},
): MockCard {
  return {
    word_id,
    sentence_id: `${word_id}-mock`,
    before,
    answer,
    after,
    pos,
    definition,
    review: false,
    audio_url: `/audio/${word_id}.mp3`,
    ...extra,
  }
}

export const cards: MockCard[] = [
  card(
    'subtle',
    'adj.',
    'not obvious; hard to notice',
    ['Tom kept dropping ', 'subtle', ' hints about what he wanted.'],
    { review: true },
  ),
  // Blank at the start.
  card('obtain', 'verb', 'to get something, often with some effort', [
    '',
    'Obtain',
    ' a ticket before you get on the train.',
  ]),
  // Blank at the end.
  card(
    'variance',
    'noun',
    'how much a set of values spreads out from the average',
    ['The two results differ because of the large ', 'variance', '.'],
  ),
  // 16 words.
  card('consensus', 'noun', 'general agreement among a group', [
    'Although the committee met for several hours, it could not reach a ',
    'consensus',
    ' on the budget.',
  ]),
  // Long definition.
  card(
    'paradigm',
    'noun',
    'a widely accepted set of ideas and methods that shapes how people in a field think about a problem and study it',
    ['The study offered a new ', 'paradigm', ' for treating pain.'],
  ),
  card('hypothesis', 'noun', 'an idea that has not been proven yet', [
    'Scientists tested the ',
    'hypothesis',
    ' in three separate experiments.',
  ]),
  card('allocate', 'verb', 'to set aside a share of something for a purpose', [
    'We need to ',
    'allocate',
    ' more time to reading.',
  ]),
  // The audio fails to load.
  card(
    'diminish',
    'verb',
    'to become smaller or weaker',
    ['Her excitement began to ', 'diminish', ' as the day went on.'],
    { audio_url: '/audio/missing.mp3' },
  ),
  // No audio at all.
  card(
    'ambiguous',
    'adj.',
    'having more than one possible meaning',
    ['The instructions were so ', 'ambiguous', ' that nobody knew what to do.'],
    { audio_url: null },
  ),
  card('empirical', 'adj.', 'based on observation or experiment, not theory', [
    'There is little ',
    'empirical',
    ' evidence to support that claim.',
  ]),
  card('inhibit', 'verb', 'to slow down or prevent something', [
    'Cold temperatures ',
    'inhibit',
    ' the growth of many bacteria.',
  ]),
  card('criterion', 'plural noun', 'the standards used to judge something', [
    'Price was only one of the ',
    'criteria',
    ' we used to choose a laptop.',
  ]),
]
