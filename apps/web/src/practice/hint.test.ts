import { expect, test } from 'vitest'
import { hintLeft } from './hint.ts'

test.each([
  ['', 's', 'e', 's…e'],
  ['s', 's', 'e', '…e'],
  ['su', 's', 'e', '…e'],
  // Too short to be the word, although it ends like it.
  ['se', 's', 'e', '…e'],
  ['subtle', 's', 'e', ''],
  ['x', 's', 'e', null],
  ['obt', 'O', 'n', '…n'],
  ['OBTAIN', 'o', 'n', ''],
  ['obtain', 'o', 'ned', '…ned'],
  // No ending, because it would show the whole word.
  ['', 'o', '', 'o…'],
  ['o', 'o', '', '…'],
  ['ox', 'o', '', ''],
])('%j with the hint %s…%s', (text, start, ending, expected) => {
  expect(hintLeft(text, start, ending)).toBe(expected)
})
