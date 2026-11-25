<script setup lang="ts">
import { computed, ref } from 'vue'
import { useQueryClient } from '@tanstack/vue-query'
import {
  DateFormatter,
  getLocalTimeZone,
  parseDate,
  type DateValue,
} from '@internationalized/date'
import {
  Calendar as LucideCalendar,
  Clock as LucideClock,
  Plus as LucidePlus,
} from '@lucide/vue'
import { toast } from 'vue-sonner'

import CommitConfirmDialog from '@/features/commit/CommitConfirmDialog.vue'
import CommitQueuePanel from '@/features/commit/CommitQueuePanel.vue'
import FileIcon from '@/features/icons/FileIcon.vue'
import { useWorkspaceStore } from '@/stores/workspace'
import { useComposerStore } from '@/stores/composer'
import { useQueueStore, type QueueFile, type QueueItem, type QueueRepo } from '@/stores/queue'
import { useAuthStore } from '@/stores/auth'
import { backdatedCommit, push } from '@/lib/tauri'
import { messageOf } from '@/lib/errors'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Textarea } from '@/components/ui/textarea'
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from '@/components/ui/input-group'
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { registerShortcutTarget } from '@/features/shortcuts/focusRegistry'
import AdvancedCalendar from '@/components/derived/advanced-calendar/AdvanvedCalendar.vue'

const ws = useWorkspaceStore()
const composer = useComposerStore()
const queue = useQueueStore()
const auth = useAuthStore()
const qc = useQueryClient()

const committing = ref(false)
const result = ref<string | null>(null)
const pushAfterCommit = ref(true)
const messageInput = ref<unknown>(null)

registerShortcutTarget('composer', () => messageInput.value)

const hasDraft = computed(() => currentRepos().length > 0 && composer.message.trim().length > 0)
const canCommit = computed(() => !committing.value && hasDraft.value)

const selectedProjects = computed(() =>
  ws.repos
    .filter((r) => r.selected.length > 0)
    .map((r) => ({
      path: r.path,
      name: r.name,
      count: r.selected.length,
      lastCommitMs: r.info?.lastCommitMs ?? null,
    })),
)

function relTime(ms: number): string {
  const diff = Date.now() - ms
  const m = 60_000, h = 3_600_000, d = 86_400_000, mo = d * 30, y = d * 365
  if (diff < m) return 'just now'

  const years = Math.floor(diff / y)
  const months = Math.floor((diff % y) / mo)
  const days = Math.floor((diff % mo) / d)
  const hours = Math.floor((diff % d) / h)
  const minutes = Math.floor((diff % h) / m)

  const parts: string[] = []
  if (years > 0) parts.push(`${years}Y`)
  if (parts.length === 2) return parts.join(' ')
  if (months > 0) parts.push(`${months}M`)
  if (parts.length === 2) return parts.join(' ')
  if (days > 0) parts.push(`${days}d`)
  if (parts.length === 2) return parts.join(' ')
  if (hours > 0) parts.push(`${hours}h`)
  if (parts.length === 2) return parts.join(' ')
  if (minutes > 0) parts.push(`${minutes}m`)

  return parts.slice(0, 2).join(' ')
}
const dfAbs = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' })
const absTime = (ms: number) => dfAbs.format(new Date(ms))

const calendarDate = computed<DateValue>({
  get: () => parseDate(composer.date),
  set: (v) => composer.setDate(v.toString()),
})

const df = new DateFormatter(navigator.language || 'en-US', { dateStyle: 'long' })
const dateLabel = computed(() =>
  df.format(parseDate(composer.date).toDate(getLocalTimeZone())),
)

function pad(n: number): string {
  return String(n).padStart(2, '0')
}

function setCurrentTime() {
  const now = new Date()
  composer.time = `${pad(now.getHours())}:${pad(now.getMinutes())}:${pad(now.getSeconds())}`
}

