/** The Calculator widget's sums: the four-function kind, no expression parsing. */
export type CalcOp = '+' | '−' | '×' | '÷'

export interface CalcState {
  display: string
  /** The left side of a sum in progress. */
  stored: number | null
  op: CalcOp | null
  /** The next digit starts a new number rather than extending this one. */
  fresh: boolean
}

export const CALC_START: CalcState = { display: '0', stored: null, op: null, fresh: true }

const MAX_DIGITS = 10

/** Ten significant digits, which hides 0.1 + 0.2 and keeps it on the display. */
const format = (value: number) => {
  if (!Number.isFinite(value)) return 'Error'
  const text = String(Number(value.toPrecision(MAX_DIGITS)))
  return text.length > MAX_DIGITS + 2 ? value.toExponential(4) : text
}

const compute = (a: number, op: CalcOp, b: number) => (op === '+' ? a + b : op === '−' ? a - b : op === '×' ? a * b : a / b)

export const pressDigit = (state: CalcState, digit: string): CalcState => {
  if (state.fresh || state.display === 'Error') return { ...state, display: digit === '.' ? '0.' : digit, fresh: false }
  if (digit === '.' && state.display.includes('.')) return state
  if (state.display.replace(/[-.]/g, '').length >= MAX_DIGITS) return state
  return { ...state, display: state.display === '0' && digit !== '.' ? digit : state.display + digit }
}

export const pressOp = (state: CalcState, op: CalcOp): CalcState => {
  if (state.display === 'Error') return CALC_START
  // A second operator straight after the first only changes its mind.
  if (state.op && state.stored !== null && !state.fresh) {
    const display = format(compute(state.stored, state.op, Number(state.display)))
    return { display, stored: display === 'Error' ? null : Number(display), op: display === 'Error' ? null : op, fresh: true }
  }
  return { ...state, stored: Number(state.display), op, fresh: true }
}

export const pressEquals = (state: CalcState): CalcState => {
  if (state.op === null || state.stored === null) return { ...state, fresh: true }
  return { display: format(compute(state.stored, state.op, Number(state.display))), stored: null, op: null, fresh: true }
}

export const pressPercent = (state: CalcState): CalcState =>
  state.display === 'Error' ? CALC_START : { ...state, display: format(Number(state.display) / 100), fresh: true }

export const pressNegate = (state: CalcState): CalcState =>
  state.display === 'Error' || state.display === '0' ? state : { ...state, display: state.display.startsWith('-') ? state.display.slice(1) : `-${state.display}` }
