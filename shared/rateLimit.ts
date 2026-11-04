/**
 * Quota and Rate Limit thresholds and formatting utilities.
 */

export const quotaColor = (used: number): string => {
  if (used >= 80) return '#FF453A' // Apple red
  if (used >= 50) return '#FF9F0A' // Apple amber
  return '#34C759' // Apple green
}

export const windowName = (label: string): string => {
  switch (label.toUpperCase()) {
    case 'SESSION':
      return 'Session (5h)'
    case 'WEEK':
      return 'Rolling (7d)'
    case 'MONTH':
      return 'Monthly (30d)'
    default:
      return label
  }
}

export const windowBadge = (label: string): string => {
  switch (label.toUpperCase()) {
    case 'SESSION':
      return '5h'
    case 'WEEK':
      return '7d'
    case 'MONTH':
      return '30d'
    default:
      return label
  }
}
