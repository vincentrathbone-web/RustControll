/// <reference types="vitest/config" />
import { defineConfig } from 'vite';
import preact from '@preact/preset-vite';
import { resolve } from 'node:path';

// Two pages: the admin app (index.html) and the client app (client.html).
export default defineConfig({
  plugins: [preact()],
  server: { port: 5180, strictPort: true },
  preview: { port: 5181, strictPort: true },
  build: {
    rollupOptions: {
      input: {
        admin: resolve(__dirname, 'index.html'),
        client: resolve(__dirname, 'client.html'),
      },
    },
  },
  test: {
    environment: 'happy-dom',
    include: ['tests/**/*.test.ts', 'tests/**/*.test.tsx'],
  },
});