function toGitDate(local: string): string {
  const d = new Date(local)
  const offMin = -d.getTimezoneOffset()
  const sign = offMin >= 0 ? '+' : '-'
  const abs = Math.abs(offMin)
  const offset = `${sign}${pad(Math.floor(abs / 60))}:${pad(abs % 60)}`
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}${offset}`
}

function snapshotFile(ch: {
  path: string
  mtimeMs: number | null
  additions: number
  deletions: number
  indexStatus: string
  worktreeStatus: string
  staged: boolean
  untracked: boolean
}): QueueFile {
  return {
    path: ch.path,
    mtimeMs: ch.mtimeMs,
    additions: ch.additions,
    deletions: ch.deletions,
    indexStatus: ch.indexStatus,
    worktreeStatus: ch.worktreeStatus,
    staged: ch.staged,
    untracked: ch.untracked,
  }
}

function currentRepos(): QueueRepo[] {
  return ws.repos
    .map((r) => {
      const changes = new Map((r.info?.changes ?? []).map((ch) => [ch.path, ch]))
      const files = r.selected
        .filter((path) => queue.queuedForFile(r.path, path).length === 0)
        .map((path) => changes.get(path))
        .filter((ch): ch is NonNullable<typeof ch> => !!ch)
        .map(snapshotFile)
      return files.length ? { path: r.path, name: r.name, files } : null
    })
    .filter((repo): repo is QueueRepo => !!repo)
}

function addToQueue() {
  const repos = currentRepos()
  if (!repos.length || !composer.message.trim()) return
  queue.add({ date: composer.date, time: composer.time, message: composer.message.trim(), repos })
  const fileCount = repos.reduce((n, repo) => n + repo.files.length, 0)
  toast.success('Queued commit', {
    description: `${fileCount} file${fileCount === 1 ? '' : 's'} across ${repos.length} repo${repos.length === 1 ? '' : 's'}.`,
  })
  ws.clearSelection()
  composer.message = ''
}

const pendingPlan = ref<QueueItem[] | null>(null)
const pendingSource = ref<'single' | 'queue'>('single')
const confirmOpen = computed({
  get: () => pendingPlan.value !== null,
  set: (v) => { if (!v) pendingPlan.value = null },
})

function requestCommit() {
  const repos = currentRepos()
  if (!repos.length || !composer.message.trim()) return
  pendingSource.value = 'single'
  pendingPlan.value = [
    { id: 'now', date: composer.date, time: composer.time, message: composer.message.trim(), repos },
  ]
}

function requestRunQueue() {
  if (!queue.items.length) return
  pendingSource.value = 'queue'
  pendingPlan.value = queue.items.map((item) => ({
    ...item,
    repos: item.repos.map((repo) => ({
      ...repo,
      files: [...repo.files],
    })),
  }))
}

const planCommits = computed(() =>
  (pendingPlan.value ?? []).reduce((n, item) => n + item.repos.length, 0),
)

function gitDateOf(item: QueueItem): string {
  return toGitDate(`${item.date}T${item.time}`)
}

function msOf(item: QueueItem): number {
  return new Date(`${item.date}T${item.time}`).getTime()
}

const dfPlan = new Intl.DateTimeFormat(undefined, {
  weekday: 'short', year: 'numeric', month: 'short', day: 'numeric',
})
function planDateLabel(item: QueueItem): string {
  return `${dfPlan.format(parseDate(item.date).toDate(getLocalTimeZone()))} · ${item.time}`
}

function repoMeta(path: string) {
  const r = ws.repos.find((x) => x.path === path)
  const branch = r?.info?.currentBranch ?? null
  const def = r?.info?.defaultBranch ?? null
  return {
    branch,
    offDefault: !!branch && !!def && branch !== def,
    hasRemote: !!r?.info?.hasRemote,
    remoteUrl: r?.info?.remoteUrl ?? null,
    firstCommitMs: r?.info?.firstCommitMs ?? null,
  }
}

function pushTarget(repo: QueueRepo): string {
  if (!pushAfterCommit.value) return 'Commit only'
  const meta = repoMeta(repo.path)
  if (!meta.hasRemote) return 'No remote'
  return meta.remoteUrl ?? 'Configured remote'
}

function currentChange(repoPath: string, filePath: string) {
  const repo = ws.repos.find((r) => r.path === repoPath)
  return repo?.info?.changes.find((ch) => ch.path === filePath) ?? null
}

function queueFileChanged(repoPath: string, file: QueueFile): boolean {
  const current = currentChange(repoPath, file.path)
  if (!current) return true
  return (
    current.mtimeMs !== file.mtimeMs ||
    current.additions !== file.additions ||
    current.deletions !== file.deletions ||
    current.indexStatus !== file.indexStatus ||
    current.worktreeStatus !== file.worktreeStatus
  )
}

const planWarnings = computed(() => {
  const warnings: { severity: 'warning' | 'danger'; text: string }[] = []
  const plan = pendingPlan.value ?? []
  const accountYear = auth.user?.createdYear ?? null

  for (const item of plan) {
    const ms = msOf(item)
    if (Number.isFinite(ms) && ms > Date.now()) {
      warnings.push({ severity: 'danger', text: `${planDateLabel(item)} is in the future.` })
    }
    if (accountYear && Number(item.date.slice(0, 4)) < accountYear) {
      warnings.push({
        severity: 'warning',
        text: `${planDateLabel(item)} is before the GitHub account creation year (${accountYear}).`,
      })
    }
    for (const repo of item.repos) {
      const meta = repoMeta(repo.path)
      if (meta.firstCommitMs != null && Number.isFinite(ms) && ms < meta.firstCommitMs) {
        warnings.push({
          severity: 'warning',
          text: `${repo.name}: commit date is before the repo's first reachable commit (${absTime(meta.firstCommitMs)}).`,
        })
      }
      const planned = new Set(repo.files.map((file) => file.path))
      const liveRepo = ws.repos.find((r) => r.path === repo.path)
      const stagedOutside = (liveRepo?.info?.changes ?? []).filter((ch) => ch.staged && !planned.has(ch.path))
      if (stagedOutside.length) {
        warnings.push({
          severity: 'warning',
          text: `${repo.name}: ${stagedOutside.length} already-staged file${stagedOutside.length === 1 ? '' : 's'} outside this plan.`,
        })
      }
      const changed = repo.files.filter((file) => queueFileChanged(repo.path, file))
      if (changed.length) {
        warnings.push({
          severity: 'danger',
          text: `${repo.name}: ${changed.length} queued file${changed.length === 1 ? '' : 's'} changed since queuing.`,
        })
      }
    }
  }

  return warnings
})

