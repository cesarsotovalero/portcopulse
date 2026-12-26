import { type ReactNode, useId } from 'react'
import { useApp } from './app'
import { type Answer, short } from './engine'

const STEP = 40
const HALF = 32
/** The paper of the strip has small squares of 4 points, and each of them is 1% of sales. */
const SQUARE = 4

export interface Beat {
  month: string
  /** The difference in EBITDA in percent of sales. Nothing if there is no report. */
  share: number | undefined
  text: string
  question: string
}

/** One company as a trace on the paper of the strip. The line is the budget, and each beat is a month away from it. */
export function Trace({ name, beats, open }: { name: string; beats: Beat[]; open: (question: string) => void }) {
  const { tip } = useApp()
  const paper = useId()
  const width = beats.length * STEP
  const height = (share: number) => Math.max(-HALF + 3, Math.min(HALF - 3, share * SQUARE))
  let line = ''
  beats.forEach((beat, at) => {
    const x = at * STEP
    if (beat.share === undefined) return
    line += at === 0 || beats[at - 1]!.share === undefined ? `M${x} ${HALF}` : ''
    line += `H${x + 13}L${x + 20} ${HALF - height(beat.share)}L${x + 27} ${HALF}H${x + STEP}`
  })
  const said = beats.filter((b) => b.share !== undefined).map((b) => `${short(b.month)}: ${b.text}`)
  return (
    <svg className="trace" viewBox={`0 0 ${width} ${2 * HALF}`} role="img" aria-label={`EBITDA of ${name}. ${said.join('. ')}`}>
      <pattern id={paper} width={5 * SQUARE} height={5 * SQUARE} y={HALF} patternUnits="userSpaceOnUse">
        <path className="fine" d={[1, 2, 3, 4].map((n) => `M${n * SQUARE} 0V20M0 ${n * SQUARE}H20`).join('')} />
        <path className="bold" d="M0 0V20M0 0H20" />
      </pattern>
      <rect width={width} height={2 * HALF} fill={`url(#${paper})`} />
      {beats.map((beat, at) =>
        beat.share === undefined || Math.abs(beat.share) < 0.05 ? null : (
          <path
            key={beat.month}
            className={beat.share > 0 ? 'above' : 'below'}
            d={`M${at * STEP + 13} ${HALF}L${at * STEP + 20} ${HALF - height(beat.share)}L${at * STEP + 27} ${HALF}Z`}
          />
        ),
      )}
      <path className="line" d={line} />
      {beats.map((beat, at) => (
        <rect
          key={beat.month}
          className="hit"
          x={at * STEP}
          width={STEP}
          height={2 * HALF}
          onPointerMove={(event) => tip(event, beat.text)}
          onPointerLeave={() => tip(undefined)}
          onClick={() => beat.share !== undefined && open(beat.question)}
        />
      ))}
    </svg>
  )
}

export interface Bar {
  name: string
  answer: Answer | undefined
  /** Stands on the ground, and is no change. */
  whole?: boolean
  /** Money that left the company is taken away. */
  minus?: boolean
}

/** From one number to another, with everything between them. */
export function Bridge({ bars, number }: { bars: Bar[]; number: (answer: Answer) => ReactNode }) {
  let level = 0
  const placed = bars
    .filter((bar) => bar.answer && (bar.whole || bar.answer.short !== '0'))
    .map((bar) => {
      const amount = bar.answer!.amount * (bar.minus ? -1 : 1)
      const from = bar.whole ? 0 : level
      level = bar.whole ? amount : level + amount
      return { ...bar, from, to: level, amount }
    })
  const top = Math.max(0, ...placed.map((bar) => Math.max(bar.from, bar.to)))
  const bottom = Math.min(0, ...placed.map((bar) => Math.min(bar.from, bar.to)))
  const place = (amount: number) => `${(100 * (top - amount)) / (top - bottom || 1)}%`
  return (
    <ol className="bridge">
      {placed.map((bar) => (
        <li key={bar.name}>
          <span className="value">{number(bar.answer!)}</span>
          <span className="plot">
            <span
              className={bar.whole ? 'whole' : bar.amount > 0 ? 'above' : 'below'}
              style={{ top: place(Math.max(bar.from, bar.to)), bottom: `calc(100% - ${place(Math.min(bar.from, bar.to))})` }}
            />
            <span className="ground" style={{ top: place(0) }} />
          </span>
          <span className="name">{bar.name}</span>
        </li>
      ))}
    </ol>
  )
}

