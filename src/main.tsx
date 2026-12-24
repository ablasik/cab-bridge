import React from 'react'
import ReactDOM from 'react-dom/client'
import App from '@/app'
import { applyLanguage, preferredLanguage } from '@/lib/i18n'
import { api } from '@/lib/tauri'
import { startTheme } from '@/hooks/use-theme'

startTheme()
const root = ReactDOM.createRoot(document.getElementById('root') as HTMLElement)

// The backend names profiles in this language, so it has to know before the first load.
applyLanguage(preferredLanguage())
api.setLanguage(preferredLanguage())
    .catch(console.error)
    .finally(() =>
        root.render(
            <React.StrictMode>
                <App />
            </React.StrictMode>
        )
    )
