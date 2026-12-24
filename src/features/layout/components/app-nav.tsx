import { CheckIcon, MinusIcon } from 'lucide-react'
import { useBridgeStore, type Page } from '@/hooks/use-bridge-store'
import { useT, type TextKey } from '@/lib/i18n'
import { cn } from '@/lib/utils'

export const PAGES: { id: Page; label: TextKey }[] = [
    { id: 'desk', label: 'Desk' },
    { id: 'levers', label: 'Levers' },
    { id: 'buttons', label: 'Buttons' },
    { id: 'screen', label: 'Screen' },
    { id: 'settings', label: 'Settings' }
]

export function AppNav() {
    const t = useT()
    const { page, setPage, serialConnected, mqttConnected } = useBridgeStore()
    // The profile editor is a part of the settings.
    const current = page === 'editor' ? 'settings' : page

    return (
        <nav
            aria-label={t('Pages')}
            className="flex w-49 shrink-0 flex-col gap-0.5 border-r bg-card px-3 py-5"
        >
            <h1 className="px-3 pb-5 text-[17px] font-bold">DragonBridge</h1>
            {PAGES.map(({ id, label }) => (
                <button
                    key={id}
                    type="button"
                    aria-current={current === id ? 'page' : undefined}
                    onClick={() => setPage(id)}
                    className={cn(
                        'rounded-md px-3 py-2.5 text-left font-medium outline-none focus-visible:ring-2 focus-visible:ring-ring',
                        current === id
                            ? 'bg-primary text-primary-foreground'
                            : 'text-muted-foreground hover:bg-muted'
                    )}
                >
                    {t(label)}
                </button>
            ))}
            <div role="status" className="mt-auto grid gap-1.5 px-3 text-sm">
                <Link
                    on={serialConnected}
                    text={t(
                        serialConnected
                            ? 'Desk connected'
                            : 'Desk not connected'
                    )}
                />
                <Link
                    on={mqttConnected}
                    text={t(
                        mqttConnected
                            ? 'SimRail connected'
                            : 'SimRail not connected'
                    )}
                />
            </div>
        </nav>
    )
}

function Link({ on, text }: { on: boolean; text: string }) {
    const Icon = on ? CheckIcon : MinusIcon
    return (
        <span className="flex gap-1.5 text-muted-foreground">
            <Icon
                aria-hidden
                className={cn(
                    'mt-0.5 size-4 shrink-0',
                    on && 'stroke-3 text-success'
                )}
            />
            {text}
        </span>
    )
}
