import { HapticEditor } from '@/features/haptics/editor'
import { VehicleList } from '@/features/desk/components/vehicle-list'
import { ServicePage } from '@/features/twin/service-page'
import {
    DemoBar,
    DemoProvider,
    DemoInputs,
    useDemo
} from '@/features/twin/demo'
import { DemoScreen } from '@/features/twin/twin-page'
import type { ComponentType, MouseEvent } from 'react'
import { CommDrawer } from '@/features/comm-drawer/components/comm-drawer'
import { DeskPage } from '@/features/desk/components/desk-page'
import { EditorLayout } from '@/features/editor/components/editor-layout'
import { AppNav, StatusBar } from '@/features/layout/components/app-nav'
import { SaveBar } from '@/features/layout/components/save-bar'
import { SettingsPage } from '@/features/settings/components/settings-page'
import { useBridgeStore, type Page } from '@/hooks/use-bridge-store'
import { useFirstRunTracker } from '@/hooks/use-first-run'

const PAGES: Record<Page, ComponentType> = {
    desk: DeskPage,
    vehicles: VehicleList,
    service: ServicePage,
    twin: DeskPage,
    levers: DeskPage,
    buttons: DeskPage,
    screen: DeskPage,
    settings: SettingsPage,
    haptics: HapticEditor,
    editor: EditorLayout
}

/** The webview's Back/Reload menu has no place in a desktop app; keep it for text. */
function suppressBrowserMenu(e: MouseEvent) {
    if (import.meta.env.DEV) return
    if ((e.target as Element).closest('input, textarea, .select-text')) return
    e.preventDefault()
}

export function LayoutRoute() {
    return (
        <DemoProvider>
            <Layout />
        </DemoProvider>
    )
}

function Layout() {
    const demo = useDemo()
    const { page, commDrawerOpen } = useBridgeStore()
    useFirstRunTracker()
    if (page === 'haptics') return <HapticEditor />
    const Current = !demo.enabled
        ? PAGES[page]
        : page === 'buttons' || page === 'levers'
          ? DemoInputs
          : page === 'screen'
            ? DemoScreen
            : DeskPage

    return (
        <div
            className="flex h-screen w-full flex-col overflow-hidden text-[15px]"
            onContextMenu={suppressBrowserMenu}
        >
            <AppNav />
            <div className="flex min-h-0 min-w-0 flex-1 flex-col">
                <DemoBar />
                <main className="min-h-0 flex-1">
                    <Current />
                </main>
                <SaveBar />
                <StatusBar />
                {commDrawerOpen && <CommDrawer />}
            </div>
        </div>
    )
}
