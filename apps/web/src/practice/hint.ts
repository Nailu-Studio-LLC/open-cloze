/**
 * What is left of the hint after the typed text, to show behind it in the blank.
 * `null` if the text does not follow the hint, so that the blank cannot show it.
 */
export function hintLeft(text: string, start: string, ending: string): string | null {
  if (text === '') return `${start}…${ending}`
  const typed = text.toLowerCase()
  if (!typed.startsWith(start.toLowerCase())) return null
  // The server always hides a letter, so a shorter text cannot be the word.
  const complete =
    typed.length >= ending.length + 2 && typed.endsWith(ending.toLowerCase())
  return complete ? '' : `…${ending}`
}
