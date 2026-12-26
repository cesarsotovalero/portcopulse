import { useMemo, useState } from 'react'
import { useApp } from './app'
import { type Company, type Part, save } from './engine'
import { Words } from './Numbers'

function Editor({ company, text, change }: { company: Company; text: string | undefined; change: (text: string | undefined) => void }) {
  const { page } = useApp()
  const { month } = company.found!
  const words = text ?? page.commentary(company.at, month, true)
  const parts: Part[] = JSON.parse(page.render(company.at, month, words))
  const problems = parts.filter((part) => part.problem)
  return (
    <article className="editor">
      <h2>{company.name}</h2>
      <p>
        <Words parts={parts} company={company.at} month={month} />
      </p>
      {problems.map((part, at) => (
        <p key={at} className="problem">
          “{part.text.trim()}” is {part.problem}.
        </p>
      ))}
      <details>
        <summary>Change the text</summary>
        <textarea aria-label={`Text about ${company.name}`} rows={7} value={words} onChange={(event) => change(event.target.value)} />
        {text !== undefined && (
          <button type="button" className="second" onClick={() => change(undefined)}>
            Go back to the first text
          </button>
        )}
      </details>
    </article>
  )
}

export function ReportPage({ version }: { version: number }) {
  const { page, fund } = useApp()
  const [texts, setTexts] = useState<Record<string, string>>({})
  const [html, problem] = useMemo(() => {
    try {
      return [page.report(fund.month, JSON.stringify(texts)), undefined]
    } catch (error) {
      return [undefined, error instanceof Error ? error.message : String(error)]
    }
    // The page changes its answers after a decision, and the version says so.
  }, [page, fund, texts, version])
  const name = `${fund.name} ${fund.month}`
  const print = () => {
    const frame = document.querySelector<HTMLIFrameElement>('.preview')
    frame?.contentWindow?.print()
  }
  return (
    <>
      <div className="lead">
        <h1>The report for investors</h1>
        <p>
          A text here holds no number itself. It holds a question such as <code>{'{ebitda month vs budget}'}</code>, and the reports answer it. A number or a
          direction without a question stops the report.
        </p>
      </div>
      <div className="actions">
        <button type="button" disabled={!html} onClick={() => save(`${name}.html`, html!, 'text/html')}>
          Save the report
        </button>
        <button type="button" className="second" disabled={!html} onClick={print}>
          Print it
        </button>
        <button type="button" className="second" onClick={() => save(`${name} values.txt`, page.values(fund.month))}>
          Save the values for carry
        </button>
        {problem && (
          <p className="problem" role="alert">
            The report is stopped. {problem}.
          </p>
        )}
      </div>
      {fund.companies
        .filter((company) => company.found)
        .map((company) => (
          <Editor
            key={company.at}
            company={company}
            text={texts[company.folder]}
            change={(text) => {
              const { [company.folder]: _, ...others } = texts
              setTexts(text === undefined ? others : { ...others, [company.folder]: text })
            }}
          />
        ))}
      {html && (
        <section>
          <h2>How it looks</h2>
          <iframe className="preview" title="The report" srcDoc={html} />
        </section>
      )}
    </>
  )
}
