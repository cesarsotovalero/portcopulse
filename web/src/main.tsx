import '@fontsource-variable/sofia-sans'
import '@fontsource-variable/sofia-sans-condensed'
import '@fontsource-variable/sofia-sans-extra-condensed'
import './style.css'
import { StrictMode, useEffect, useMemo, useState, useSyncExternalStore } from 'react'
import { createRoot } from 'react-dom/client'
import { type App, Context, type Shown } from './app'
import { CompanyPage } from './Company'
import { DecidePage } from './Decide'
import { Files, type Fund, Page, short, start } from './engine'
import { FundPage } from './Fund'
import { OpenPage } from './Open'
import { ReportPage } from './Report'
import { Source } from './Source'

interface Opened {
  files: Files
  page: Page
  /** Milliseconds from the files to all numbers. */
  took: number
  reports: number
}
type Name = 'example' | 'patricia' | 'own'

function read(files: Files): Opened {
  const from = performance.now()
  const page = new Page(files)
  // The first answers need no other work, so they are a part of the time.
  page.fund()
  const names: string[] = JSON.parse(files.names())
  return { files, page, took: performance.now() - from, reports: names.filter((name) => !name.endsWith('.toml')).length }
}

async function patricia(): Promise<Opened> {
  const { default: reports } = await import('./patricia')
  const files = new Files()
  const text = new TextEncoder()
  for (const [path, content] of Object.entries(reports)) files.add(path.split('/patricia/')[1]!, text.encode(content))
  return read(files)
}

const listen = (changed: () => void) => {
  addEventListener('hashchange', changed)
  return () => removeEventListener('hashchange', changed)
}