async function confirmRun() {
  const plan = pendingPlan.value
  if (!plan) return
  const source = pendingSource.value
  pendingPlan.value = null
  committing.value = true
  result.value = null
  const affected = new Set<string>()
  const errors: string[] = []
  let commits = 0

  try {
    for (const item of plan) {
      const date = gitDateOf(item)
      for (const repo of item.repos) {
        try {
          await backdatedCommit({
            repo: repo.path,
            files: repo.files.map((file) => file.path),
            message: item.message,
            date,
          })
          affected.add(repo.path)
          commits++
        } catch (e) {
          errors.push(`${repo.name}: ${messageOf(e)}`)
        }
      }
    }

    if (pushAfterCommit.value) {
      for (const path of affected) {
        const r = ws.repos.find((x) => x.path === path)
        if (r?.info?.hasRemote) {
          try {
            await push({ repo: path })
          } catch (e) {
            errors.push(`push ${r.name}: ${messageOf(e)}`)
          }
        }
      }
    }

    const affectedPaths = [...affected]
    await Promise.all(affectedPaths.map((p) => ws.rescan(p)))

    const invalidations = affectedPaths.map((p) =>
      qc.invalidateQueries({ queryKey: ['commitLog', p] }),
    )
    if (pushAfterCommit.value) {
      invalidations.push(qc.invalidateQueries({ queryKey: ['contributions'] }))
    }
    await Promise.all(invalidations)

    if (source === 'queue' && errors.length === 0) queue.clear()
    else if (source === 'single') { ws.clearSelection(); composer.message = '' }

    const suffix = pushAfterCommit.value ? ' & pushed' : ''
    if (commits === 0) {
      result.value = errors[0] ?? 'No commits were made.'
      toast.error('No commits were made', { description: errors[0] })
    } else if (errors.length) {
      result.value = `${commits} commit(s) done, ${errors.length} error(s): ${errors[0]}`
      toast.warning('Committed with errors', { description: result.value })
    } else {
      result.value = `Committed${suffix} ${commits}× across ${affected.size} repo${affected.size === 1 ? '' : 's'}.`
      toast.success(pushAfterCommit.value ? 'Committed and pushed' : 'Committed', { description: result.value })
    }
  } finally {
    committing.value = false
  }
}

