import type { ComponentType, MouseEvent } from 'react'
import { ButtonsPage } from '@/features/buttons/components/buttons-page'
import { CommDrawer } from '@/features/comm-drawer/components/comm-drawer'
import { DeskPage } from '@/features/desk/components/desk-page'
import { EditorLayout } from '@/features/editor/components/editor-layout'
import { AppNav } from '@/features/layout/components/app-nav'
import { SaveBar } from '@/features/layout/components/save-bar'
import { LeversPage } from '@/features/levers/components/levers-page'
import { ScreenPage } from '@/features/screen/components/screen-page'
import { SettingsPage } from '@/features/settings/components/settings-page'
import { useBridgeStore, type Page } from '@/hooks/use-bridge-store'
import { useFirstRunTracker } from '@/hooks/use-first-run'

const PAGES: Record<Page, ComponentType> = {
    desk: DeskPage,
    levers: LeversPage,
    buttons: ButtonsPage,
    screen: ScreenPage,
    settings: SettingsPage,
    editor: EditorLayout
}

/** The webview's Back/Reload menu has no place in a desktop app; keep it for text. */
function suppressBrowserMenu(e: MouseEvent) {
    if (import.meta.env.DEV) return
    if ((e.target as Element).closest('input, textarea, .select-text')) return
    e.preventDefault()
}

export function LayoutRoute() {
    const { page } = useBridgeStore()
    useFirstRunTracker()
    const Current = PAGES[page]

    return (
        <div
            className="flex h-screen w-full overflow-hidden text-[15px]"
            onContextMenu={suppressBrowserMenu}
        >
            <AppNav />
            <div className="flex min-w-0 flex-1 flex-col">
                <main className="min-h-0 flex-1">
                    <Current />
                </main>
                <SaveBar />
                <CommDrawer />
            </div>
        </div>
    )
}

export const Component = LayoutRoute
