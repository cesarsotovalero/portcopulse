import { useState } from 'react'

/** The path from the folder of the fund: "company/2026-11.xlsx". */
export function inside(path: string): string {
  const parts = path.split('/').filter(Boolean)
  const name = parts.at(-1)!
  if (name === 'fund.toml' || name === 'decisions.toml') return name
  return parts.length > 1 ? parts.slice(-2).join('/') : `Company/${name}`
}

const READ = /\.(xlsx|xlsb|xls|pdf|json|toml)$/i

async function walk(entry: FileSystemEntry): Promise<[string, File][]> {
  if (entry.isFile) {
    const file = await new Promise<File>((done, fail) => (entry as FileSystemFileEntry).file(done, fail))
    return [[entry.fullPath, file]]
  }
  const reader = (entry as FileSystemDirectoryEntry).createReader()
  const found: [string, File][] = []
  // A folder is read in parts of a hundred files.
  for (;;) {
    const part = await new Promise<FileSystemEntry[]>((done, fail) => reader.readEntries(done, fail))
    if (!part.length) return found
    for (const inner of part) found.push(...(await walk(inner)))
  }
}

export function OpenPage({ open }: { open: (files: [string, Uint8Array][]) => void }) {
  const [state, setState] = useState<string>()
  const [over, setOver] = useState(false)
  const take = async (list: [string, File][]) => {
    const files = list.filter(([path]) => READ.test(path) && !/(^|\/)[.~]/.test(path))
    if (!files.length) return setState('There is no Excel or PDF file in it.')
    setState(`Reading ${files.length} files…`)
    try {
      open(await Promise.all(files.map(async ([path, file]): Promise<[string, Uint8Array]> => [inside(path), new Uint8Array(await file.arrayBuffer())])))
    } catch (error) {
      setState(error instanceof Error ? error.message : String(error))
    }
  }
  const pick = (list: FileList | null) => take(Array.from(list ?? [], (file) => [file.webkitRelativePath || file.name, file]))
  return (
    <>
      <div className="lead">
        <h1>Open your own reports</h1>
        <p>Try one Excel or PDF report, or a folder with many. The files stay in this browser and are sent nowhere.</p>
      </div>
      <div
        className={`drop${over ? ' over' : ''}`}
        onDragOver={(event) => {
          event.preventDefault()
          setOver(true)
        }}
        onDragLeave={() => setOver(false)}
        onDrop={(event) => {
          event.preventDefault()
          setOver(false)
          const entries = Array.from(event.dataTransfer.items, (item) => item.webkitGetAsEntry()).filter((e) => e !== null)
          void Promise.all(entries.map(walk)).then((found) => take(found.flat()))
        }}
      >
        <p>Drop files or a folder here</p>
        <label className="button">
          Choose files
          <input type="file" multiple accept=".xlsx,.xlsb,.xls,.pdf,.json,.toml" onChange={(event) => void pick(event.target.files)} />
        </label>
        <label className="button second">
          Choose a folder
          <input type="file" ref={(input) => input?.setAttribute('webkitdirectory', '')} onChange={(event) => void pick(event.target.files)} />
        </label>
        {state && <p role="status">{state}</p>}
      </div>
      <section>
        <h2>A folder for a whole fund</h2>
        <p>
          Each company has a folder with its reports. <code>fund.toml</code> says what no report says: what was paid, the limits of the loans, and the multiples of
          listed peers. Without it, you still see the numbers of each report.
        </p>
        <pre>{`fund.toml
decisions.toml
tallmora-gjuteri/2026-10.xlsx
tallmora-gjuteri/2026-11.xlsx
klarsund-kliniker/2026-11.pdf`}</pre>
        <p>
          <a href="https://github.com/cesarsotovalero/portcopulse/blob/main/docs/fund.md">How to write fund.toml</a>
        </p>
      </section>
    </>
  )
}
