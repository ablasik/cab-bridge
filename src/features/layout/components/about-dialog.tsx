import { useEffect, useState } from 'react'
import { open as shellOpen } from '@tauri-apps/plugin-shell'
import {
    Dialog,
    DialogContent,
    DialogHeader,
    DialogTitle,
    DialogTrigger
} from '@/components/ui/dialog'
import { Button } from '@/components/ui/button'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { cn } from '@/lib/utils'
import { DragonIcon } from './dragon-icon'
import { LicensesView } from './licenses-view'
import { useT } from '@/lib/i18n'

export const APP_VERSION = '0.1.0'

function formatUptime(startMs: number): string {
    const elapsed = Math.floor((Date.now() - startMs) / 1000)
    const h = Math.floor(elapsed / 3600)
    const m = Math.floor((elapsed % 3600) / 60)
    if (h > 0) return `${h}h ${m}m`
    return `${m}m`
}

export function AboutDialog({ children }: { children: React.ReactNode }) {
    const t = useT()
    const {
        activeProfile,
        serialConnected,
        serialPort,
        mqttConnected,
        bridgeMode
    } = useBridgeStore()
    const [licenses, setLicenses] = useState(false)
    const [startTime] = useState(() => Date.now())
    const [uptime, setUptime] = useState(() => formatUptime(Date.now()))

    useEffect(() => {
        const interval = setInterval(() => {
            setUptime(formatUptime(startTime))
        }, 30000)
        return () => clearInterval(interval)
    }, [startTime])

    const modeLabel = bridgeMode === 'Mqtt' ? 'MQTT' : t('Off')

    return (
        <Dialog onOpenChange={() => setLicenses(false)}>
            <DialogTrigger asChild>{children}</DialogTrigger>
            <DialogContent
                className={cn(
                    'max-h-[calc(100dvh-3rem)] gap-0 overflow-auto p-6',
                    licenses ? 'sm:max-w-2xl' : 'sm:max-w-sm'
                )}
            >
                {licenses ? (
                    <>
                        <DialogHeader>
                            <DialogTitle>{t('Licences')}</DialogTitle>
                        </DialogHeader>
                        <LicensesView />
                        <Button
                            variant="outline"
                            className="mt-3 self-end"
                            onClick={() => setLicenses(false)}
                        >
                            {t('Back')}
                        </Button>
                    </>
                ) : (
                    <>
                        <DialogHeader className="items-center gap-2">
                            <DragonIcon size={96} className="text-primary" />
                            <DialogTitle className="text-xl font-bold tracking-tight">
                                <span className="text-foreground">Dragon</span>
                                <span className="text-primary">
                                    {t('Bridge')}
                                </span>
                            </DialogTitle>
                            <p className="font-caption text-muted-foreground">
                                v{APP_VERSION}
                            </p>
                        </DialogHeader>

                        {/* Tagline */}
                        <p className="mt-3 text-center text-sm text-muted-foreground">
                            {t('Bridge between your hardware and the rails')}
                        </p>

                        {/* Status badges */}
                        <div className="mt-4 flex flex-wrap items-center justify-center gap-2">
                            <StatusBadge
                                label={
                                    serialConnected
                                        ? t('Serial: {port}', {
                                              port: serialPort ?? ''
                                          })
                                        : t('Serial: {port}', { port: '---' })
                                }
                                active={serialConnected}
                            />
                            <StatusBadge
                                label={mqttConnected ? 'MQTT' : 'MQTT: ---'}
                                active={mqttConnected}
                            />
                            <StatusBadge label={modeLabel} active />
                        </div>

                        {/* System info */}
                        <div className="mt-4 rounded-md bg-muted p-3 font-mono font-caption">
                            <InfoRow
                                label={t('Profile')}
                                value={activeProfile?.name ?? '—'}
                            />
                            <InfoRow label={t('Uptime')} value={uptime} />
                        </div>

                        {/* Footer links */}
                        <div className="mt-4 flex items-center justify-center gap-4">
                            <FooterLink
                                label="GitHub"
                                url="https://github.com/ablasik/dragon-bridge"
                            />
                            <FooterLink
                                label="Discord"
                                url="https://discord.gg/simrail"
                            />
                            <Button
                                variant="link"
                                className="h-auto p-0 font-caption"
                                onClick={() => setLicenses(true)}
                            >
                                {t('Licences')}
                            </Button>
                        </div>

                        <p className="mt-3 text-center font-caption text-muted-foreground">
                            {t('Made in Poland')}
                        </p>
                    </>
                )}
            </DialogContent>
        </Dialog>
    )
}

function StatusBadge({ label, active }: { label: string; active: boolean }) {
    return (
        <span
            className={cn(
                'rounded-full px-2.5 py-0.5 font-caption font-medium',
                active
                    ? 'bg-primary/15 text-primary'
                    : 'bg-muted text-muted-foreground'
            )}
        >
            {label}
        </span>
    )
}

function InfoRow({ label, value }: { label: string; value: string }) {
    return (
        <div className="flex justify-between gap-4 py-1">
            <span className="text-muted-foreground">{label}</span>
            <span className="min-w-0 text-right text-foreground [overflow-wrap:anywhere]">
                {value}
            </span>
        </div>
    )
}

function FooterLink({ label, url }: { label: string; url: string }) {
    return (
        <Button
            variant="link"
            className="h-auto p-0 font-caption"
            onClick={() => shellOpen(url)}
        >
            {label}
        </Button>
    )
}
