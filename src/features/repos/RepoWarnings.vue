<script setup lang="ts">
import {
  CloudOff as LucideCloudOff,
  GitBranch as LucideGitBranch,
  MailWarning as LucideMailWarning,
} from '@lucide/vue'

import type { WorkspaceRepo } from '@/stores/workspace'

defineProps<{
  repo: WorkspaceRepo
  emailMismatch: boolean
}>()
</script>

<template>
  <div class="space-y-1.5 px-2 pt-1.5">
    <div
      v-if="repo.info?.defaultBranch && repo.info.currentBranch && repo.info.currentBranch !== repo.info.defaultBranch"
      class="flex items-start gap-2 rounded-md border border-amber-500/30 bg-amber-500/10 px-2.5 py-1.5"
    >
      <LucideGitBranch class="mt-px size-3.5 shrink-0 text-amber-500" aria-hidden="true" />
      <p class="text-[11px] leading-snug text-amber-300">
        On <span class="font-medium">{{ repo.info.currentBranch }}</span>, not
        <span class="font-medium">{{ repo.info.defaultBranch }}</span>
      </p>
    </div>
    <div
      v-else-if="repo.info && !repo.info.hasRemote"
      class="flex items-start gap-2 rounded-md border border-border bg-muted/40 px-2.5 py-1.5"
    >
      <LucideCloudOff class="mt-px size-3.5 shrink-0 text-muted-foreground" aria-hidden="true" />
      <p class="text-[11px] leading-snug text-muted-foreground">No remote configured.</p>
    </div>
    <div
      v-if="emailMismatch"
      class="flex items-start gap-2 rounded-md border border-amber-500/30 bg-amber-500/10 px-2.5 py-1.5"
    >
      <LucideMailWarning class="mt-px size-3.5 shrink-0 text-amber-500" aria-hidden="true" />
      <p class="text-[11px] leading-snug text-amber-300">
        <span class="font-medium">{{ repo.info?.userEmail }}</span> isn’t a verified GitHub email.
      </p>
    </div>
  </div>
</template>
