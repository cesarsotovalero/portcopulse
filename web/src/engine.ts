import init, { Files, Page } from './engine/portcopulse'

export { Files, Page }

/** A piece of a text. */
export interface Part {
  text: string
  ask: string | null
  problem: string | null
}

export type Level = 'act' | 'watch' | 'note'

export interface Alert {
  level: Level
  about: string
  parts: Part[]
}

export interface Company {
  at: number
  name: string
  folder: string
  about: string
  currency: string
  /** Nothing if no report of this company is there. */
  found: { month: string; period: 'month' | 'quarter'; alerts: Alert[] } | null
  covenant: boolean
  bought: string | null
  /** What the owner wrote about its value. */
  said: string | null
  reports: number
}

export interface Fund {
  name: string
  about: string
  currency: string
  every: 1 | 3
  month: string
  title: string
  months: string[]
  companies: Company[]
  problems: string[]
}

export interface Answer {
  question: string
  amount: number
  text: string
  short: string
  good: boolean | null
  error?: string
}

export interface Source {
  pack: number
  file: string
  sheet: number
  place: string
  at: [number, number]
  label: string
  shown: number
  sign: number
  link: string | null
}

export interface Explained {
  text: string
  how: string
  pieces: { what: string; text: string; sources: Source[] }[]
}

export interface Sheet {
  name: string
  /** Width and height of a page of a PDF file. */
  paper: [number, number] | null
  rows: { place: number; cells: { left: number; right: number; text: string; number: boolean }[] }[]
}

export type How = 'words' | 'sums' | 'memory' | 'open' | 'unused'

export interface Line {
  line: string
  label: string
  sheet: number
  sheetName: string | null
  metric: string | null
  how: How
  guess: string | null
  shown: number | null
  at: [number, number] | null
}

export interface Question {
  company: number
  line: string
  label: string
  guesses: string[]
  why: string | null
  pack: number
  file: string
  sheet: number
  reports: number
  at: [number, number] | null
  shown: number | null
}

export interface Metric {
  key: string
  name: string
}

export const start = () => init()

/** The small questions of a page are asked together. */
export const answers = (page: Page, company: number, month: string, questions: string[]): Answer[] =>
  JSON.parse(page.answers(company, month, JSON.stringify(questions)))

export const total = (page: Page, month: string, question: string): { amount: number; text: string } | undefined => {
  const found = page.total(month, question)
  return found && JSON.parse(found)
}

/** "2026-11" and some months more or less. */
export function plus(month: string, months: number): string {
  const [year, number] = month.split('-').map(Number) as [number, number]
  const at = year * 12 + number - 1 + months
  return `${Math.floor(at / 12)}-${String((at % 12) + 1).padStart(2, '0')}`
}

const NAMES = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']
export const short = (month: string) => `${NAMES[Number(month.slice(5)) - 1]} ${month.slice(2, 4)}`

export const grouped = (number: number) =>
  number.toLocaleString('en-US', { maximumFractionDigits: 2 }).replace('-', '−')

export function save(name: string, data: BlobPart, type = 'text/plain') {
  const link = document.createElement('a')
  link.href = URL.createObjectURL(new Blob([data], { type }))
  link.download = name
  link.click()
  setTimeout(() => URL.revokeObjectURL(link.href), 10_000)
}
