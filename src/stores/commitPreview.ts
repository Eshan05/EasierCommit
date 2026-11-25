import { defineStore } from 'pinia'
import { computed, shallowRef } from 'vue'

function pad(n: number): string {
  return String(n).padStart(2, '0')
}

function dateFromUnixSeconds(timestamp: number): string | null {
  if (!Number.isFinite(timestamp) || timestamp <= 0) return null
  const date = new Date(timestamp * 1000)
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`
}

export const useCommitPreviewStore = defineStore('commitPreview', () => {
  const hoveredDate = shallowRef<string | null>(null)
  const hoveredYear = computed(() => (
    hoveredDate.value ? Number(hoveredDate.value.slice(0, 4)) : null
  ))

  function setHoveredTimestamp(timestamp: number) {
    hoveredDate.value = dateFromUnixSeconds(timestamp)
  }

  function clearHoveredDate() {
    hoveredDate.value = null
  }

  return { hoveredDate, hoveredYear, setHoveredTimestamp, clearHoveredDate }
})
