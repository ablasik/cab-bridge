import {
    Activity,
    Box,
    FileText,
    Moon,
    Settings,
    Sun,
    TrainFront,
    Unplug,
    Usb,
    Wifi,
    Wrench
} from 'lucide-react'
import logo from '../../../../src-tauri/icons/128x128.png'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { useTheme, setTheme } from '@/hooks/use-theme'
import { useT } from '@/lib/i18n'
import { sectionOf } from '@/lib/navigation'
import { WIFI_PORT } from '@/lib/tauri'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { useDemo } from '@/features/twin/demo'

export function AppNav() {
    const t = useT(),
        { page, setPage, serialConnected, serialPort, mqttConnected } =
            useBridgeStore()
    const current = sectionOf(page)
    const theme = useTheme()
    const dark =
        theme === 'dark' ||
        (theme === 'system' &&
            window.matchMedia('(prefers-color-scheme: dark)').matches)
    const Port = serialConnected
        ? serialPort === WIFI_PORT
            ? Wifi
            : Usb
        : Unplug
    const themeLabel = t(dark ? 'Light theme' : 'Dark theme')
    return (
        <header className="app-header flex shrink-0 items-center border-b bg-card">
            <button
                className="flex items-center gap-2.5 text-xl font-bold tracking-tight"
                onClick={() => setPage('desk')}
            >
                <img alt="" src={logo} className="size-8" />
                DragonBridge
            </button>
            <nav aria-label={t('Pages')} className="flex h-full gap-1">
                {(
                    [
                        ['desk', 'Desk', Box],
                        ['vehicles', 'Vehicles', TrainFront],
                        ['service', 'Service', Wrench]
                    ] as const
                ).map(([id, label, Icon]) => (
                    <button
                        key={id}
                        type="button"
                        aria-current={id === current ? 'page' : undefined}
                        onClick={() => setPage(id)}
                        className="relative flex items-center gap-2 px-4 font-medium text-muted-foreground hover:bg-muted aria-[current=page]:font-semibold aria-[current=page]:text-primary aria-[current=page]:after:absolute aria-[current=page]:after:inset-x-2 aria-[current=page]:after:bottom-0 aria-[current=page]:after:h-[3px] aria-[current=page]:after:bg-primary"
                    >
                        <Icon size={18} />
                        {t(label)}
                    </button>
                ))}
            </nav>
            <div className="ml-auto flex items-center gap-1">
                <Button
                    size="sm"
                    variant="ghost"
                    title={t(
                        serialConnected
                            ? 'Desk connected'
                            : 'Desk not connected'
                    )}
                    onClick={() => setPage('settings')}
                >
                    <Port
                        className={
                            serialConnected
                                ? 'text-success'
                                : 'text-muted-foreground'
                        }
                    />
                    {serialConnected
                        ? serialPort === WIFI_PORT
                            ? 'Wi-Fi'
                            : 'USB'
                        : t('Disconnected')}
                </Button>
                <Button
                    size="sm"
                    variant="ghost"
                    title={t(
                        mqttConnected
                            ? 'SimRail connected'
                            : 'SimRail not connected'
                    )}
                    onClick={() => setPage('settings')}
                >
                    <Activity
                        className={
                            mqttConnected
                                ? 'text-success'
                                : 'text-muted-foreground'
                        }
                    />
                    SimRail
                    {!mqttConnected && (
                        <span className="text-muted-foreground">—</span>
                    )}
                </Button>
                <span className="mx-2 h-5 border-l" />
                <Button
                    size="icon"
                    variant="ghost"
                    title={themeLabel}
                    aria-label={themeLabel}
                    onClick={() => setTheme(dark ? 'light' : 'dark')}
                >
                    {dark ? <Sun /> : <Moon />}
                </Button>
                <Button
                    size="icon"
                    variant="ghost"
                    aria-current={page === 'settings' ? 'page' : undefined}
                    className={cn(
                        page === 'settings' && 'bg-accent text-primary'
                    )}
                    title={t('Settings')}
                    aria-label={t('Settings')}
                    onClick={() => setPage('settings')}
                >
                    <Settings />
                </Button>
            </div>
        </header>
    )
}
export function StatusBar() {
    const {
        serialConnected,
        serialPort,
        receiving,
        mqttConnected,
        commDrawerOpen,
        setCommDrawerOpen
    } = useBridgeStore()
    const t = useT(),
        demo = useDemo()
    return (
        <footer className="app-footer flex shrink-0 items-center gap-4 border-t bg-card px-(--shell-inset) text-xs text-muted-foreground">
            <span className="flex min-w-0 items-center gap-2">
                <span
                    className={cn(
                        'size-2 rounded-full bg-muted-foreground',
                        serialConnected && receiving && 'bg-success'
                    )}
                />
                <span className="truncate">
                    {demo.enabled
                        ? t('Simulated inputs · offline')
                        : serialConnected
                          ? serialPort +
                            ' · ' +
                            t(receiving ? 'Desk live' : 'No desk frames')
                          : t('Desk not connected')}
                </span>
            </span>
            <span className="truncate border-l pl-4">
                {t(
                    mqttConnected
                        ? 'SimRail connected'
                        : 'SimRail not connected'
                )}
            </span>
            <button
                type="button"
                className="ml-auto flex items-center gap-2 rounded px-2 py-1 hover:bg-muted"
                aria-expanded={commDrawerOpen}
                onClick={() => setCommDrawerOpen(!commDrawerOpen)}
            >
                <FileText size={14} />
                {t('Log')}
            </button>
        </footer>
    )
}
