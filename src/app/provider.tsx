import { ReactNode, Suspense } from 'react'
import AppErrorPage from '@/features/errors/app-error'
import { ErrorBoundary } from 'react-error-boundary'
import { TooltipProvider } from '@/components/ui/tooltip'
import { BridgeProvider } from '@/hooks/use-bridge-store'
import { Toaster } from '@/components/ui/sonner'
import { Spinner } from '@/components/ui/spinner'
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

function SuspenseFallback() {
    return (
        <div className="flex h-screen w-full items-center justify-center bg-background">
            <Spinner className="size-6 text-muted-foreground" />
        </div>
    )
}

export default function AppProvider({ children }: { children: ReactNode }) {
    return (
        <Suspense fallback={<SuspenseFallback />}>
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
        </Suspense>
    )
}