function Main({ first }: { first: Opened }) {
  const hash = useSyncExternalStore(listen, () => location.hash)
  const [name = '', route = '', folder] = hash.replace(/^#\/?/, '').split('/')
  const at: Name = name === 'patricia' || name === 'own' ? name : 'example'
  const [opened, setOpened] = useState<Partial<Record<Name, Opened>>>({ example: first })
  const [month, setMonth] = useState<string>()
  const [version, setVersion] = useState(0)
  const [shown, show] = useState<Shown>()
  const [tip, setTip] = useState<{ x: number; y: number; text: string }>()
  const [problem, setProblem] = useState<string>()
  useEffect(() => {
    if (at === 'patricia' && !opened.patricia) {
      patricia().then(
        (found) => setOpened((all) => ({ ...all, patricia: found })),
        (error: unknown) => setProblem(String(error)),
      )
    }
  }, [at, opened.patricia])
  const go = (path: string) => {
    location.hash = path
  }
  useEffect(() => {
    scrollTo(0, 0)
    show(undefined)
  }, [name, route, folder])
  useEffect(() => show(undefined), [month])
  const current = opened[at]
  const app = useMemo((): App | undefined => {
    if (!current) return undefined
    const { page, files } = current
    const all: Fund = JSON.parse(page.fund())
    const fund: Fund = month && all.months.includes(month) ? JSON.parse(page.fund(month)) : all
    return {
      page,
      fund,
      metrics: JSON.parse(Page.metrics()),
      shown,
      show,
      decide: (company, label, metric) => {
        page.decide(company, label, metric)
        setVersion((v) => v + 1)
      },
      href: (path) => `#/${at}${path && `/${path}`}`,
      tip: (event, text) => setTip(event && text ? { x: event.clientX, y: event.clientY, text } : undefined),
      file: (company, file) => files.get(`${fund.companies[company]!.folder}/${file}`),
    }
  }, [current, month, shown, version, at])

  const company = app?.fund.companies.find((c) => c.folder === decodeURIComponent(folder ?? ''))
  const open = app ? (JSON.parse(app.page.questions()).length as number) : 0
  // The page of a company starts with its newest EBITDA and the cell of it.
  const panel = shown ?? (route === 'company' && company?.found ? { company: company.at, month: company.found.month, question: `ebitda ${company.found.period}` } : undefined)
  const title = (label: string) => (at === 'own' && !opened.own ? 'Open your own' : label)
  return (
    <>
      <header>
        <a className="brand" href="#/example">
          <img src="mark.svg" alt="" width="36" height="36" /> PortcoPulse
        </a>
        <nav aria-label="Funds">
          <a href="#/example" aria-current={at === 'example' || undefined}>
            Example fund
          </a>
          <a href="#/patricia" aria-current={at === 'patricia' || undefined}>
            Patricia Industries
          </a>
          <a href="#/own" aria-current={at === 'own' || undefined}>
            {title('Your reports')}
          </a>
        </nav>
      </header>
      {app && (
        <div className="bar">
          <nav aria-label="Pages">
            {(
              [
                ['', 'Companies'],
                ['decide', open ? `To decide (${open})` : 'To decide'],
                ['report', 'Report for investors'],
              ] as const
            ).map(([path, label]) => (
              <a key={path} href={app.href(path)} aria-current={path === (route === 'company' ? '' : route) ? 'page' : undefined}>
                {label}
              </a>
            ))}
          </nav>
          <label>
            {app.fund.name}, until{' '}
            <select value={app.fund.month} onChange={(event) => setMonth(event.target.value)}>
              {app.fund.months.toReversed().map((m) => (
                <option key={m} value={m}>
                  {short(m)}
                </option>
              ))}
            </select>
          </label>
        </div>
      )}
      <main className={panel ? 'with-source' : ''}>
        {problem && (
          <p className="notice" role="alert">
            {problem}
          </p>
        )}
        {app && current ? (
          <Context value={app}>
            <div className="content" key={`${at} ${route} ${folder}`}>
              {route === 'company' && company ? (
                <CompanyPage company={company} />
              ) : route === 'decide' ? (
                <DecidePage />
              ) : route === 'report' ? (
                <ReportPage version={version} />
              ) : (
                <FundPage took={current.took} reports={current.reports} />
              )}
              {at === 'own' && route === '' && (
                <button type="button" className="second" onClick={() => setOpened((all) => ({ ...all, own: undefined }))}>
                  Open other reports
                </button>
              )}
            </div>
            {panel && (
              <aside className={shown ? 'source asked' : 'source'} aria-label="Where the number comes from">
                <Source shown={panel} />
              </aside>
            )}
          </Context>
        ) : at === 'own' ? (
          <div className="content">
            <OpenPage
              open={(list) => {
                const files = new Files()
                for (const [path, data] of list) files.add(path, data)
                const own = read(files)
                setOpened((all) => ({ ...all, own }))
                setMonth(undefined)
                const { companies }: Fund = JSON.parse(own.page.fund())
                go(companies.length === 1 ? `/own/company/${encodeURIComponent(companies[0]!.folder)}` : '/own')
              }}
            />
          </div>
        ) : (
          !problem && <p>Reading the reports…</p>
        )}
      </main>
      <footer>
        <p>
          The example fund, its companies and their numbers are made up. The numbers of Patricia Industries are from the public reports of Investor AB, which has nothing
          to do with this page. This is a project for research and learning, and no investment advice.{' '}
          <a href="https://github.com/cesarsotovalero/portcopulse">Source code</a>
        </p>
      </footer>
      {tip && (
        <div className="tip" role="status" style={{ left: Math.min(tip.x, innerWidth - 240), top: tip.y }}>
          {tip.text}
        </div>
      )}
    </>
  )
}

const root = createRoot(document.getElementById('root')!)
start()
  .then(() => read(Files.example()))
  .then(
    (first) =>
      root.render(
        <StrictMode>
          <Main first={first} />
        </StrictMode>,
      ),
    (error: unknown) => root.render(<p className="notice">The page could not start: {String(error)}</p>),
  )
