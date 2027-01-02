import type { ComponentProps } from 'react'

interface Props extends ComponentProps<'input'> {
  value: string
  state: 'question' | 'correct' | 'wrong'
  /** Shown faintly in the blank, to type over. */
  answer: string
}

/**
 * The gap in the sentence. Its width never depends on the answer before grading.
 * One input stays in place for the whole card, so that focus never moves.
 */
export function Blank({ state, answer, value, ...input }: Props) {
  const followsAnswer = answer.toLowerCase().startsWith(value.toLowerCase())
  return (
    <span className="blank" data-state={state}>
      {/* Behind the input, and as wide as the word once it is correct. */}
      <span className="blank-word" aria-hidden="true">
        <span className="blank-typed">{value}</span>
        {state === 'wrong' && followsAnswer && answer.slice(value.length)}
      </span>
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
