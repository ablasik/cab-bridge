import { ErrorBoundary, type FallbackProps } from 'react-error-boundary'
import { Button } from '@/components/ui/button'
import type { ReactNode } from 'react'
import { useT } from '@/lib/i18n'

function TabErrorFallback({ error, resetErrorBoundary }: FallbackProps) {
    const t = useT()
    return (
        <div className="flex flex-col items-center justify-center gap-3 py-12 text-center">
            <p className="text-sm font-medium text-destructive">
                {t('This tab encountered an error')}
            </p>
            <p className="max-w-md font-caption text-muted-foreground">
                {error instanceof Error ? error.message : String(error)}
            </p>
            <Button
                variant="outline"
                size="sm"
                className="h-7 text-xs"
                onClick={resetErrorBoundary}
            >
                {t('Retry')}
            </Button>
        </div>
    )
}

export function TabErrorBoundary({ children }: { children: ReactNode }) {
    return (
        <ErrorBoundary FallbackComponent={TabErrorFallback}>
            {children}
        </ErrorBoundary>
    )
}
