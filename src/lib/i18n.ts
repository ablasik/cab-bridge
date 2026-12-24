import { useSyncExternalStore } from 'react'
import { messages, texts } from './pl.ts'

export type Language = 'en' | 'pl'
/** English text of the UI. TypeScript refuses one without a Polish translation. */
export type TextKey = keyof typeof texts
type Vars = Record<string, string | number>

const STORAGE_KEY = 'language'
const listeners = new Set<() => void>()
let language: Language = 'en'

export const getLanguage = () => language

/** The saved choice, or the language of the system. */
export function preferredLanguage(): Language {
    const saved = localStorage.getItem(STORAGE_KEY)
    if (saved === 'en' || saved === 'pl') return saved
    return navigator.language.startsWith('pl') ? 'pl' : 'en'
}

/** Changes the UI only. The store's `changeLanguage` also tells the backend. */
export function applyLanguage(next: Language) {
    language = next
    document.documentElement.lang = next
    listeners.forEach((notify) => notify())
}

export const saveLanguage = (next: Language) =>
    localStorage.setItem(STORAGE_KEY, next)

const fill = (text: string, vars: Vars = {}) =>
    text.replace(/\{(\w+)\}/g, (all, name) => String(vars[name] ?? all))

const english = (key: TextKey, vars?: Vars) => fill(key, vars)
const polish = (key: TextKey, vars?: Vars) => fill(texts[key], vars)

/** For event handlers. Components use `useT`, which follows a language change. */
export const t = (key: TextKey, vars?: Vars) =>
    (language === 'pl' ? polish : english)(key, vars)

export function useLanguage(): Language {
    return useSyncExternalStore((notify) => {
        listeners.add(notify)
        return () => listeners.delete(notify)
    }, getLanguage)
}

export const useT = () => (useLanguage() === 'pl' ? polish : english)

/** Text that comes as data, such as a preset: translated when it is known. */
export const tText = (text: string) =>
    language === 'pl' && text in texts ? texts[text as TextKey] : text

/** Backend messages as patterns: "Port {port} not found" matches any port. */
const patterns = Object.entries(messages).map(([source, target]) => {
    const names: string[] = []
    const escaped = source.replace(/[.*+?^$()|[\]\\]/g, '\\$&')
    const pattern = escaped.replace(/\{(\w+)\}/g, (_, name) => {
        names.push(name)
        return '([\\s\\S]*)'
    })
    return { regex: new RegExp(`^${pattern}$`), names, target }
})

/** An error or warning from the backend or from the profile check. */
export function tMessage(message: string): string {
    if (language !== 'pl') return message
    for (const { regex, names, target } of patterns) {
        const match = regex.exec(message)
        if (!match) continue
        return fill(
            target,
            Object.fromEntries(names.map((n, i) => [n, match[i + 1]]))
        )
    }
    // "axes.0.name: Axis name required"
    const [, path, rest] = /^([\w.]+): ([\s\S]+)$/.exec(message) ?? []
    return rest ? `${path}: ${tMessage(rest)}` : message
}
