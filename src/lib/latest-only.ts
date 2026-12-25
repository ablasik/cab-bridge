/** One call at a time, and the latest value next: what comes in between is dropped. Resolves to true when nothing waits any more. */
export function latestOnly<T>(send: (value: T) => Promise<void>) {
    let waiting: { value: T } | null = null
    let busy = false
    return async (value: T) => {
        waiting = { value }
        if (busy) return false
        busy = true
        try {
            while (waiting) {
                const next: T = waiting.value
                waiting = null
                await send(next)
            }
        } finally {
            busy = false
        }
        return true
    }
}
