import { type ReactNode, useState } from 'react'
import { useApp } from './app'
import { type Bar, Bridge, Course, type Point } from './charts'
import { type Company, grouped, type Line, plus } from './engine'
import { Figure, useAnswers, Words } from './Numbers'

function Choice<T extends string>({ name, options, value, set }: { name: string; options: Record<T, string>; value: T; set: (value: T) => void }) {
  return (
    <fieldset className="choice">
      <legend className="hidden">{name}</legend>
      {(Object.entries(options) as [T, string][]).map(([key, label]) => (
        <label key={key}>
          <input type="radio" checked={key === value} onChange={() => set(key)} />
          {label}
        </label>
      ))}
    </fieldset>
  )
}

function useBridge(company: Company, month: string, bars: [string, string, Omit<Bar, 'name' | 'answer'>?][]): Bar[] {
  const answer = useAnswers(company.at, month, bars.map(([, question]) => question))
  return bars.map(([name, question, more]) => ({ name, answer: answer(question), ...more }))
}

function Why({ company, month }: { company: Company; month: string }) {
  const [time, setTime] = useState<'month' | 'ytd'>('month')
  const [against, setAgainst] = useState<'budget' | 'last year'>('budget')
  const budgeted = useAnswers(company.at, month, ['ebitda month budget'])('ebitda month budget')
  const other = budgeted ? against : 'last year'
  const effect = (name: string) => `${name} effect ${time} vs ${other}`
  const bars = useBridge(company, month, [
    [other, `ebitda ${time} ${other}`, { whole: true }],
    ['sales', effect('sales')],
    ['gross margin', effect('margin')],
    ['personnel', effect('personnel')],
    ['other costs', effect('other')],
    ['actual', `ebitda ${time}`, { whole: true }],
  ])
  if (!bars[1]!.answer) return null
  return (
    <section>
      <h2>Why EBITDA is different</h2>
      <div className="choices">
        <Choice name="Time" options={{ month: 'The month', ytd: 'Year to date' }} value={time} set={setTime} />
        {budgeted && <Choice name="Compared with" options={{ budget: 'against budget', 'last year': 'against last year' }} value={against} set={setAgainst} />}
      </div>
      <Bridge bars={bars} number={(answer) => <Figure answer={answer} company={company.at} month={month} />} />
    </section>
  )
}

function Loan({ company, month }: { company: Company; month: string }) {
  const { show } = useApp()
  const months = Array.from({ length: 24 }, (_, at) => plus(month, at - 11))
  const answer = useAnswers(company.at, month, ['leverage breach', ...months.flatMap((m) => [`leverage ${m}`, `leverage limit ${m}`])])
  const breach = answer('leverage breach')
  if (!company.covenant || !answer(`leverage ${month}`)) return null
  const points = months.map((m): Point => ({ month: m, answer: answer(`leverage ${m}`), limit: answer(`leverage limit ${m}`), ahead: m > month }))
  return (
    <section>
      <h2>Net debt to EBITDA, and the limit of the loan</h2>
      <Course name="Net debt to EBITDA" points={points.filter((p) => p.answer)} breach={breach && plus(month, breach.amount)} open={(question) => show({ company: company.at, month, question })} />
      <p className="key">The thin line goes on as if each coming month differs from a year before by as much as the last three did on average.</p>
    </section>
  )
}

function Cash({ company, month }: { company: Company; month: string }) {
  const { show } = useApp()
  const months = Array.from({ length: 12 }, (_, at) => plus(month, at - 11))
  const answer = useAnswers(company.at, month, months.map((m) => `cash ${m}`))
  if (!company.found!.alerts.some((alert) => alert.about === 'Cash')) return null
  return (
    <section>
      <h2>Cash</h2>
      <Course name="Cash" points={months.map((m) => ({ month: m, answer: answer(`cash ${m}`) }))} open={(question) => show({ company: company.at, month, question })} />
    </section>
  )
}

function Value({ company, month }: { company: Company; month: string }) {
  const { fund } = useApp()
  const [since, setSince] = useState<'vs last quarter' | 'since purchase'>('vs last quarter')
  const whole = since === 'since purchase'
  const bars = useBridge(company, month, [
    // In one quarter the changes are small next to the value, so only they are drawn.
    ...(whole ? [['paid', 'cost', { whole: true }] as [string, string, { whole: true }]] : []),
    ['earnings', `earnings effect ${since}`],
    ['multiple', `multiple effect ${since}`],
    ['debt and cash', `debt effect ${since}`],
    ['currency', `currency effect ${since}`],
    ['paid out', `received ${since}`, { minus: true }],
    whole ? ['value', 'value', { whole: true }] : ['together', 'value vs last quarter', { whole: true }],
  ])
  const answer = useAnswers(company.at, month, ['value', 'multiple', 'money multiple'])
  if (!answer('value')) return null
  const n = (question: string) => <Figure long answer={answer(question)} company={company.at} month={month} />
  return (
    <section>
      <h2>What the holding is worth</h2>
      <p>
        {n('value')}, at a multiple of {n('multiple')}
        {answer('money multiple') && <>. Together with the money received, that is {n('money multiple')} what the fund paid</>}.
        {company.said && <> The owner wrote: “{company.said}” These are the amounts behind the words.</>}
      </p>
      {company.bought && (
        <div className="choices">
          <Choice name="Since" options={{ 'vs last quarter': 'Since last quarter', 'since purchase': `Since ${company.bought}` }} value={since} set={setSince} />
        </div>
      )}
      <Bridge bars={bars} number={(a) => <Figure answer={a} company={company.at} month={month} />} />
      <p className="key">In {fund.currency}.</p>
    </section>
  )
}

