import { clsx, type ClassValue } from 'clsx'
import { extendTailwindMerge } from 'tailwind-merge'

// Theme font sizes from global.css; otherwise merged away as text colors.
const twMerge = extendTailwindMerge({
    extend: {
        theme: { text: ['data-hero', 'data-lg', 'data-sm', 'overline'] }
    }
})

/** The first number that is not in use. */
export function freeIndex(used: { index: number }[]) {
    let index = 0
    while (used.some((u) => u.index === index)) index++
    return index
}

export function cn(...inputs: ClassValue[]) {
    return twMerge(clsx(inputs))
}
