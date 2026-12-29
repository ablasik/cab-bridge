import { useState } from 'react'

/** State that is still there at the next visit. Without storage it lasts as long as the page. */
export function useRemembered<Value>(key: string, first: Value) {
    const name = `dragonbridge-${key}`
    const [value, set] = useState<Value>(() => {
        try {
            return JSON.parse(localStorage.getItem(name) ?? 'null') ?? first
        } catch {
            return first
        }
    })
    const keep = (next: Value) => {
        set(next)
        try {
            localStorage.setItem(name, JSON.stringify(next))
        } catch {
            // private window
        }
    }
    return [value, keep] as const
}
