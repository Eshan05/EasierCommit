import { computed, type Ref } from 'vue'
import { useQuery } from '@tanstack/vue-query'

import { contributionCalendar } from '@/lib/tauri'

/**
 * Heatmap data via vue-query. `year` is reactive and part of the query key, so
 * changing it refetches automatically. Invalidate ['contributions'] to refresh
 * after a commit+push.
 */
export function useContributions(year: Ref<number | null>) {
  return useQuery({
    queryKey: computed(() => ['contributions', year.value] as const),
    queryFn: () => contributionCalendar(year.value ?? undefined),
    staleTime: 5 * 60 * 1000, // 5 min — the grid changes slowly
  })
}
