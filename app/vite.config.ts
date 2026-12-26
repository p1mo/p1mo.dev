import { defineConfig } from 'vite'
import tailwindcss from '@tailwindcss/vite'
// import { resolve } from 'path'

export default defineConfig({
  publicDir: "public",
  input: {
    "index": "_entrys/index.html",
    "domains": "_entrys/domains.html",
    "stats": "_entrys/stats.html",
    "login": "_entrys/login.html"
  },
  build: {
    emptyOutDir: true,
    copyPublicDir: true,
    outDir: "../temp/app",

    target: 'esnext',
    minify: 'terser',
    cssMinify: true,
    sourcemap: false,

    cssCodeSplit: true,
    reportCompressedSize: true,

    terserOptions: {
      parse: {
        bare_returns: false,
        html5_comments: false,
        shebang: false,
      },
      compress: {
        passes: 4,
      },
      mangle: true,
      format: {
        comments: false,
      },
    },

    modulePreload: {
      polyfill: false,
    },
  },
  plugins: [
    tailwindcss(),
    {
      // The script runs before the first paint: icons and header are complete when a page appears.
      name: 'render-blocking',
      transformIndexHtml: {
        order: 'post',
        handler: (html: string) => html.replaceAll('<script type="module" crossorigin', '<script type="module" blocking="render" crossorigin'),
      },
    },
  ],
  resolve: {
    alias: {
      //'ui-library': resolve(import.meta.dirname, 'packages/ui-library'),
    }
  }
})