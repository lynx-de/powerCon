// The window's only way into the app: every action is a command of the registry (Session::run).
// Components never call invoke themselves.
import { invoke } from '@tauri-apps/api/core'
import type { AppError, SystemLook } from './types'

export function toAppError (e: unknown): AppError {
  return typeof e === 'object' && e !== null && 'code' in e ? e as AppError : { code: 'internal', args: {}, message: String(e) }
}

/** Rejects with an `AppError`. */
export async function run<T = unknown> (id: string, params: unknown = null): Promise<T> {
  try { return await invoke<T>('run', { id, params }) } catch (e) { throw toAppError(e) }
}

/** Font, accent and light/dark of the system. */
export function appearance (): Promise<SystemLook | null> {
  return invoke<SystemLook | null>('appearance')
}
