import { cn } from '@/lib/utils'
import { ReactNode } from 'react'
import { useT } from '@/lib/i18n'

export function ErrorView({
    children,
    className
}: {
    children: ReactNode
    className?: string
}) {
    const t = useT()
    return (
        <main
            className={cn(
                'flex h-full flex-col items-center overflow-auto bg-destructive/10 p-8 text-center',
                className
            )}
        >
            <div className="my-auto max-w-2xl [overflow-wrap:anywhere]">
                <p className="text-base font-semibold text-destructive">
                    {t('Error')}
                </p>
                {children}
            </div>
        </main>
    )
}

export function ErrorHeader({
    children,
    className
}: {
    children: ReactNode
    className?: string
}) {
    return (
        <h1
            className={cn(
                'mt-4 text-3xl font-bold tracking-tight text-foreground sm:text-5xl',
                className
            )}
        >
            {children}
        </h1>
    )
}

export function ErrorDescription({
    children,
    className
}: {
    children: ReactNode
    className?: string
}) {
    return (
        <p
            className={cn(
                'mt-6 text-base leading-7 text-muted-foreground',
                className
            )}
        >
            {children}
        </p>
    )
}

export function ErrorActions({
    children,
    className
}: {
    children: ReactNode
    className?: string
}) {
    return (
        <div
            className={cn(
                'mt-8 flex flex-wrap items-center justify-center gap-4',
                className
            )}
        >
            {children}
        </div>
    )
}
