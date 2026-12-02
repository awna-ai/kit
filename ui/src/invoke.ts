import { invoke as tauriInvoke } from '@tauri-apps/api/core'
import type { InvokeArgs, InvokeOptions } from '@tauri-apps/api/core'

export type Invoke = <T>(command: string, args?: InvokeArgs, options?: InvokeOptions) => Promise<T>

/** The error payload a command rejects with: a numeric status and a message or null. */
export interface ApiErrorPayload { status: number; message: string | null }

export function isApiErrorPayload(value: unknown): value is ApiErrorPayload {
  if (value === null || typeof value !== 'object' || Array.isArray(value)) return false
  if (!Object.hasOwn(value, 'status') || !Object.hasOwn(value, 'message')) return false
  const { status, message } = value as Record<string, unknown>
  return typeof status === 'number' && Number.isInteger(status) && status >= 100 && status <= 599
    && (typeof message === 'string' || message === null)
}

export class ApiError extends Error {
  readonly name = 'ApiError'
  readonly status: number
  readonly command: string
  readonly serverMessage: string | undefined

  constructor(status: number, command: string, serverMessage?: string) {
    super(`${command} failed (${status})` + (serverMessage ? `: ${serverMessage}` : ''))
    this.status = status
    this.command = command
    this.serverMessage = serverMessage
  }
}

export interface CallEvents { call: string; settled: string }
export interface CreateCallOptions { invoke?: Invoke; events?: CallEvents }
export type Call = <T>(command: string, args?: InvokeArgs, options?: InvokeOptions) => Promise<T>

export function createCall(options: CreateCallOptions = {}): Call {
  const { invoke = tauriInvoke, events } = options
  if (events && (!events.call || !events.settled || events.call === events.settled)) {
    throw new TypeError('Call event names must be non-empty and differ')
  }
  let counter = 0
  return async <T>(command: string, args?: InvokeArgs, options?: InvokeOptions): Promise<T> => {
    const id = ++counter
    const dispatch = (name: string) => {
      if (typeof globalThis.dispatchEvent === 'function') {
        globalThis.dispatchEvent(new CustomEvent(name, { detail: { id } }))
      }
    }
    if (events) dispatch(events.call)
    try {
      return await invoke<T>(command, args, options)
    } catch (reason) {
      if (isApiErrorPayload(reason)) throw new ApiError(reason.status, command, reason.message ?? undefined)
      throw reason
    } finally {
      if (events) dispatch(events.settled)
    }
  }
}
