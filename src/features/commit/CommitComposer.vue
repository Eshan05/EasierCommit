<script setup lang="ts">
import { computed, ref } from 'vue'
import { useQueryClient } from '@tanstack/vue-query'
import {
  DateFormatter,
  getLocalTimeZone,
  parseDate,
  type DateValue,
} from '@internationalized/date'
import { LucideCalendar, LucideClock, LucideGitCommit, LucidePlus, LucideX, LucideFile, LucideGitBranch } from 'lucide-vue-next'
import {
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogOverlay,
  DialogPortal,
  DialogRoot,
  DialogTitle,
} from 'reka-ui'

import FileIcon from '@/features/icons/FileIcon.vue'
import { useWorkspaceStore } from '@/stores/workspace'
import { useComposerStore } from '@/stores/composer'
import { useQueueStore, type QueueItem, type QueueRepo } from '@/stores/queue'
import { backdatedCommit, push } from '@/lib/tauri'
import { messageOf } from '@/lib/errors'
import { Button } from '@/components/ui/button'
import { Textarea } from '@/components/ui/textarea'
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@/components/ui/input-group";
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { ScrollArea } from '@/components/ui/scroll-area'
import AdvancedCalendar from '@/components/derived/advanced-calendar/AdvanvedCalendar.vue'

const ws = useWorkspaceStore()
const composer = useComposerStore()
const queue = useQueueStore()
const qc = useQueryClient()

const committing = ref(false)
const result = ref<string | null>(null)

const hasDraft = computed(() => ws.totalSelected > 0 && composer.message.trim().length > 0)
const canCommit = computed(() => !committing.value && hasDraft.value)
const canRunQueue = computed(() => !committing.value && queue.items.length > 0)

// Per-project summary shown once files are selected: how long since each
// project's last commit (so you can sanity-check the backdated date).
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

// Calendar binds a DateValue; the store keeps a "YYYY-MM-DD" string.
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

/** Convert the local "YYYY-MM-DDTHH:mm:ss" draft into a git date WITH local
 *  offset, so the commit lands on the intended calendar day in any timezone. */
