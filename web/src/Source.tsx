import { useEffect, useRef, useState } from 'react'
import { type Shown, useApp } from './app'
import { type Explained, grouped, save, type Sheet, type Source as Cell } from './engine'

const letters = (at: number): string => (at < 26 ? '' : letters(Math.floor(at / 26) - 1)) + String.fromCharCode(65 + (at % 26))

/** A sheet or a page as it is in the file, with some of its cells marked. */
export function Grid({ company, pack, sheet, marked, main }: { company: number; pack: number; sheet: number; marked: [number, number][]; main: [number, number] | undefined }) {
  const { page } = useApp()
  const box = useRef<HTMLDivElement>(null)
  let found: Sheet | undefined
  try {
    found = JSON.parse(page.sheet(company, pack, sheet))
  } catch {
    // Only its numbers were kept, and the panel has a link to the report.
  }
  const place = main?.join()
  useEffect(() => {
    const area = box.current
    const cell = area?.querySelector('[data-main]')
    if (!area || !cell) return
    const [outer, inner] = [area.getBoundingClientRect(), cell.getBoundingClientRect()]
    // To the side only as far as needed, so that the label stays in sight.
    area.scrollLeft = Math.max(0, area.scrollLeft + inner.right - outer.right + 60)
    area.scrollTop += inner.top - outer.top - outer.height / 2
  }, [place, pack, sheet])
  if (!found) return null
  const is = (cells: ([number, number] | undefined)[], row: number, left: number) => cells.some((c) => c && c[0] === row && c[1] === left)
  // A long sheet is shown around the cell.
  const at = Math.max(0, found.rows.findIndex((row) => row.place === main?.[0]))
  const rows = found.rows.slice(Math.max(0, at - 60), at + 60)
  if (found.paper) {
    const [width] = found.paper
    return (
      <div className="paper" ref={box} tabIndex={0} role="region" aria-label={`Page ${found.name}`}>
        {rows.map((row) => (
          <div key={row.place} className="row">
            {row.cells.map((cell) => {
              const on = is([main], row.place, cell.left)
              const also = is(marked, row.place, cell.left)
              return (
                <span key={cell.left} className={on || also ? 'marked' : ''} data-main={on || undefined} style={{ left: `${(100 * cell.left) / width}%` }}>
                  {cell.text}
                </span>
              )
            })}
          </div>
        ))}
      </div>
    )
  }
  const last = Math.max(...rows.flatMap((row) => row.cells.map((cell) => cell.right)))
  return (
    <div className="grid" ref={box} tabIndex={0} role="region" aria-label={`Sheet ${found.name}`}>
      <table>
        <thead>
          <tr>
            <th />
            {Array.from({ length: last }, (_, at) => (
              <th key={at}>{letters(at)}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => {
            const cells = []
            for (let at = 0; at < last; ) {
              const cell = row.cells.find((c) => c.left === at)
              const span = cell ? cell.right - cell.left : 1
              const on = is([main], row.place, at)
              const also = is(marked, row.place, at)
              cells.push(
                <td key={at} colSpan={span} className={`${cell?.number ? 'n' : ''}${on ? ' main' : also ? ' marked' : ''}`} data-main={on || undefined}>
                  {cell?.text}
                </td>,
              )
              at += span
            }
            return (
              <tr key={row.place}>
                <th>{row.place}</th>
                {cells}
              </tr>
            )
          })}
        </tbody>
      </table>
    </div>
  )
}

/** How a number was calculated, and the cells of the reports behind it. */
export function Source({ shown }: { shown: Shown }) {
  const { page, fund, show, file } = useApp()
  const [chosen, choose] = useState<Cell>()
  const key = `${shown.company} ${shown.month} ${shown.question}`
  const [before, setBefore] = useState(key)
  if (before !== key) {
    setBefore(key)
    choose(undefined)
  }
  let found: Explained
  try {
    found = JSON.parse(page.explain(shown.company, shown.month, shown.question))
  } catch (error) {
    return <p className="notice">{String(error)}</p>
  }
  const company = fund.companies[shown.company]!
  const cells = found.pieces.flatMap((piece) => piece.sources)
  const cell = chosen && cells.some((c) => c.place === chosen.place && c.pack === chosen.pack) ? chosen : cells[0]
  const together = cell && cells.filter((c) => c.pack === cell.pack && c.sheet === cell.sheet)
  const data = cell && file(shown.company, cell.file)
  return (
    <>
      <div className="answer">
        <h2>{found.text}</h2>
        <button type="button" className="close" onClick={() => show(undefined)}>
          Close
        </button>
      </div>
      <p className="how">{found.how.charAt(0).toUpperCase() + found.how.slice(1)}</p>
      {cell && (
        <div className="from">
          <h3>
            {cell.file}, {cell.place}
          </h3>
          {cell.link ? (
            <p>
              “{cell.label}” is {grouped(cell.shown)} there.{' '}
              <a href={cell.link} target="_blank" rel="noreferrer">
                Open the report
              </a>
            </p>
          ) : (
            <Grid company={shown.company} pack={cell.pack} sheet={cell.sheet} marked={together!.map((c) => c.at)} main={cell.at} />
          )}
          {data && !cell.link && (
            <button type="button" className="plain" onClick={() => save(`${company.folder} ${cell.file}`, data as BlobPart, 'application/octet-stream')}>
              Download this report
            </button>
          )}
        </div>
      )}
      {cells.length > 1 && (
        <div className="pieces">
          {found.pieces.map((piece, at) => (
            <details key={at} open={found.pieces.length < 3}>
              <summary>
                {piece.what}: <b>{piece.text}</b>
              </summary>
              <ul>
                {piece.sources.map((source, i) => (
                  <li key={i}>
                    <button type="button" className="plain" aria-pressed={source === cell} onClick={() => choose(source)}>
                      {source.file}, {source.place}
                    </button>
                    <span>
                      {source.sign < 0 && source.shown > 0 ? 'less ' : ''}
                      {grouped(source.shown)}
                    </span>
                  </li>
                ))}
              </ul>
            </details>
          ))}
        </div>
      )}
      <p className="ask">
        In a text for investors: <code>{`{${shown.question}}`}</code>
      </p>
    </>
  )
}
