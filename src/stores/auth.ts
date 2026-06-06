import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

import {
  authStatus,
  openExternal,
  pollDeviceFlow,
  signOut as apiSignOut,
  startDeviceFlow,
} from '@/lib/tauri'
import type { AppError } from '@/types/git'
import type { DeviceStart, GithubUser } from '@/types/github'

/** invoke() rejects with the serialized AppError ({ kind, message }). */
function messageOf(e: unknown): string {
  if (e && typeof e === 'object' && 'message' in e) {
    return String((e as AppError).message)
  }
  return String(e)
}

export const useAuthStore = defineStore('auth', () => {
  /** True once the initial status check has completed. */
  const ready = ref(false)
  const user = ref<GithubUser | null>(null)
  const signingIn = ref(false)
  /** Set while a Device Flow is in progress (drives the code display). */
  const device = ref<DeviceStart | null>(null)
  const error = ref<string | null>(null)

  const signedIn = computed(() => user.value !== null)

  async function init() {
    try {
      const status = await authStatus()
      user.value = status.user
    } catch (e) {
      error.value = messageOf(e)
    } finally {
      ready.value = true
    }
  }

  async function signIn() {
    error.value = null
    signingIn.value = true
    try {
      const start = await startDeviceFlow()
      device.value = start
      // Convenience: pop the verification page open; ignore if it fails.
      await openExternal(start.verificationUri).catch(() => {})
      const status = await pollDeviceFlow({
        deviceCode: start.deviceCode,
        interval: start.interval,
      })
      user.value = status.user
    } catch (e) {
      error.value = messageOf(e)
    } finally {
      device.value = null
      signingIn.value = false
    }
  }

  async function signOut() {
    try {
      await apiSignOut()
    } finally {
      user.value = null
    }
  }

  return { ready, user, signingIn, device, error, signedIn, init, signIn, signOut }
})
