import { expect, test } from 'vitest'
import { dueIn } from './due.ts'

const now = new Date(2027, 0, 2, 20, 0)

test.each([
  ['in 20 seconds', new Date(2027, 0, 2, 20, 0, 20), { unit: 'minutes', count: 1 }],
  ['in 56 minutes', new Date(2027, 0, 2, 20, 56), { unit: 'minutes', count: 56 }],
  ['in 14 hours', new Date(2027, 0, 3, 10, 0), { unit: 'hours', count: 14 }],
  // Longer intervals end at the start of a day, so count days, not hours.
  ['at the next midnight', new Date(2027, 0, 3), { unit: 'days', count: 1 }],
  ['at midnight in 5 days', new Date(2027, 0, 7), { unit: 'days', count: 5 }],
])('%s', (_, due, expected) => {
  expect(dueIn(due, now)).toEqual(expected)
})
