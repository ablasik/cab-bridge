import { cn } from '@/lib/utils'

interface DragonIconProps {
    className?: string
    size?: number
}

/** DragonBridge logo: a D from a pillar and an arch of a bridge. The same shapes are in public/favicon.svg. */
export function DragonIcon({ className, size = 32 }: DragonIconProps) {
    return (
        <svg
            viewBox="160 160 704 704"
            width={size}
            height={size}
            aria-hidden
            xmlns="http://www.w3.org/2000/svg"
            className={cn('shrink-0', className)}
        >
            <path className="fill-live" d="M232 208H352V816H232Z" />
            <path
                fill="currentColor"
                d="M408 208H488A304 304 0 0 1 488 816H408V696H488A184 184 0 0 0 488 328H408Z"
            />
        </svg>
    )
}
