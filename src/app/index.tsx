import './global.css'

import { LayoutRoute } from '@/app/routes/layout'
import AppProvider from '@/app/provider'

export default function App() {
    return (
        <AppProvider>
            <LayoutRoute />
        </AppProvider>
    )
}
