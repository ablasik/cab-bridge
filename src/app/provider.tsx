import type { ReactNode } from 'react'
import AppErrorPage from '@/features/errors/app-error'
import { ErrorBoundary } from 'react-error-boundary'
import { TooltipProvider } from '@/components/ui/tooltip'
import { BridgeProvider } from '@/hooks/use-bridge-store'
import { Toaster } from '@/components/ui/sonner'
import { ProfileDraftProvider } from '@/hooks/use-profile-draft'
import { useKeyboardShortcuts } from '@/hooks/use-keyboard-shortcuts'
import { useWindowSizeWarning } from '@/hooks/use-window-size-warning'
import { useWindowTitle } from '@/hooks/use-window-title'

function GlobalHooks() {
    useKeyboardShortcuts()
    useWindowSizeWarning()
    useWindowTitle()
    return null
}

export default function AppProvider({ children }: { children: ReactNode }) {
    return (
        <ErrorBoundary FallbackComponent={AppErrorPage}>
            <BridgeProvider>
                <ProfileDraftProvider>
                    <TooltipProvider>
                        <GlobalHooks />
                        {children}
                        <Toaster position="top-center" />
                    </TooltipProvider>
                </ProfileDraftProvider>
            </BridgeProvider>
        </ErrorBoundary>
    )
}
