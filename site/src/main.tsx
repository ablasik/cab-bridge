import { Component, StrictMode, Suspense, useEffect, useState } from 'react'
import type { ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import { ConfiguratorPage } from './configurator'
import { GITHUB } from './data'
import { DocumentsPage } from './documents'
import { GuidePage } from './guide-page'
import { HomePage } from './home'
import './style.css'

const PAGES = [
    ['', 'The desk'],
    ['guide', 'Build guide'],
    ['configure', 'Configurator'],
    ['documents', 'Documentation']
] as const

/** Without WebGL or without the model the text still helps. */
class Boundary extends Component<{ children: ReactNode }, { failed: boolean }> {
    override state = { failed: false }
    static getDerivedStateFromError() {
        return { failed: true }
    }
    override render() {
        return this.state.failed ? (
            <main className="band">
                <h1>The 3D view does not start here</h1>
                <p>
                    It needs WebGL and the file with the model. The same steps
                    stand in <a href="#/documents/2-build">the chapter Build</a>
                    .
                </p>
            </main>
        ) : (
            this.props.children
        )
    }
}

function App() {
    const [hash, setHash] = useState(location.hash)
    useEffect(() => {
        const change = () => setHash(location.hash)
        addEventListener('hashchange', change)
        return () => removeEventListener('hashchange', change)
    }, [])
    const [page = '', place, part] = hash.replace(/^#\/?/, '').split('/')
    useEffect(() => {
        const name = PAGES.find(([id]) => id === page)?.[1]
        document.title =
            page && name ? `${name} – DragonBridge` : 'DragonBridge'
        scrollTo(0, 0)
    }, [page])
    return (
        <>
            <header className="top">
                <a href="#/" className="brand">
                    <img src="./favicon.svg" alt="" width={28} height={28} />
                    DragonBridge
                </a>
                <nav aria-label="Pages">
                    {PAGES.map(([id, name]) => (
                        <a
                            key={id}
                            href={`#/${id}`}
                            aria-current={page === id ? 'page' : undefined}
                        >
                            {name}
                        </a>
                    ))}
                    <a href={GITHUB}>GitHub</a>
                </nav>
            </header>
            <Boundary key={page}>
                <Suspense fallback={<p className="wait">Loading</p>}>
                    {page === 'guide' ? (
                        <GuidePage place={place} />
                    ) : page === 'configure' ? (
                        <ConfiguratorPage />
                    ) : page === 'documents' ? (
                        <DocumentsPage chapter={place} part={part} />
                    ) : (
                        <HomePage />
                    )}
                </Suspense>
            </Boundary>
            {page !== 'guide' && (
                <footer>
                    <p>
                        © Andrzej Błasik. An independent project without any
                        connection to the makers of the vehicles or of SimRail.
                    </p>
                </footer>
            )}
        </>
    )
}

createRoot(document.getElementById('root')!).render(
    <StrictMode>
        <App />
    </StrictMode>
)
