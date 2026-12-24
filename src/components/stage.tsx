import type { ReactNode } from 'react'
import { cn } from '@/lib/utils'

/** The lit background behind a picture of the desk. */
export function Stage({
    className,
    children
}: {
    className?: string
    children: ReactNode
}) {
    return (
        <section
            className={cn(
                'relative min-h-0 min-w-0 overflow-hidden bg-radial-[ellipse_at_50%_42%] from-stage-light to-stage to-70%',
                className
            )}
        >
            {children}
        </section>
    )
}

/** One setting in the panel next to a picture. */
export function Setting({
    title,
    hint,
    aside,
    children
}: {
    title: string
    hint?: string
    /** Value or switch on the right of the title. */
    aside?: ReactNode
    children?: ReactNode
}) {
    return (
        <section className="border-t py-5 first-of-type:border-t-0">
            <div className="flex items-center justify-between gap-3.5">
                <h3 className="text-base font-semibold">{title}</h3>
                {aside}
            </div>
            {hint && (
                <p className="mt-0.5 text-sm text-muted-foreground">{hint}</p>
            )}
            {children && <div className="mt-3">{children}</div>}
        </section>
    )
}

/** A row of a settings list: what it is on the left, the control on the right. */
export function Row({
    title,
    hint,
    children
}: {
    title: string
    hint?: string
    children?: ReactNode
}) {
    return (
        <div className="flex items-center gap-3.5 border-b py-3.5">
            <div className="min-w-0 flex-1">
                <h3 className="text-base font-semibold">{title}</h3>
                {hint && (
                    <p className="text-sm text-muted-foreground">{hint}</p>
                )}
            </div>
            {children}
        </div>
    )
}
