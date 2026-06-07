<script setup lang="ts">
import { AlertTriangle as LucideAlertTriangle, File as LucideFile } from '@lucide/vue'

import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from '@/components/ui/dialog'
import { ScrollArea } from '@/components/ui/scroll-area'
import FileIcon from '@/features/icons/FileIcon.vue'
import type { QueueFile, QueueItem, QueueRepo } from '@/stores/queue'

interface PlanWarning {
  severity: 'warning' | 'danger'
  text: string
}

interface RepoMeta {
  branch: string | null
  offDefault: boolean
}

defineProps<{
  open: boolean
  planCommits: number
  warnings: PlanWarning[]
  pendingPlan: QueueItem[] | null
  pushAfterCommit: boolean
  committing: boolean
  gitDateOf: (item: QueueItem) => string
  planDateLabel: (item: QueueItem) => string
  repoMeta: (path: string) => RepoMeta
  pushTarget: (repo: QueueRepo) => string
  queueFileChanged: (repoPath: string, file: QueueFile) => boolean
}>()

const emit = defineEmits<{
  'update:open': [open: boolean]
  confirm: []
}>()
</script>

<template>
  <Dialog
    :open="open"
    @update:open="emit('update:open', $event)"
  >
    <DialogContent
      :show-close-button="false"
      class="w-[min(94vw,720px)] max-w-none rounded-lg border border-border p-4 shadow-xl sm:max-w-none"
    >
      <DialogTitle class="text-sm font-semibold">
        Confirm {{ planCommits }} backdated commit{{ planCommits === 1 ? '' : 's' }}
      </DialogTitle>
      <DialogDescription class="text-xs text-muted-foreground">
        Review exact files, dates, branches, and push targets before writing commits.
      </DialogDescription>

      <div v-if="warnings.length" class="mt-3 space-y-1">
        <div
          v-for="(warning, i) in warnings"
          :key="i"
          class="flex gap-2 rounded-md border px-2 py-1.5 text-xs"
          :class="warning.severity === 'danger'
            ? 'border-destructive/40 bg-destructive/10 text-destructive'
            : 'border-amber-500/30 bg-amber-500/10 text-amber-300'"
        >
          <LucideAlertTriangle class="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
          <span>{{ warning.text }}</span>
        </div>
      </div>

      <ScrollArea class="my-3 max-h-[55vh]">
        <ul class="space-y-2 pr-2">
          <li
            v-for="(item, idx) in pendingPlan ?? []"
            :key="idx"
            class="rounded-md border border-border p-2 text-xs"
          >
            <div class="flex items-start justify-between gap-3">
              <div class="min-w-0">
                <p class="font-medium">{{ planDateLabel(item) }}</p>
                <p class="mt-0.5 font-mono text-tiny text-muted-foreground">{{ gitDateOf(item) }}</p>
                <p class="mt-1 truncate">{{ item.message }}</p>
              </div>
              <span class="shrink-0 rounded bg-muted px-1.5 py-0.5 text-tiny text-muted-foreground">
                {{ item.repos.length }} repo{{ item.repos.length === 1 ? '' : 's' }}
              </span>
            </div>
            <ul class="mt-2 space-y-2">
              <li
                v-for="repo in item.repos"
                :key="repo.path"
                class="rounded border border-border/70 p-2"
              >
                <div class="flex items-center justify-between gap-2">
                  <span class="flex min-w-0 items-center gap-1.5">
                    <FileIcon name="folder-git" :size="12" />
                    <span class="truncate font-medium">{{ repo.name }}</span>
                  </span>
                  <span
                    class="shrink-0 text-tiny"
                    :class="repoMeta(repo.path).offDefault ? 'text-amber-400' : 'text-muted-foreground'"
                  >
                    {{ repoMeta(repo.path).branch ?? 'detached' }}
                  </span>
                </div>
                <div class="mt-1 flex items-center justify-between gap-2 text-tiny text-muted-foreground">
                  <span>{{ repo.files.length }} file{{ repo.files.length === 1 ? '' : 's' }}</span>
                  <span>{{ pushTarget(repo) }}</span>
                </div>
                <ul class="mt-1 space-y-0.5">
                  <li
                    v-for="file in repo.files"
                    :key="file.path"
                    class="flex min-w-0 items-center gap-1 text-tiny"
                  >
                    <LucideAlertTriangle
                      v-if="queueFileChanged(repo.path, file)"
                      class="size-3 shrink-0 text-amber-400"
                      aria-hidden="true"
                    />
                    <LucideFile v-else class="size-3 shrink-0 text-muted-foreground" aria-hidden="true" />
                    <span class="truncate" :title="file.path">{{ file.path }}</span>
                  </li>
                </ul>
              </li>
            </ul>
          </li>
        </ul>
      </ScrollArea>

      <div class="flex justify-end gap-2">
        <DialogClose as-child>
          <Button variant="outline" size="sm">Cancel</Button>
        </DialogClose>
        <Button size="sm" :disabled="committing" @click="emit('confirm')">
          {{ pushAfterCommit ? `Commit ${planCommits} & push` : `Commit ${planCommits}` }}
        </Button>
      </div>
    </DialogContent>
  </Dialog>
</template>
