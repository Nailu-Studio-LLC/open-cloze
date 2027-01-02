import type { ComponentProps } from 'react'

interface Props extends ComponentProps<'input'> {
  value: string
  state: 'question' | 'correct' | 'wrong' | 'gave_up'
  /** Shown faintly in the blank, to type over. */
  answer: string
  /** What is left of the hint, to type over. */
  hint: string | null
}

/**
 * The gap in the sentence. Its width never depends on the answer before grading.
 * One input stays in place for the whole card, so that focus never moves.
 */
export function Blank({ state, answer, hint, value, ...input }: Props) {
  const followsAnswer = answer.toLowerCase().startsWith(value.toLowerCase())
  return (
    <span className="blank" data-state={state}>
      {/* Behind the input, and as wide as the word once it is correct. */}
      <span className="blank-word" aria-hidden="true">
        <span className="blank-typed">{value}</span>
        {(state === 'wrong' || state === 'gave_up') &&
          followsAnswer &&
          answer.slice(value.length)}
        {/* Keeps the blank as wide as the word while it is typed. */}
        {state === 'gave_up' && <span className="blank-size">{answer}</span>}
      </span>
      {/* A layer of its own, so that the hint never widens the blank. */}
      {hint !== null && (
        <span className="blank-hint" aria-hidden="true">
          <span className="blank-typed">{value}</span>
          <span className="blank-left">{hint}</span>
        </span>
      )}
      <input
        {...input}
        type="text"
        value={value}
        autoComplete="off"
        autoCapitalize="none"
        autoCorrect="off"
        spellCheck={false}
      />
    </span>
  )
}
