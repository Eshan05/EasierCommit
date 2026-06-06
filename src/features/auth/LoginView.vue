<script setup lang="ts">
import { useAuthStore } from '@/stores/auth'
import { openExternal } from '@/lib/tauri'

const auth = useAuthStore()

async function copyCode() {
  if (auth.device) {
    await navigator.clipboard.writeText(auth.device.userCode).catch(() => {})
  }
}
</script>

<template>
  <div class="flex min-h-screen items-center justify-center bg-background p-6">
    <div class="w-full max-w-md rounded-xl border border-border bg-card p-8 shadow-sm">
      <div class="mb-6 text-center">
        <h1 class="text-2xl font-semibold tracking-tight">EasierCommit</h1>
        <p class="mt-1 text-sm text-muted-foreground">
          Sign in with GitHub to see your contribution graph.
        </p>
      </div>

      <!-- Idle / ready to sign in -->
      <template v-if="!auth.signingIn">
        <button
          class="flex w-full items-center justify-center gap-2 rounded-lg bg-primary px-4 py-2.5 text-sm font-medium text-primary-foreground transition hover:opacity-90"
          @click="auth.signIn()"
        >
          <svg width="18" height="18" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
            <path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z" />
          </svg>
          Sign in with GitHub
        </button>
        <p
          v-if="auth.error"
          class="mt-4 rounded-md bg-destructive/10 px-3 py-2 text-sm text-destructive"
        >
          {{ auth.error }}
        </p>
      </template>

      <!-- Device flow in progress -->
      <template v-else>
        <div class="text-center">
          <p class="text-sm text-muted-foreground">Enter this code on GitHub:</p>
          <div class="my-4 flex items-center justify-center gap-2">
            <code
              class="rounded-lg border border-border bg-muted px-4 py-2 text-2xl font-semibold tracking-[0.3em]"
            >
              {{ auth.device?.userCode ?? '········' }}
            </code>
            <button
              class="rounded-md border border-border px-2 py-2 text-xs text-muted-foreground hover:bg-accent disabled:opacity-50"
              :disabled="!auth.device"
              title="Copy code"
              @click="copyCode"
            >
              Copy
            </button>
          </div>
          <button
            v-if="auth.device"
            class="text-sm text-primary underline-offset-4 hover:underline"
            @click="openExternal(auth.device.verificationUri)"
          >
            Open {{ auth.device.verificationUri }}
          </button>
          <div class="mt-6 flex items-center justify-center gap-2 text-sm text-muted-foreground">
            <span
              class="h-3 w-3 animate-spin rounded-full border-2 border-muted-foreground border-t-transparent"
            />
            Waiting for authorization…
          </div>
        </div>
      </template>
    </div>
  </div>
</template>
