<script setup lang="ts">
import { ref } from 'vue'
import {
  getLocalTimeZone,
  parseDate,
  type DateValue,
} from '@internationalized/date'
import {
  AlertTriangle as LucideAlertTriangle,
  Calendar as LucideCalendar,
  Check as LucideCheck,
  ChevronDown as LucideChevronDown,
  ChevronUp as LucideChevronUp,
  File as LucideFile,
  GitCommitHorizontal as LucideGitCommit,
  GripVertical as LucideGripVertical,
  Pencil as LucidePencil,
  Send as LucideSend,
  Trash2 as LucideTrash2,
  X as LucideX,
} from '@lucide/vue'
import { toast } from 'vue-sonner'

import { Button } from '@/components/ui/button'
import {
  InputGroup,
  InputGroupInput,
} from '@/components/ui/input-group'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { ScrollArea } from '@/components/ui/scroll-area'
import AdvancedCalendar from '@/components/derived/advanced-calendar/AdvanvedCalendar.vue'
import FileIcon from '@/features/icons/FileIcon.vue'
import { useQueueStore, type QueueFile, type QueueItem } from '@/stores/queue'

defineProps<{
  committing: boolean
  pushAfterCommit: boolean
  planDateLabel: (item: QueueItem) => string
  queueFileChanged: (repoPath: string, file: QueueFile) => boolean
}>()

const emit = defineEmits<{
  run: []
}>()

const queue = useQueueStore()
const draggedQueueId = ref<string | null>(null)
const editingQueueId = ref<string | null>(null)

const dfPlan = new Intl.DateTimeFormat(undefined, {
  weekday: 'short', year: 'numeric', month: 'short', day: 'numeric',
})

function queueDateValue(item: QueueItem): DateValue {
  return parseDate(item.date)
}

function queueDateLabel(item: QueueItem): string {
  return dfPlan.format(parseDate(item.date).toDate(getLocalTimeZone()))
}

function updateQueueDate(itemId: string, value: DateValue) {
  queue.update(itemId, { date: value.toString() })
}

function updateQueueMessage(itemId: string, value: string | number) {
  queue.update(itemId, { message: String(value) })
}

function updateQueueTime(itemId: string, value: string | number) {
  queue.update(itemId, { time: String(value) })
}

function moveQueueItem(id: string, delta: number) {
  const index = queue.items.findIndex((item) => item.id === id)
  if (index < 0) return
  queue.move(id, index + delta)
}

function onQueueDrop(targetId: string) {
  const sourceId = draggedQueueId.value
  draggedQueueId.value = null
  if (!sourceId || sourceId === targetId) return
  const targetIndex = queue.items.findIndex((item) => item.id === targetId)
  queue.move(sourceId, targetIndex)
}

function removeQueuedFile(itemId: string, repoPath: string, filePath: string) {
  queue.removeFile(itemId, repoPath, filePath)
  toast.info('Removed queued file')
}
</script>

