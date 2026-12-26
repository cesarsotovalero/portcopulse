import { useApp } from './app'
import { type Beat, Bridge, Trace } from './charts'
import { answers, type Company, plus, short, total } from './engine'
import { Figure, useAnswers, Words } from './Numbers'

const WORDS = ['No', 'One', 'Two', 'Three', 'Four', 'Five', 'Six', 'Seven', 'Eight', 'Nine', 'Ten']
const word = (n: number) => WORDS[n] ?? String(n)
const COLUMNS = [
  ['ebitda ltm', 'EBITDA, twelve months'],
  ['ebitda margin ltm', 'of sales'],
  ['leverage', 'Debt to EBITDA'],
  ['value', 'Value'],
  ['value vs last quarter', 'since last quarter'],
] as const

function Row({ company, months, against }: { company: Company; months: string[]; against: string }) {
  const { page, fund, show, href } = useApp()
  const month = company.found?.month ?? fund.month
  const answer = useAnswers(company.at, month, COLUMNS.map(([question]) => question))
  const beats = months.map((at): Beat => {
    // A quarter is asked at its last month.
    const time = fund.every === 3 ? 'quarter' : at
    const question = `ebitda ${time} ${against}`
    const nothing = { month: at, share: undefined, text: `${short(at)}: no report`, question }
    if (!company.found || at > month) return nothing
    const [gap, sales] = answers(page, company.at, fund.every === 3 ? at : month, [question, `sales ${time}`])
    if (!gap || gap.error || !sales || sales.error) return nothing
    return { month: at, share: (100 * gap.amount) / sales.amount, text: `${short(at)}: ${gap.text}`, question }
  })
  const urgent = company.found?.alerts.some((alert) => alert.level === 'act')
  return (
    <tr>
      <th scope="row">
        <a href={href(`company/${company.folder}`)}>{company.name}</a>
        <small>{company.about}</small>
      </th>
      <td className="strip">
        <Trace name={company.name} beats={beats} open={(beat) => show({ company: company.at, month: fund.every === 3 ? beat.month : month, question: beat.question })} />
        {urgent && <span className="hidden">Needs attention now.</span>}
      </td>
      {COLUMNS.map(([question, name]) => (
        <td key={question} data-name={name}>
          <Figure long={question === 'ebitda ltm' && company.currency !== fund.currency} company={company.at} month={month} answer={answer(question)} />
        </td>
      ))}
    </tr>
  )
}

const LEVEL = { act: 'Act now', watch: 'Watch', note: 'Good to know' }

export function FundPage({ took, reports }: { took: number; reports: number }) {
  const { page, fund, href } = useApp()
  const { companies, month } = fund
  const alerts = companies.flatMap((company) => (company.found?.alerts ?? []).map((alert) => ({ company, alert })))
  const urgent = new Set(alerts.filter(({ alert }) => alert.level === 'act').map(({ company }) => company.at)).size
  const value = total(page, month, 'value')
  // Some companies have no budget, so each one is compared with what it has.
  const budget = companies.map((c) => {
    const at = c.found?.month
    return at !== undefined && !answers(page, c.at, at, [`ebitda ${at} budget`])[0]!.error
  })
  const months = Array.from({ length: 12 }, (_, at) => plus(month, fund.every * (at - 11))).filter((at) => at >= fund.months[0]!)
  const sum = (question: string) => {
    const found = total(page, month, question)
    return found && { question, amount: found.amount, text: found.text, short: found.text.replace(`${fund.currency} `, ''), good: null }
  }
  const change = sum('value vs last quarter')
  const open = JSON.parse(page.questions()).length as number
  return (
    <>
      <div className="lead">
        <h1>
          {urgent > 0
            ? `${word(urgent)} of ${word(companies.length).toLowerCase()} companies ${urgent === 1 ? 'needs' : 'need'} somebody now`
            : value
              ? `${word(companies.length)} companies, worth ${value.text}`
              : `${word(companies.length)} ${companies.length === 1 ? 'company' : 'companies'}`}
        </h1>
        <p>
          {fund.about} This page read {reports} {reports === 1 ? 'report' : 'reports'} in {took < 100 ? 'less than 0.1 seconds' : `${(took / 1000).toFixed(1)} seconds`}, in your
          browser. Click any number to see the cells that it comes from.
        </p>
      </div>
      {fund.problems.length > 0 && (
        <div className="notice" role="alert">
          <p>Look at these files:</p>
          <ul>
            {fund.problems.map((problem) => (
              <li key={problem}>{problem}</li>
            ))}
          </ul>
        </div>
      )}
      <div className="strips">
        <table>
          <thead>
            <tr>
              <th>Company</th>
              <th className="strip">
                <span className="axis">
                  {months.map((at, i) => (
                    <span key={at}>{fund.every === 3 || i % 2 === 1 ? short(at) : ''}</span>
                  ))}
                </span>
              </th>
              {COLUMNS.map(([question, name]) => (
                <th key={question}>{name}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {companies.map((company) => (
              <Row key={company.at} company={company} months={months} against={budget[company.at] ? 'vs budget' : 'vs last year'} />
            ))}
          </tbody>
        </table>
        <p className="key">
          Each beat is the EBITDA of one {fund.every === 3 ? 'quarter' : 'month'} against{' '}
          {budget.every(Boolean) ? 'its budget' : budget.some(Boolean) ? 'its budget, or against last year where there is no budget' : 'the same quarter of last year'}.
          One small square is 1% of sales, and a beat ends at 7%. A line that stops has no report.
        </p>
      </div>

      {alerts.length > 0 && (
        <section>
          <h2>What to look at</h2>
          <ul className="alerts">
            {(['act', 'watch', 'note'] as const).flatMap((level) =>
              alerts
                .filter(({ alert }) => alert.level === level)
                .map(({ company, alert }) => (
                  <li key={company.name + alert.about} className={level}>
                    <span className="level">{LEVEL[level]}</span>
                    <p>
                      <a href={href(`company/${company.folder}`)}>{company.name}</a>{' '}
                      <Words parts={alert.parts} company={company.at} month={company.found!.month} />
                    </p>
                  </li>
                )),
            )}
          </ul>
          {open > 0 && (
            <p>
              {word(open)} {open === 1 ? 'line' : 'lines'} of the reports {open === 1 ? 'waits' : 'wait'} for a decision.{' '}
              <a href={href('decide')}>Decide what they are</a>
            </p>
          )}
        </section>
      )}

      {change && value && (
        <section>
          <h2>Why the value changed</h2>
          <p>
            All companies together are worth {value.text}. This is the change in the last quarter, in {fund.currency}.
          </p>
          <Bridge
            number={(answer) => answer.short}
            bars={[
              { name: 'earnings', answer: sum('earnings effect vs last quarter') },
              { name: 'multiples', answer: sum('multiple effect vs last quarter') },
              { name: 'debt and cash', answer: sum('debt effect vs last quarter') },
              { name: 'currency', answer: sum('currency effect vs last quarter') },
              { name: 'paid out', answer: sum('received vs last quarter'), minus: true },
              { name: 'together', answer: change, whole: true },
            ]}
          />
        </section>
      )}
    </>
  )
}