function toGitDate(local: string): string {
  const d = new Date(local)
  const offMin = -d.getTimezoneOffset()
  const sign = offMin >= 0 ? '+' : '-'
  const abs = Math.abs(offMin)
  const offset = `${sign}${pad(Math.floor(abs / 60))}:${pad(abs % 60)}`
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}${offset}`
}

// ── Queue + dry-run confirm ──
/** Snapshot the current selection across repos as queue-repo entries. */
function currentRepos(): QueueRepo[] {
  return ws.repos
    .filter((r) => r.selected.length > 0)
    .map((r) => ({ path: r.path, name: r.name, files: [...r.selected] }))
}

function addToQueue() {
  const repos = currentRepos()
  if (!repos.length || !composer.message.trim()) return
  queue.add({ date: composer.date, time: composer.time, message: composer.message.trim(), repos })
  ws.clearSelection()
  composer.message = ''
}

// The plan awaiting confirmation, and where it came from (so we clear the right
// thing afterwards). Non-null ⇒ the dry-run dialog is open.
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
  pendingPlan.value = [...queue.items]
}

const planCommits = computed(() =>
  (pendingPlan.value ?? []).reduce((n, i) => n + i.repos.length, 0),
)

/** git date (with local offset) an item will commit at. */
function gitDateOf(item: QueueItem): string {
  return toGitDate(`${item.date}T${item.time}`)
}
const dfPlan = new Intl.DateTimeFormat(undefined, {
  weekday: 'short', year: 'numeric', month: 'short', day: 'numeric',
})
function planDateLabel(item: QueueItem): string {
  return `${dfPlan.format(parseDate(item.date).toDate(getLocalTimeZone()))} · ${item.time}`
}
/** Current branch + whether it's off the contribution-counting default. */
function repoMeta(path: string): { branch: string | null; offDefault: boolean } {
  const r = ws.repos.find((x) => x.path === path)
  const branch = r?.info?.currentBranch ?? null
  const def = r?.info?.defaultBranch ?? null
  return { branch, offDefault: !!branch && !!def && branch !== def }
}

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
          await backdatedCommit({ repo: repo.path, files: repo.files, message: item.message, date })
          affected.add(repo.path)
          commits++
        } catch (e) {
          errors.push(`${repo.name}: ${messageOf(e)}`)
        }
      }
    }
    // Push each affected repo once (only those with a remote).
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
    await Promise.all([...affected].map((p) => ws.rescan(p)))
    await qc.invalidateQueries({ queryKey: ['contributions'] })

    if (source === 'queue') queue.clear()
    else { ws.clearSelection(); composer.message = '' }

    if (commits === 0) result.value = errors[0] ?? 'No commits were made.'
    else if (errors.length) result.value = `${commits} commit(s) done, ${errors.length} error(s): ${errors[0]}`
    else result.value = `Committed ${commits}× & pushed across ${affected.size} repo${affected.size === 1 ? '' : 's'}.`
  } finally {
    committing.value = false
  }
}

// Ctrl/Cmd+Enter in the message field opens the commit confirm (you need a message anyway).
function onMsgKey(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && e.key === 'Enter' && canCommit.value) {
    e.preventDefault()
    requestCommit()
  }
}
</script>
<template>
  <Card class="gap-0 overflow-hidden">
    <CardHeader class="pb-3">
      <CardTitle>Backdated commit</CardTitle>
      <CardDescription class="text-xs">Select a date and time for your commit, or click a point on graph to set the date
      </CardDescription>
    </CardHeader>
    <CardContent class="space-y-2 pb-3 px-3">
      <Popover>
        <PopoverTrigger as-child>
          <Button variant="outline" class="w-full justify-start gap-1.5 h-6 font-normal">
            <LucideCalendar class="size-3 shrink-0 opacity-70 -ms-0.5" />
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
            @click="setCurrentTime"> IST </button>
        </InputGroupAddon>
      </InputGroup>
      <label class="block text-xs text-muted-foreground">Message</label>
      <Textarea
        v-model="composer.message"
        rows="3"
        placeholder="Commit message  (Ctrl+Enter to commit)"
        class="w-full resize-none rounded-md border placeholder:text-xs border-border bg-background px-2 py-1.5 text-xs!"
        @keydown="onMsgKey" />
      <p class="text-xs text-muted-foreground">
        {{ ws.totalSelected }} file{{ ws.totalSelected === 1 ? '' : 's' }} selected across {{ ws.repos.length }}
        repo{{ ws.repos.length === 1 ? '' : 's' }}.
      </p>
      <!-- Per-project last-commit recency, shown once files are selected. -->
      <div
        v-if="selectedProjects.length"
        class="space-y-1 rounded-md border border-border bg-muted/30 p-2">
        <p class="text-tiny font-medium text-muted-foreground">Committing to</p>
        <div
          v-for="p in selectedProjects"
          :key="p.path"
          class="flex items-center justify-between gap-2 text-xs">
          <span class="flex min-w-0 items-center gap-1.5">
            <FileIcon name="folder-git" :size="13" />
            <span class="truncate">{{ p.name }}</span>
            <span class="shrink-0 text-muted-foreground/70">· <span class="inline-flex gap-0.5 ms-1 items-center">
                {{ p.count }}
                <FileIcon name="file" :size="12" />
              </span></span>
          </span>
          <span
            v-if="p.lastCommitMs != null"
            class="shrink-0 text-muted-foreground text-tiny"
            :title="`Last commit: ${absTime(p.lastCommitMs)}`"> Last: {{ relTime(p.lastCommitMs) }}
          </span>
          <span v-else class="shrink-0 text-muted-foreground/70 text-tiny">No commits yet</span>
        </div>
      </div>
      <p v-if="ws.offDefaultBranch.length > 0" class="rounded bg-amber-500/10 px-2 py-1 text-tiny text-amber-400">
        {{ ws.offDefaultBranch.length }} selected repo(s) are on a non-default branch
      </p>
    </CardContent>
    <CardFooter class="@container flex-col items-stretch gap-3">
      <div class="flex flex-col gap-1 @2xs:flex-row">
        <Button
          variant="outline"
          class="flex-1 h-7"
          :disabled="committing || !hasDraft"
          title="Stage this as a queued commit"
          @click="addToQueue">
          <LucidePlus class="size-3.5" /> Queue
        </Button>
        <Button class="flex-1 h-7" :disabled="!canCommit" @click="requestCommit">
          {{ committing ? 'Working…' : 'Commit & Push' }}
        </Button>
      </div>
      <!-- Staged queue -->
      <p v-if="result" class="text-xs text-muted-foreground">{{ result }}</p>
    </CardFooter>
  </Card>
  <div v-if="queue.items.length" class="space-y-2 rounded-md p-1 mt-2">
    <div class="flex items-center justify-between">
      <span class="text-tiny flex items-center gap-1 font-medium text-muted-foreground"> Queue ·
        {{ queue.totalCommits }}
        <LucideGitCommit class="size-3.5" />
      </span>
      <button class="text-tiny text-muted-foreground hover:text-foreground" @click="queue.clear()">Clear</button>
    </div>
    <ScrollArea class="max-h-40">
      <ul class="space-y-1">
        <li
          v-for="item in queue.items"
          :key="item.id"
          class="flex items-start gap-2 rounded p-1 text-xs hover:bg-accent/40">
          <div class="min-w-0 flex-1">
            <p class="truncate font-medium">{{ item.message }}</p>
            <div class="truncate text-tiny text-muted-foreground">
              <span class="flex items-center gap-1">
                <LucideCalendar class="size-2.5" />{{ planDateLabel(item) }}
              </span>
              <span class="flex items-center gap-1">
                <LucideGitBranch class="size-2.5" />{{item.repos.map((r) => r.name).join(', ')}} ·
                {{item.repos.reduce((n, r) => n + r.files.length, 0)}}
                <LucideFile class="size-2.5" />
              </span>
            </div>
          </div>
          <button
            class="shrink-0 rounded p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground"
            title="Remove from queue"
            @click="queue.remove(item.id)">
            <LucideX class="size-3.5" />
          </button>
        </li>
      </ul>
    </ScrollArea>
    <Button class="w-full" size="xs" :disabled="!canRunQueue" @click="requestRunQueue">
      {{ committing ? 'Running…' : `Commit + Push (${queue.totalCommits})` }}
    </Button>
  </div>
  <!-- Dry-run confirmation (gates both single commits and queue runs) -->
  <DialogRoot v-model:open="confirmOpen">
    <DialogPortal>
      <DialogOverlay
        class="fixed inset-0 z-50 bg-black/50 data-[state=open]:animate-in data-[state=open]:fade-in-0" />
      <DialogContent
        class="fixed left-1/2 top-1/2 z-50 w-[min(92vw,440px)] -translate-x-1/2 -translate-y-1/2 rounded-lg border border-border bg-popover p-4 text-popover-foreground shadow-xl focus:outline-none data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=open]:zoom-in-95">
        <DialogTitle class="text-sm font-semibold"> Confirm {{ planCommits }} backdated
          commit{{ planCommits === 1 ? '' : 's' }}
        </DialogTitle>
        <DialogDescription class="text-xs text-muted-foreground"> Review the dates and branches below.
        </DialogDescription>
        <ScrollArea class="my-3 max-h-72">
          <ul class="space-y-2 pr-2">
            <li
              v-for="(item, idx) in pendingPlan ?? []"
              :key="idx"
              class="rounded-md border border-border p-2 text-xs">
              <p class="font-medium">{{ planDateLabel(item) }}</p>
              <p class="mt-0.5 font-mono text-tiny text-muted-foreground">{{ gitDateOf(item) }}</p>
              <p class="mt-1 truncate">{{ item.message }}</p>
              <ul class="mt-1.5 space-y-1">
                <li
                  v-for="repo in item.repos"
                  :key="repo.path"
                  class="flex items-center justify-between gap-2">
                  <span class="flex min-w-0 items-center gap-1.5">
                    <FileIcon name="folder-git" :size="12" />
                    <span class="truncate">{{ repo.name }}</span>
                    <span class="shrink-0 text-muted-foreground/70">· {{ repo.files.length }} file(s)</span>
                  </span>
                  <span
                    v-if="repoMeta(repo.path).offDefault"
                    class="shrink-0 text-tiny text-amber-400"
                    :title="`On ${repoMeta(repo.path).branch} — not the default branch, so these won't show on your graph`">
                    ⚠ {{ repoMeta(repo.path).branch }}
                  </span>
                  <span v-else class="shrink-0 text-tiny text-muted-foreground">
                    {{ repoMeta(repo.path).branch }}
                  </span>
                </li>
              </ul>
            </li>
          </ul>
        </ScrollArea>
        <div class="flex justify-end gap-2">
          <DialogClose as-child>
            <Button variant="outline" size="sm">Cancel</Button>
          </DialogClose>
          <Button size="sm" :disabled="committing" @click="confirmRun"> Commit {{ planCommits }} &amp; push </Button>
        </div>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>
<style scoped>
/* Drop the browser's built-in clock/spinner so our own icon + tz label read clean. */
:deep(.time-input::-webkit-calendar-picker-indicator) {
  display: none;
}
:deep(.time-input::-webkit-inner-spin-button),
:deep(.time-input::-webkit-clear-button) {
  display: none;
  -webkit-appearance: none;
}
</style>
