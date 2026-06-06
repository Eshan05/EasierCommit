import { createApp } from 'vue'
import { createPinia } from 'pinia'
import { VueQueryPlugin } from '@tanstack/vue-query'
import App from './App.vue'

// Self-hosted Geist (variable) — bundled, no network needed offline.
import '@fontsource-variable/geist/index.css'
import '@fontsource-variable/geist-mono/index.css'
import 'vue-sonner/style.css'
import './assets/index.css'
import './lib/icons'

// Dev-tool aesthetic: default to dark (matches the GitHub heatmap look).
document.documentElement.classList.add('dark')

createApp(App).use(createPinia()).use(VueQueryPlugin).mount('#app')