function onMsgKey(e: KeyboardEvent) {
  if (!(e.ctrlKey || e.metaKey) || e.key !== 'Enter') return
  if (e.shiftKey && hasDraft.value && !committing.value) {
    e.preventDefault()
    addToQueue()
    return
  }
  if (canCommit.value) {
    e.preventDefault()
    requestCommit()
  }
}
</script>
<template>
  <Card class="gap-0 overflow-hidden">
    <CardHeader class="pb-3">
      <CardTitle>Backdated commit</CardTitle>
      <CardDescription class="text-xs">Select a date and time for your commit, or click a point on graph to set the
        date.</CardDescription>
    </CardHeader>
    <CardContent class="space-y-2 px-3 pb-3">
      <Popover>
        <PopoverTrigger as-child>
          <Button variant="outline" class="h-6 w-full justify-start gap-1.5 font-normal" title="Choose commit date">
            <LucideCalendar class="-ms-0.5 size-3 shrink-0 opacity-70" />
            <span class="text-xs">{{ dateLabel }}</span>
          </Button>
        </PopoverTrigger>
        <PopoverContent class="w-auto p-0" align="start">
          <AdvancedCalendar v-model="calendarDate" />
        </PopoverContent>
      </Popover>
      <InputGroup class="h-6">
        <InputGroupInput
          v-model="composer.time"
          class="time-input text-xs! placeholder:text-xs"
          type="time"
          step="1" />
        <InputGroupAddon>
          <LucideClock class="size-3 shrink-0 text-muted-foreground" />
        </InputGroupAddon>
        <InputGroupAddon align="inline-end">
          <button
            type="button"
            class="rounded px-1 text-xs font-normal text-muted-foreground transition-colors hover:bg-accent hover:text-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
            title="Use current time"
            @click="setCurrentTime">IST</button>
        </InputGroupAddon>
      </InputGroup>
      <!-- <label class="block text-xs text-muted-foreground">Message</label> -->
      <Textarea
        ref="messageInput"
        v-model="composer.message"
        rows="3"
        placeholder="Commit message"
        class="w-full resize-none rounded-md border border-border bg-background px-2 py-1.5 text-xs! placeholder:text-xs"
        @keydown="onMsgKey" />
      <div class="flex items-center justify-between gap-2 text-xs text-muted-foreground">
        <span>
          {{ ws.totalSelected }} file{{ ws.totalSelected === 1 ? '' : 's' }} selected across {{ ws.repos.length }}
          repo{{ ws.repos.length === 1 ? '' : 's' }}. </span>
        <label class="flex shrink-0 items-center gap-1.5" title="Turn off to create local commits without pushing.">
          <Checkbox
            :model-value="pushAfterCommit"
            class="size-3.5"
            @update:model-value="pushAfterCommit = Boolean($event)" />
          <span>Push</span>
        </label>
      </div>
      <div v-if="selectedProjects.length" class="space-y-1 rounded-md border border-border bg-muted/30 p-2">
        <p class="text-tiny font-medium text-muted-foreground">Committing to</p>
        <div v-for="p in selectedProjects" :key="p.path" class="flex items-center justify-between gap-2 text-xs">
          <span class="flex min-w-0 items-center gap-1.5">
            <FileIcon name="folder-git" :size="13" />
            <span class="truncate">{{ p.name }}</span>
            <span class="ms-1 inline-flex shrink-0 items-center gap-0.5 text-muted-foreground/70">
              {{ p.count }}
              <FileIcon name="file" :size="12" />
            </span>
          </span>
          <span
            v-if="p.lastCommitMs != null"
            class="shrink-0 text-tiny text-muted-foreground"
            :title="`Last commit: ${absTime(p.lastCommitMs)}`">Last: {{ relTime(p.lastCommitMs) }}</span>
          <span v-else class="shrink-0 text-tiny text-muted-foreground/70">No commits yet</span>
        </div>
      </div>
      <p v-if="ws.offDefaultBranch.length > 0" class="rounded bg-amber-500/10 px-2 py-1 text-tiny text-amber-400">
        {{ ws.offDefaultBranch.length }} selected repo(s) are on a non-default branch.
      </p>
    </CardContent>
    <CardFooter class="@container flex-col items-stretch gap-3">
      <div class="flex flex-col gap-1 @2xs:flex-row">
        <Button
          variant="outline"
          class="h-7 flex-1"
          :disabled="committing || !hasDraft"
          title="Queue this draft (Ctrl+Shift+Enter)"
          @click="addToQueue">
          <LucidePlus class="size-3.5" /> Queue
        </Button>
        <Button class="h-7 flex-1" :disabled="!canCommit"
          :title="pushAfterCommit ? 'Commit and push now' : 'Commit locally now'" @click="requestCommit">
          {{ committing ? 'Working…' : pushAfterCommit ? 'Commit & Push' : 'Commit' }}
        </Button>
      </div>
      <!-- <p v-if="result" class="text-xs text-muted-foreground">{{ result }}</p> -->
    </CardFooter>
  </Card>
  <CommitQueuePanel
    :committing="committing"
    :push-after-commit="pushAfterCommit"
    :plan-date-label="planDateLabel"
    :queue-file-changed="queueFileChanged"
    @run="requestRunQueue" />
  <CommitConfirmDialog
    v-model:open="confirmOpen"
    :plan-commits="planCommits"
    :warnings="planWarnings"
    :pending-plan="pendingPlan"
    :push-after-commit="pushAfterCommit"
    :committing="committing"
    :git-date-of="gitDateOf"
    :plan-date-label="planDateLabel"
    :repo-meta="repoMeta"
    :push-target="pushTarget"
    :queue-file-changed="queueFileChanged"
    @confirm="confirmRun" />
</template>
<style scoped>
:deep(.time-input::-webkit-calendar-picker-indicator) {
  display: none;
}
:deep(.time-input::-webkit-inner-spin-button),
:deep(.time-input::-webkit-clear-button) {
  display: none;
  -webkit-appearance: none;
}
</style>
