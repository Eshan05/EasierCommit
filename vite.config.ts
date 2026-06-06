import { fileURLToPath, URL } from 'node:url'
import tailwindcss from '@tailwindcss/vite'
import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vite'
import { viteStaticCopy } from 'vite-plugin-static-copy'

export default defineConfig({
  plugins: [
    vue(),
    tailwindcss(),
    // Self-host the Material Icon Theme SVGs at /material-icons (dev + build).
    viteStaticCopy({
      targets: [
        {
          src: 'node_modules/vscode-material-icons/generated/icons/*',
          dest: 'material-icons',
          rename: { stripBase: true }, // flat copy → /material-icons/<name>.svg
        },
      ],
    }),
  ],
  resolve: {
    alias: {
      '@': fileURLToPath(new URL('./src', import.meta.url)),
    },
  },
})
