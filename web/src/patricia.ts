/** The files of the folder patricia, as text. They are loaded only when somebody opens that fund. */
export default import.meta.glob<string>('../../patricia/**/*.{toml,json}', { query: '?raw', import: 'default', eager: true })
