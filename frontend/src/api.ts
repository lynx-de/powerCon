// The window's only way into the app: every action is a command of the registry (Session::run).
// Components never call invoke themselves.
import { invoke } from '@tauri-apps/api/core'

export function run<T = unknown> (id: string, params: unknown = null): Promise<T> {
  return invoke<T>('run', { id, params })
}
