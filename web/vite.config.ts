import { defineConfig } from 'vite';
import path from 'path';

export default defineConfig({
  root: '.',
  publicDir: 'public',
  plugins: [],
  build: {
    outDir: 'dist',
    target: 'es2020',
    minify: 'esbuild',
    rollupOptions: {
      external: ['@tauri-apps/api', '@tauri-apps/api/core', '@tauri-apps/api/event', '@tauri-apps/api/tauri'],
    },
  },
  server: {
    port: 3000,
    open: true,
    headers: {
      'Cross-Origin-Opener-Policy': 'same-origin',
      'Cross-Origin-Embedder-Policy': 'require-corp',
    },
  },
  resolve: {
    alias: {
      '@': path.resolve(__dirname, './src'),
    },
  },
  worker: {
    format: 'es',
    rollupOptions: {
      external: ['@tauri-apps/api', '@tauri-apps/api/core', '@tauri-apps/api/event', '@tauri-apps/api/tauri'],
    },
  },
});