import { onBeforeUnmount, onMounted } from 'vue'

export type ShortcutTarget = 'heatmap' | 'graph' | 'sc' | 'sc-filter' | 'composer'
type TargetResolver = () => unknown

const targets = new Map<ShortcutTarget, Set<TargetResolver>>()

function asElement(target: unknown): HTMLElement | null {
  if (target instanceof HTMLElement) return target

  const maybeElement = (target as { $el?: unknown } | null)?.$el
  return maybeElement instanceof HTMLElement ? maybeElement : null
}

export function registerShortcutTarget(target: ShortcutTarget, resolver: TargetResolver) {
  onMounted(() => {
    const resolvers = targets.get(target) ?? new Set<TargetResolver>()
    resolvers.add(resolver)
    targets.set(target, resolvers)
  })

  onBeforeUnmount(() => {
    const resolvers = targets.get(target)
    if (!resolvers) return
    resolvers.delete(resolver)
    if (resolvers.size === 0) targets.delete(target)
  })
}

export function focusShortcutTarget(target: ShortcutTarget): boolean {
  const resolvers = targets.get(target)
  if (!resolvers) return false

  for (const resolver of [...resolvers].reverse()) {
    const element = asElement(resolver())
    if (!element) continue
    element.focus()
    return true
  }

  return false
}
