import { computed, type Ref } from 'vue'
import { useInfiniteQuery } from '@tanstack/vue-query'

import { commitLog } from '@/lib/tauri'

export const PAGE_SIZE = 200

/** Paginated commit log — fetches a page at a time as the user scrolls. */
export function useCommitLog(repo: Ref<string>) {
  return useInfiniteQuery({
    queryKey: computed(() => ['commitLog', repo.value] as const),
    queryFn: ({ pageParam }) => commitLog(repo.value, PAGE_SIZE, pageParam),
    initialPageParam: 0,
    getNextPageParam: (lastPage, allPages) =>
      lastPage.length < PAGE_SIZE ? undefined : allPages.length * PAGE_SIZE,
    staleTime: 60 * 1000,
    enabled: () => !!repo.value,
  })
}
