import { describe, expect, test } from 'vitest'
import { errorCodeValues, nearMissReasonValues } from '../api/schema.ts'
import i18n from './index.ts'

describe('the message catalogue', () => {
  test.each(errorCodeValues)('has a message for the error %s', (code) => {
    expect(i18n.exists(`errors.${code}`)).toBe(true)
  })

  test('has all near-miss messages', () => {
    expect(nearMissReasonValues.map((r) => i18n.t(`near_miss.${r}`))).toEqual([
      'Right word, different form',
      'Almost. Check the spelling',
      'That fits too. Try another word.',
    ])
  })
})
