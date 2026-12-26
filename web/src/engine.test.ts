import { readFileSync } from 'node:fs'
import { beforeAll, expect, test } from 'vitest'
import { initSync } from './engine/portcopulse'
import { answers, Files, type Fund, Page, plus, short } from './engine'
import { inside } from './Open'
import reports from './patricia'

beforeAll(() => {
  initSync({ module: readFileSync(new URL('./engine/portcopulse_bg.wasm', import.meta.url)) })
})

test('months go over the end of a year', () => {
  expect([plus('2026-11', 2), plus('2026-01', -1), plus('2026-12', -12)]).toEqual(['2027-01', '2025-12', '2025-12'])
  expect(short('2026-05')).toBe('May 26')
})

test('a file lands in the folder of its company', () => {
  expect(inside('/My fund/tallmora/2026-11.xlsx')).toBe('tallmora/2026-11.xlsx')
  expect(inside('My fund/fund.toml')).toBe('fund.toml')
  expect(inside('2026-11.xlsx')).toBe('Company/2026-11.xlsx')
})

test('the example fund is read, and a number leads to its cells', () => {
  const page = new Page(Files.example())
  const fund: Fund = JSON.parse(page.fund())
  expect(fund.problems).toEqual([])
  expect(fund.companies).toHaveLength(8)
  const [leverage] = answers(page, 0, fund.month, ['leverage'])
  expect(leverage!.short).toBe('4.22x')
  const { pieces } = JSON.parse(page.explain(0, fund.month, 'leverage'))
  expect(pieces.flatMap((p: { sources: { place: string }[] }) => p.sources.map((s) => s.place))).toContain('Resultat, C15')
})

test('a decision changes the numbers, and a loose number stops the report', () => {
  const page = new Page(Files.example())
  const open = JSON.parse(page.questions())
  page.decide(open[0].company, open[0].label, 'direct_costs')
  expect(JSON.parse(page.questions())).toHaveLength(open.length - 1)
  const { month }: Fund = JSON.parse(page.fund())
  expect(page.report(month, '{}')).toContain('Tallmora Gjuteri')
  expect(() => page.report(month, JSON.stringify({ 'tallmora-gjuteri': 'Sales were 62m.' }))).toThrow('62m')
})

test('the companies of Patricia Industries are read', () => {
  const files = new Files()
  for (const [path, content] of Object.entries(reports)) files.add(path.split('/patricia/')[1]!, new TextEncoder().encode(content))
  const page = new Page(files)
  const fund: Fund = JSON.parse(page.fund())
  expect(fund.problems).toEqual([])
  // A quarter without a report has no answer, and does not stop the page.
  expect(answers(page, 1, '2025-06', ['ebitda quarter'])[0]!.error).toBeTruthy()
})