export interface Point {
  month: string
  answer: Answer | undefined
  limit?: Answer | undefined
  /** Not from a report: the trend goes on. */
  ahead?: boolean
}

/** A number over the months, with a limit if there is one. */
export function Course({ points, name, breach: end, open }: { points: Point[]; name: string; breach?: string | undefined; open: (question: string) => void }) {
  const { tip } = useApp()
  const [width, height, left, foot] = [640, 220, 8, 26]
  const values = points.flatMap((p) => [p.answer?.amount, p.limit?.amount]).filter((v) => v !== undefined)
  const [low, high] = [Math.min(...values, 0), Math.max(...values, 0) * 1.08]
  const x = (at: number) => left + (at * (width - 2 * left)) / (points.length - 1)
  const y = (value: number) => 14 + ((high - value) * (height - foot - 14)) / (high - low || 1)
  const line = (from: Point[], of: (p: Point) => Answer | undefined) => {
    let path = ''
    for (const point of from) {
      const answer = of(point)
      if (answer) path += `${path ? 'L' : 'M'}${x(points.indexOf(point))} ${y(answer.amount)}`
    }
    return path
  }
  const limited = points.filter((p) => p.limit)
  // A limit holds until the day on which the next one starts.
  const steps = limited.reduce((path, p) => {
    const at = points.indexOf(p)
    return path ? `${path}H${x(at)}V${y(p.limit!.amount)}` : `M${x(at)} ${y(p.limit!.amount)}`
  }, '')
  const known = points.filter((p) => !p.ahead)
  const last = known.findLast((p) => p.answer)
  const breach = points.find((p) => p.month === end && p.ahead && p.answer)
  const marked = [last, breach].filter((p) => p !== undefined)
  return (
    <svg className="course" viewBox={`0 0 ${width} ${height}`} role="img" aria-label={`${name}, ${marked.map((p) => `${short(p.month)}: ${p.answer!.text}`).join(', ')}`}>
      <line className="ground" x1={0} x2={width} y1={y(0)} y2={y(0)} />
      {steps && <path className="limit" d={steps} />}
      {limited[0] && (
        <text x={left} y={y(limited[0].limit!.amount) - 6}>
          limit {limited[0].limit!.text}
        </text>
      )}
      <path className="line" d={line(known, (p) => p.answer)} />
      <path className="line ahead" d={line(points.filter((p) => p.ahead || p === last), (p) => p.answer)} />
      {marked.map((p) => (
        <g key={p.month} className={p === breach ? 'breach' : ''}>
          <circle cx={x(points.indexOf(p))} cy={y(p.answer!.amount)} r={5} />
          <text className="strong" textAnchor={points.indexOf(p) > points.length - 3 ? 'end' : 'middle'} x={x(points.indexOf(p))} y={y(p.answer!.amount) + (p === breach ? -12 : 20)}>
            {p.answer!.text}
          </text>
        </g>
      ))}
      {points.map((p, at) => (
        <g key={p.month}>
          {at % 3 === (points.length - 1) % 3 && (
            <text textAnchor={at === 0 ? 'start' : at === points.length - 1 ? 'end' : 'middle'} x={x(at)} y={height - 6}>
              {short(p.month)}
            </text>
          )}
          <rect
            className="hit"
            x={x(at) - (width / points.length) / 2}
            width={width / points.length}
            height={height}
            onPointerMove={(event) => p.answer && tip(event, `${short(p.month)}: ${p.answer.text}${p.limit ? `, limit ${p.limit.text}` : ''}${p.ahead ? ', if the trend goes on' : ''}`)}
            onPointerLeave={() => tip(undefined)}
            onClick={() => p.answer && open(p.answer.question)}
          />
        </g>
      ))}
    </svg>
  )
}
