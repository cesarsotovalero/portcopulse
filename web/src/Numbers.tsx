import { useApp } from './app'
import { type Answer, answers, type Part } from './engine'

/** Many answers about one company, by their question. */
export function useAnswers(company: number, month: string, questions: string[]): (question: string) => Answer | undefined {
  const { page } = useApp()
  const found = new Map(answers(page, company, month, questions).map((answer) => [answer.question, answer]))
  return (question) => {
    const answer = found.get(question)
    return answer?.error === undefined ? answer : undefined
  }
}

/** A number that shows where it comes from. */
export function Figure({ answer, company, month, long }: { answer: Answer | undefined; company: number; month: string; long?: boolean }) {
  const { shown, show } = useApp()
  if (!answer) return null
  const { question } = answer
  const on = shown?.company === company && shown.month === month && shown.question === question
  const good = answer.good === null ? '' : answer.good ? ' good' : ' bad'
  return (
    <button type="button" className={`number${good}`} aria-pressed={on} title="Show where it comes from" onClick={() => show({ company, month, question })}>
      {long ? answer.text : answer.short}
    </button>
  )
}

/** A text with its answers, and with everything that can't be sent. */
export function Words({ parts, company, month }: { parts: Part[]; company: number; month: string }) {
  const { shown, show } = useApp()
  // A button can be the last thing on a line. The comma after it stays with it.
  const comma = (at: number) => (parts[at - 1]?.ask ? (/^[.,]+/.exec(parts[at]?.text ?? '')?.[0] ?? '') : '')
  return parts.map((part, at) => {
    if (part.problem) {
      return (
        <mark key={at} title={part.problem}>
          {part.text}
        </mark>
      )
    }
    const { ask } = part
    if (!ask) return part.text.slice(comma(at).length)
    const on = shown?.company === company && shown.month === month && shown.question === ask
    return (
      <span key={at} className="together">
        <button type="button" className="number" aria-pressed={on} title="Show where it comes from" onClick={() => show({ company, month, question: ask })}>
          {part.text}
        </button>
        {comma(at + 1)}
      </span>
    )
  })
}
