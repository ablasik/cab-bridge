import { useSyncExternalStore } from 'react'

export type Theme = 'light' | 'dark' | 'system'

const STORAGE_KEY = 'theme'
const system = window.matchMedia('(prefers-color-scheme: dark)')
const listeners = new Set<() => void>()

function savedTheme(): Theme {
    const saved = localStorage.getItem(STORAGE_KEY)
    return saved === 'dark' || saved === 'system' ? saved : 'light'
}
let theme = savedTheme()

function apply() {
    const dark = theme === 'dark' || (theme === 'system' && system.matches)
    document.documentElement.classList.toggle('dark', dark)
}
/** Called once before the first paint, so the window does not flash. */
export function startTheme() {
    apply()
    system.addEventListener('change', apply)
}

export function setTheme(next: Theme) {
    theme = next
    localStorage.setItem(STORAGE_KEY, next)
    apply()
    listeners.forEach((notify) => notify())
}

export const useTheme = (): Theme =>
    useSyncExternalStore(
        (notify) => {
            listeners.add(notify)
            return () => listeners.delete(notify)
        },
        () => theme
    )
