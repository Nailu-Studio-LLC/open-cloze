// Hand-written sample cards. Each one is here to exercise a screen layout or state.
//
// How to reach each state (grading is in handlers.ts):
//   correct       any card: type its `answer` below
//   typo          "subtle" card: type `subtel`
//   alternative   "obtain" card: type `get`
//   other form    "criteria" card: type `criterion`
//   wrong         a second near miss, anything else, or giving up
//   failed audio  "diminish" card: answer it, right or wrong, then play
//   no audio      "ambiguous" card: answer it, right or wrong
//   new sentence  "subtle" card: fail it, and it comes back with its second sentence
export interface MockSentence {
  sentence_id: string
  before: string
  answer: string
  after: string
  /** A `/audio` path the mock serves, `missing.mp3` to fail, or `null`. */
  audio_url: string | null
}

export interface MockCard {
  word_id: string
  pos: string
  definition: string
  /** `true` if the card starts as a due review, not a new word. */
  review: boolean
  sentences: [MockSentence, ...MockSentence[]]
}

type Parts = [before: string, answer: string, after: string]

function card(
  word_id: string,
  pos: string,
  definition: string,
  parts: Parts,
  extra: {
    review?: boolean
    audio_url?: string | null
    /** A second sentence. */
    another?: Parts
  } = {},
): MockCard {
  const { review = false, audio_url = `/audio/${word_id}.mp3`, another } = extra
  const sentence = (
    sentence_id: string,
    [before, answer, after]: Parts,
  ): MockSentence => ({ sentence_id, before, answer, after, audio_url })
  return {
    word_id,
    pos,
    definition,
    review,
    sentences: [
      sentence(`${word_id}-mock`, parts),
      ...(another ? [sentence(`${word_id}-mock-2`, another)] : []),
    ],
  }
}

export const cards: MockCard[] = [
  card(
    'subtle',
    'adj.',
    'not obvious; hard to notice',
    ['Tom kept dropping ', 'subtle', ' hints about what he wanted.'],
    {
      review: true,
      another: ['There is a ', 'subtle', ' difference between the two words.'],
    },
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