<template>
  <div v-if="queue.items.length" class="mt-2 flex flex-col gap-2 rounded-md p-1">
    <div class="flex items-center justify-between">
      <span class="text-tiny flex items-center gap-1 font-medium text-muted-foreground">
        Queue · {{ queue.totalCommits }}
        <LucideGitCommit class="size-3.5" />
      </span>
      <button class="text-tiny text-muted-foreground hover:text-foreground" title="Clear queue" @click="queue.clear()">
        Clear
      </button>
    </div>
    <ScrollArea class="max-h-72">
      <ul class="flex flex-col gap-1">
        <li
          v-for="(item, index) in queue.items"
          :key="item.id"
          draggable="true"
          class="rounded border border-border/70 bg-card p-1.5 text-xs hover:bg-accent/30"
          :class="draggedQueueId === item.id ? 'opacity-50' : ''"
          @dragstart="draggedQueueId = item.id"
          @dragend="draggedQueueId = null"
          @dragover.prevent
          @drop="onQueueDrop(item.id)"
        >
          <div class="flex items-start gap-1.5">
            <LucideGripVertical class="mt-1 size-3.5 shrink-0 text-muted-foreground" aria-hidden="true" />
            <div class="min-w-0 flex-1 flex flex-col gap-1.5">
              <template v-if="editingQueueId === item.id">
                <InputGroup class="h-6">
                  <InputGroupInput
                    :model-value="item.message"
                    class="text-xs!"
                    placeholder="Message"
                    @update:model-value="updateQueueMessage(item.id, $event)"
                  />
                </InputGroup>
                <div class="grid grid-cols-2 gap-1">
                  <Popover>
                    <PopoverTrigger as-child>
                      <Button variant="outline" class="h-6 min-w-0 justify-start gap-1.5 px-2 text-xs font-normal" title="Edit queued date">
                        <LucideCalendar class="size-3 shrink-0 opacity-70" />
                        <span class="truncate">{{ queueDateLabel(item) }}</span>
                      </Button>
                    </PopoverTrigger>
                    <PopoverContent class="w-auto p-0" align="start">
                      <AdvancedCalendar
                        :model-value="queueDateValue(item)"
                        @update:model-value="(value) => updateQueueDate(item.id, value)"
                      />
                    </PopoverContent>
                  </Popover>
                  <InputGroup class="h-6">
                    <InputGroupInput
                      :model-value="item.time"
                      class="text-xs!"
                      type="time"
                      step="1"
                      @update:model-value="updateQueueTime(item.id, $event)"
                    />
                  </InputGroup>
                </div>
              </template>
              <div v-else class="flex min-w-0 flex-col gap-0.5">
                <p class="truncate text-xs font-medium" :title="item.message">{{ item.message }}</p>
                <p class="flex items-center gap-1 text-tiny text-muted-foreground">
                  <LucideCalendar class="size-3" />
                  <span class="truncate">{{ planDateLabel(item) }}</span>
                </p>
                <p class="flex items-center gap-1 text-tiny text-muted-foreground">
                  <LucideFile class="size-3" />
                  <span class="truncate">
                    {{ item.repos.map((repo) => repo.name).join(', ') }} ·
                    {{ item.repos.reduce((n, repo) => n + repo.files.length, 0) }} file(s)
                  </span>
                </p>
              </div>
              <div class="flex flex-col gap-1">
                <div v-for="repo in item.repos" :key="repo.path" class="flex flex-col gap-0.5">
                  <p class="flex min-w-0 items-center gap-1 text-tiny text-muted-foreground">
                    <FileIcon name="folder-git" :size="11" />
                    <span class="truncate">{{ repo.name }}</span>
                  </p>
                  <div
                    v-for="file in repo.files"
                    :key="file.path"
                    class="flex items-center gap-1 rounded px-1 py-0.5"
                    :class="queueFileChanged(repo.path, file) ? 'bg-amber-500/10 text-amber-300' : 'text-muted-foreground'"
                  >
                    <LucideAlertTriangle
                      v-if="queueFileChanged(repo.path, file)"
                      class="size-3 shrink-0"
                      aria-hidden="true"
                    />
                    <LucideFile v-else class="size-3 shrink-0" aria-hidden="true" />
                    <span class="min-w-0 flex-1 truncate" :title="file.path">{{ file.path }}</span>
                    <button
                      v-if="editingQueueId === item.id"
                      class="rounded p-0.5 hover:bg-accent hover:text-foreground"
                      title="Remove file from this queued commit"
                      @click="removeQueuedFile(item.id, repo.path, file.path)"
                    >
                      <LucideX class="size-3" />
                    </button>
                  </div>
                </div>
              </div>
            </div>
            <div class="flex shrink-0 flex-col gap-0.5">
              <button
                class="rounded p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground disabled:opacity-40"
                :disabled="index === 0"
                title="Move up"
                @click="moveQueueItem(item.id, -1)"
              >
                <LucideChevronUp class="size-3.5" />
              </button>
              <button
                class="rounded p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground disabled:opacity-40"
                :disabled="index === queue.items.length - 1"
                title="Move down"
                @click="moveQueueItem(item.id, 1)"
              >
                <LucideChevronDown class="size-3.5" />
              </button>
              <button
                class="rounded p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground"
                :title="editingQueueId === item.id ? 'Done editing' : 'Edit queued commit'"
                @click="editingQueueId = editingQueueId === item.id ? null : item.id"
              >
                <LucideCheck v-if="editingQueueId === item.id" class="size-3.5" />
                <LucidePencil v-else class="size-3.5" />
              </button>
              <button class="rounded p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground" title="Remove queued commit" @click="queue.remove(item.id)">
                <LucideTrash2 class="size-3.5" />
              </button>
            </div>
          </div>
        </li>
      </ul>
    </ScrollArea>
    <Button
      class="w-full"
      size="xs"
      :disabled="committing || queue.items.length === 0"
      :title="pushAfterCommit ? 'Run queue and push affected repos' : 'Run queue without pushing'"
      @click="emit('run')"
    >
      <LucideSend class="size-3.5" />
      {{ committing ? 'Running…' : pushAfterCommit ? `Commit + Push (${queue.totalCommits})` : `Commit (${queue.totalCommits})` }}
    </Button>
  </div>
</template>
