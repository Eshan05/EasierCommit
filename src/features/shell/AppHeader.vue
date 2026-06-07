<script setup lang="ts">
import { Icon } from '@iconify/vue'

import { Button } from '@/components/ui/button'
import RepoSortControls from '@/features/repos/RepoSortControls.vue'
import { useAuthStore } from '@/stores/auth'

const auth = useAuthStore()
</script>

<template>
  <header class="flex shrink-0 items-center justify-between gap-4 border-border px-4 py-2">
    <h1 class="shrink-0 text-sm font-semibold">EasierCommit</h1>
    <RepoSortControls />
    <div class="flex shrink-0 items-center gap-3">
      <img
        v-if="auth.user"
        :src="auth.user.avatarUrl"
        :alt="auth.user.login"
        class="size-5 rounded-full"
      />
      <span class="text-sm text-muted-foreground">{{ auth.user?.login }}</span>
      <Button
        size="xs"
        @click="auth.signOut()"
      >
        <Icon icon="carbon:logout" />
      </Button>
    </div>
  </header>
</template>
