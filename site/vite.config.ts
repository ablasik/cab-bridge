import path from 'path'
import mdx from '@mdx-js/rollup'
import react from '@vitejs/plugin-react'
import rehypeSlug from 'rehype-slug'
import remarkGfm from 'remark-gfm'
import { defineConfig } from 'vite'

// The project website. It is not a part of the app: it reads the documents and parts lists of the desk and nothing of src/
// but the pictures.
const root = path.resolve(import.meta.dirname, '..')

const chapters = mdx({
    remarkPlugins: [remarkGfm],
    rehypePlugins: [rehypeSlug]
})

export default defineConfig({
    root: import.meta.dirname,
    // Works at any address, also below the name of a repository.
    base: './',
    plugins: [
        {
            ...chapters,
            enforce: 'pre',
            // The guide reads its steps out of the text itself (`?raw`), the plugin would compile that too.
            transform(text, id) {
                return id.endsWith('?raw')
                    ? null
                    : chapters.transform.call(this, text, id)
            }
        },
        react()
    ],
    server: { port: 1430, strictPort: true, fs: { allow: [root] } },
    build: {
        outDir: path.join(root, 'build/site'),
        emptyOutDir: true,
        chunkSizeWarningLimit: 1200
    }
})
