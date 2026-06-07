<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { Loader2 as Loader2Icon } from '@lucide/vue'
import { useAuthStore } from '@/stores/auth'
import LoginView from '@/features/auth/LoginView.vue'
import { Toaster } from '@/components/ui/sonner'
import ShortcutsDialog from '@/features/shortcuts/ShortcutsDialog.vue'
import { useGlobalShortcuts } from '@/features/shortcuts/useGlobalShortcuts'
import AppHeader from '@/features/shell/AppHeader.vue'
import WorkspaceLayout from '@/features/shell/WorkspaceLayout.vue'

const auth = useAuthStore()
const activeRepoPopoverOpen = ref(false)
const shortcutsOpen = ref(false)

useGlobalShortcuts({
  openShortcuts: () => {
    shortcutsOpen.value = true
  },
  openRepoPicker: () => {
    activeRepoPopoverOpen.value = true
  },
})

onMounted(() => {
  auth.init()
})
</script>
<template>
  <div v-if="!auth.ready" class="flex min-h-screen items-center justify-center bg-background">
    <Loader2Icon class="size-5 animate-spin text-muted-foreground" aria-hidden="true" />
  </div>
  <LoginView v-else-if="!auth.signedIn" />
  <div v-else class="flex h-screen flex-col bg-background overflow-x-hidden text-foreground">
    <AppHeader />
    <WorkspaceLayout v-model:repo-picker-open="activeRepoPopoverOpen" />
    <Toaster close-button position="bottom-right" />
    <ShortcutsDialog v-model:open="shortcutsOpen" />
  </div>
</template>
