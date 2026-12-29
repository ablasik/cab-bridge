import {
    libraryKey,
    librarySchema,
    profileSchema,
    type Library,
    type Profile
} from '../../lib/haptics.ts'

export function load() {
    try {
        const raw = localStorage.getItem(libraryKey)
        return raw
            ? librarySchema.parse(JSON.parse(raw))
            : { profiles: [], bindings: {} }
    } catch {
        return null
    }
}
export function imported(json: string) {
    if (json.length > 32768) throw Error('size')
    return profileSchema.parse(JSON.parse(json))
}
export function upsert(library: Library, p: Profile) {
    const profile = profileSchema.parse(p)
    return librarySchema.parse({
        ...library,
        profiles: [
            ...library.profiles.filter((item) => item.name !== profile.name),
            profile
        ]
    })
}
export function remove(library: Library, name: string) {
    return {
        profiles: library.profiles.filter((p) => p.name !== name),
        bindings: Object.fromEntries(
            Object.entries(library.bindings).filter(([, n]) => n !== name)
        )
    }
}