const ROWS: [string, string][] = [
  ['Sales', 'sales'],
  ['Gross margin', 'gross profit margin'],
  ['Personnel', 'personnel'],
  ['Other costs', 'other costs'],
  ['EBITDA', 'ebitda'],
  ['EBITDA margin', 'ebitda margin'],
  ['One-off costs', 'one off'],
  ['Operating cash flow', 'operating cash flow'],
  ['Investments', 'capex'],
  ['Cash', 'cash'],
  ['Net debt', 'net debt'],
  ['Order book', 'order book'],
  ['Employees', 'employees'],
  ['Energy use, MWh', 'energy'],
  ['Emissions, scope 1 and 2, tonnes', 'emissions'],
  ['Injuries at work', 'injuries'],
]
const LEVELS = new Set(['cash', 'net debt', 'order book', 'employees'])

function Table({ company, month }: { company: Company; month: string }) {
  const { fund } = useApp()
  const base = company.found!.period
  const columns: [string, string][] = [
    [fund.every === 3 ? 'Quarter' : 'Month', base],
    ['vs budget', `${base} vs budget`],
    ['vs last year', `${base} vs last year`],
    ['Year to date', 'ytd'],
    ['vs budget', 'ytd vs budget'],
    ['Twelve months', 'ltm'],
  ]
  const answer = useAnswers(company.at, month, ROWS.flatMap(([, key]) => columns.map(([, time]) => `${key} ${time}`)))
  // One-off costs of zero are no news.
  const rows = ROWS.filter(([, key]) => key !== 'one off' || [base, 'ytd', 'ltm'].some((time) => (answer(`one off ${time}`)?.short ?? '0') !== '0'))
  // What a company has at the end of a month has no sum over many of them.
  const find = (key: string, time: string) => (LEVELS.has(key) && /ytd|ltm/.test(time) ? undefined : answer(`${key} ${time}`))
  const used = columns.filter(([, time]) => rows.some(([, key]) => find(key, time)))
  return (
    <section>
      <h2>All numbers</h2>
      <div className="scroll" tabIndex={0} role="region" aria-label="All numbers">
        <table className="numbers">
          <thead>
            <tr>
              <th>{company.currency}</th>
              {used.map(([name, time]) => (
                <th key={time}>{name}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.filter(([, key]) => used.some(([, time]) => find(key, time))).map(([name, key]) => (
              <tr key={key}>
                <th scope="row">{name}</th>
                {used.map(([, time]) => (
                  <td key={time}>
                    <Figure answer={find(key, time)} company={company.at} month={month} />
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  )
}

const HOW: Record<Line['how'], string> = {
  words: 'by its words',
  sums: 'by its words and the sums of the table',
  memory: 'you decided',
  open: 'not decided',
  unused: '',
}

export function MetricSelect({ value, label, choose }: { value: string | null; label: string; choose: (metric: string | null) => void }) {
  const { metrics } = useApp()
  return (
    <select aria-label={label} value={value ?? ''} onChange={(event) => choose(event.target.value || null)}>
      <option value="">not needed</option>
      {metrics.map((metric) => (
        <option key={metric.key} value={metric.key}>
          {metric.name}
        </option>
      ))}
    </select>
  )
}

function Lines({ company, month }: { company: Company; month: string }) {
  const { page, decide } = useApp()
  const { file, lines }: { file: string; lines: Line[] } = JSON.parse(page.lines(company.at, month))
  return (
    <details className="lines">
      <summary>How the lines of {file} were read</summary>
      <p>Change a line that is wrong. All reports of {company.name} are read again with it.</p>
      <table className="numbers">
        <thead>
          <tr>
            <th>Line</th>
            <th>First number</th>
            <th className="left">Read as</th>
            <th className="left">How</th>
          </tr>
        </thead>
        <tbody>
          {lines.map((line, at) => (
            <tr key={at} className={line.how}>
              <th scope="row">{line.line}</th>
              <td>{line.shown !== null && grouped(line.shown)}</td>
              <td className="left">
                <MetricSelect label={`What ${line.line} is`} value={line.metric} choose={(metric) => decide(company.at, line.label, metric)} />
              </td>
              <td className="left">{HOW[line.how]}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </details>
  )
}

export function CompanyPage({ company }: { company: Company }): ReactNode {
  const { page, href } = useApp()
  if (!company.found) {
    return (
      <>
        <h1>{company.name}</h1>
        <p>There is no report of this company until this month.</p>
      </>
    )
  }
  const { month, alerts } = company.found
  const text = JSON.parse(page.render(company.at, month, page.commentary(company.at, month, false)))
  return (
    <>
      <div className="lead">
        <p className="back">
          <a href={href('')}>All companies</a>
        </p>
        <h1>{company.name}</h1>
        {company.about && <p>{company.about}.</p>}
      </div>
      <p className="commentary">
        <Words parts={text} company={company.at} month={month} />
      </p>
      {alerts.length > 0 && (
        <ul className="alerts">
          {alerts.map((alert) => (
            <li key={alert.about} className={alert.level}>
              <span className="level">{alert.about}</span>
              <p>
                <Words parts={alert.parts} company={company.at} month={month} />
              </p>
            </li>
          ))}
        </ul>
      )}
      <Why company={company} month={month} />
      <Loan company={company} month={month} />
      <Cash company={company} month={month} />
      <Value company={company} month={month} />
      <Table company={company} month={month} />
      <Lines company={company} month={month} />
    </>
  )
}
