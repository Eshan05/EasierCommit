import type { AppError } from '@/types/git'

/** invoke() rejects with the serialized AppError ({ kind, message }). */
export function messageOf(e: unknown): string {
  if (e && typeof e === 'object' && 'message' in e) {
    return String((e as AppError).message)
  }
  return String(e)
}
