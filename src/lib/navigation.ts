export type Page =
    | 'desk'
    | 'twin'
    | 'levers'
    | 'buttons'
    | 'screen'
    | 'vehicles'
    | 'service'
    | 'settings'
    | 'editor'
    | 'haptics'

// Preserve the original modifier + 1..6 bindings, even though related views
// now share the same top-level tab.
export const shortcuts: Page[] = [
    'desk',
    'levers',
    'buttons',
    'screen',
    'settings',
    'twin',
    'vehicles',
    'service'
]
export function sectionOf(page: Page) {
    switch (page) {
        case 'editor':
        case 'vehicles':
            return 'vehicles'
        case 'settings':
        case 'service':
            return page
        default:
            return 'desk'
    }
}

export function moveItem<T>(source: T[], from: number, to: number) {
    if (
        from === to ||
        from < 0 ||
        to < 0 ||
        from >= source.length ||
        to >= source.length
    )
        return source
    const next = source.slice()
    const [item] = next.splice(from, 1)
    next.splice(to, 0, item)
    return next
}

/** Same five-row window as firstControl() in display.cpp. */
export function screenWindow<T extends { hidden?: boolean }>(
    controls: T[],
    selected: number
) {
    const visible = controls.filter((c) => !c.hidden)
    const at = visible.indexOf(controls[selected])
    const first = Math.min(
        Math.floor(Math.max(at, 0) / 5) * 5,
        Math.max(0, visible.length - 5)
    )
    return {
        items: visible.slice(first, first + 5),
        selected: at < 0 ? -1 : at - first
    }
}
