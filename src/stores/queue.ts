import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

/** A repo's snapshot within a queued commit: which files to commit. */
export interface QueueRepo {
  path: string
  name: string
  files: string[]
}

/** One staged backdated commit, applied to one or more repos with the same
 *  date/time/message. Captured from the composer + selection at "Add" time. */
export interface QueueItem {
  id: string
  /** "YYYY-MM-DD". */
  date: string
  /** "HH:mm:ss". */
  time: string
  message: string
  repos: QueueRepo[]
}

export const useQueueStore = defineStore('queue', () => {
  const items = ref<QueueItem[]>([])

  /** One commit per repo per item. */
  const totalCommits = computed(() =>
    items.value.reduce((n, i) => n + i.repos.length, 0),
  )
  const totalFiles = computed(() =>
    items.value.reduce((n, i) => n + i.repos.reduce((m, r) => m + r.files.length, 0), 0),
  )

  function add(item: Omit<QueueItem, 'id'>) {
    items.value.push({ id: crypto.randomUUID(), ...item })
  }
  function remove(id: string) {
    items.value = items.value.filter((i) => i.id !== id)
  }
  function clear() {
    items.value = []
  }

  return { items, totalCommits, totalFiles, add, remove, clear }
})
