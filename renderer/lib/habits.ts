/** Habits: what the Habits widget keeps. A day is "YYYY-MM-DD" in this PC's calendar. */

export interface Habit {
  id: string
  name: string
  /** The days it was done. */
  days: string[]
}

export const MAX_HABITS = 8

/** "2030-01-05" for a local date. */
export const dayKey = (date: Date) => `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`

const addDays = (date: Date, days: number) => {
  const next = new Date(date)
  next.setDate(next.getDate() + days)
  return next
}

/**
 * Days in a row up to today. Today not done yet does not break it: the streak
 * stands until the day is over, so it counts from yesterday.
 */
export const streak = (habit: Habit, today: Date): number => {
  const done = new Set(habit.days)
  let day = done.has(dayKey(today)) ? today : addDays(today, -1)
  let count = 0
  while (done.has(dayKey(day))) {
    count++
    day = addDays(day, -1)
  }
  return count
}

/** The last `n` days ending today, oldest first, each with whether it was done. */
export const lastDays = (habit: Habit, today: Date, n = 7) => {
  const done = new Set(habit.days)
  return Array.from({ length: n }, (_, i) => {
    const date = addDays(today, i - (n - 1))
    return { key: dayKey(date), date, done: done.has(dayKey(date)) }
  })
}

/** A day turned on, or off if it was on. Keeps a year of days, no more. */
export const toggleDay = (habit: Habit, key: string): Habit => {
  const has = habit.days.includes(key)
  const days = has ? habit.days.filter((d) => d !== key) : [...habit.days, key]
  return { ...habit, days: days.sort().slice(-366) }
}
