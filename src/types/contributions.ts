// Mirrors the Rust `github::ContributionCalendar` (camelCase).

export interface ContributionDay {
  date: string
  count: number
  /** 0–4, matching GitHub's 5 color buckets. */
  level: number
  /** 0 = Sunday … 6 = Saturday. */
  weekday: number
}

export interface ContributionWeek {
  days: ContributionDay[]
}

export interface ContributionCalendar {
  totalContributions: number
  weeks: ContributionWeek[]
}
