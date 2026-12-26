import { createContext, useContext } from 'react'
import type { Fund, Metric, Page } from './engine'

export interface Shown {
  company: number
  month: string
  question: string
}

export interface App {
  page: Page
  fund: Fund
  metrics: Metric[]
  /** What the source panel shows. */
  shown: Shown | undefined
  show: (shown: Shown | undefined) => void
  /** Keeps a decision. Without a metric the line is not needed. */
  decide: (company: number, label: string, metric: string | null) => void
  href: (page: string) => string
  /** A small text beside the pointer. */
  tip: (at: { clientX: number; clientY: number } | undefined, text?: string) => void
  /** A file of the fund, if there is one and not only its numbers. */
  file: (company: number, name: string) => Uint8Array | undefined
}

export const Context = createContext<App>(undefined!)
export const useApp = () => useContext(Context)
