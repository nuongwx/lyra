import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';

import tauri from './src-tauri/tauri.conf.json' with { type: 'json' };

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: Number(new URL(tauri.build.devUrl).port),
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**', '**/crates/**', '**/target/**', '**/tools/**'] },
  },
  build: { target: 'es2023' },
  test: { include: ['src/**/*.test.ts'] },
});
