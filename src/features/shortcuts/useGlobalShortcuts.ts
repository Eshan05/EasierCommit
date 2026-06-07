import { onBeforeUnmount, onMounted } from 'vue'

import { useWorkspaceStore } from '@/stores/workspace'

interface GlobalShortcutOptions {
  openShortcuts: () => void
  openRepoPicker: () => void
}

const ENTRY: Record<string, string> = {
  heatmap: '[data-cell][tabindex="0"], [data-cell]',
  graph: '[data-graph-list]',
  sc: '[data-file-row][tabindex="0"], [data-file-row], [data-repo-trigger]',
  composer: 'textarea, input, button',
}

function focusRegion(name: string) {
  const root = document.querySelector(`[data-kbd="${name}"]`)
  if (!root) return
  const el = root.querySelector<HTMLElement>(ENTRY[name])
  el?.focus()
}

function isTyping(e: KeyboardEvent): boolean {
  const t = e.target as HTMLElement | null
  return !!t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable)
}

export function useGlobalShortcuts(options: GlobalShortcutOptions) {
  const ws = useWorkspaceStore()

  function onKeydown(e: KeyboardEvent) {
    if (e.key === '?' && !isTyping(e)) {
      e.preventDefault()
      options.openShortcuts()
      return
    }

    if (e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey && e.key.toLowerCase() === 'r') {
      e.preventDefault()
      options.openRepoPicker()
      return
    }

    if (e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey && ['1', '2', '3', '4'].includes(e.key)) {
      const map: Record<string, string> = { '1': 'heatmap', '2': 'graph', '3': 'sc', '4': 'composer' }
      e.preventDefault()
      focusRegion(map[e.key])
      return
    }

    if (e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey && /^[1-9]$/.test(e.key)) {
      const repo = ws.repos[Number(e.key) - 1]
      if (repo) {
        e.preventDefault()
        ws.setActive(repo.path)
      }
      return
    }

    if (e.key === '/' && !isTyping(e)) {
      const filter = document.querySelector<HTMLElement>('[data-sc-filter]')
      if (filter) {
        e.preventDefault()
        filter.focus()
      }
    }
  }

  onMounted(() => window.addEventListener('keydown', onKeydown))
  onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown))
}
