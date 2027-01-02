const MINUTE = 60_000
const HOUR = 60 * MINUTE
const DAY = 24 * HOUR

const midnight = (date: Date) =>
  new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime()

/** How long until a word returns, in the unit a person would use. */
export function dueIn(due: Date, now = new Date()) {
  const wait = due.getTime() - now.getTime()
  if (wait >= DAY || (wait > 0 && due.getTime() === midnight(due))) {
    // Rounded, because a day can have 23 or 25 hours.
    const count = Math.round((midnight(due) - midnight(now)) / DAY)
    return { unit: 'days', count } as const
  }
  if (wait >= HOUR) return { unit: 'hours', count: Math.round(wait / HOUR) } as const
  return { unit: 'minutes', count: Math.max(1, Math.round(wait / MINUTE)) } as const
}
