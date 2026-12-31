import { defineConfig } from 'vite';

const proxy = {
  '/graphql': 'http://127.0.0.1:4100',
  '/ws': { target: 'ws://127.0.0.1:4100', ws: true },
};

export default defineConfig({
  server: { port: 5173, strictPort: true, proxy },
  preview: { port: 5173, strictPort: true, proxy },
});
