// Made-up answers for the Vite dev server and browser checks (no Tauri); nothing here is used inside the app.
import { mockIPC } from '@tauri-apps/api/mocks'

export function installMock () {
  mockIPC((cmd, args) => {
    const id = (args as { id?: string } | undefined)?.id
    if (cmd === 'run' && id === 'app.version') return '0.0.0'
    throw new Error(`no mock for ${cmd} ${id ?? ''}`)
  })
}
