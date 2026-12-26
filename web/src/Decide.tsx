import { useState } from 'react'
import { useApp } from './app'
import { MetricSelect } from './Company'
import { grouped, type Question, save } from './engine'
import { Grid } from './Source'

const WHY: Record<string, string> = {
  part_of_sum: 'The sums of the table show that it is one of these, but its words are in no list.',
  close_words: 'Its words are close to this name, and no sum of the table proves it.',
  already_adjusted: 'It is called EBITDA, but one-off costs are already added back.',
  no_depreciation: 'It is called an operating result, and there is no depreciation above it.',
  other_parts: 'The table adds other lines into it than its name says.',
}

function Card({ question }: { question: Question }) {
  const { fund, metrics, decide } = useApp()
  const [other, setOther] = useState<string | null>(null)
  const company = fund.companies[question.company]!
  const name = (key: string) => metrics.find((metric) => metric.key === key)?.name ?? key
  const settle = (metric: string | null) => decide(question.company, question.label, metric)
  return (
    <article className="question">
      <h2>
        {company.name} writes “{question.line}”
      </h2>
      <p>
        {question.why && WHY[question.why]} It is in {question.reports} {question.reports === 1 ? 'report' : 'reports'}
        {question.shown !== null && <>, and says {grouped(question.shown)} in {question.file}</>}.
      </p>
      <Grid company={question.company} pack={question.pack} sheet={question.sheet} marked={[]} main={question.at ?? undefined} />
      <div className="settle">
        {question.guesses.map((guess) => (
          <button key={guess} type="button" onClick={() => settle(guess)}>
            It is {name(guess).toLowerCase()}
          </button>
        ))}
        <span>
          or it is <MetricSelect label={`What “${question.line}” is`} value={other} choose={setOther} />{' '}
          <button type="button" className="second" onClick={() => settle(other)}>
            Save this
          </button>
        </span>
      </div>
    </article>
  )
}

export function DecidePage() {
  const { page } = useApp()
  const questions: Question[] = JSON.parse(page.questions())
  const decisions = page.decisions()
  return (
    <>
      <div className="lead">
        <h1>{questions.length ? 'What are these lines?' : 'Every line has a place'}</h1>
        <p>
          {questions.length
            ? 'No rule was sure enough about them. Decide once, and every report of the company is read with it, also the next ones.'
            : 'There is nothing to decide now. A line that a company writes for the first time comes here.'}
        </p>
      </div>
      {questions.map((question) => (
        <Card key={question.company + question.label} question={question} />
      ))}
      {decisions && (
        <section>
          <h2>What was decided</h2>
          <pre>{decisions}</pre>
          <button type="button" className="second" onClick={() => save('decisions.toml', decisions)}>
            Save decisions.toml
          </button>
          <p className="key">Keep the file next to fund.toml, and the decisions are used the next time.</p>
        </section>
      )}
    </>
  )
}
