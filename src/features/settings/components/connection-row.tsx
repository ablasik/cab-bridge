import { useCallback, useEffect, useState } from 'react'
import { Loader2Icon } from 'lucide-react'
import { toast } from 'sonner'
import { Row } from '@/components/stage'
import { Button } from '@/components/ui/button'
import {
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue
} from '@/components/ui/select'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { tMessage, useT } from '@/lib/i18n'
import { api, WIFI_PORT } from '@/lib/tauri'

export function ConnectionRow() {
    const t = useT()
    const { serialConnected, serialPort, serialConnect, serialDisconnect } =
        useBridgeStore()
    const [ports, setPorts] = useState<string[]>([])
    const [chosen, setChosen] = useState('')
    const [busy, setBusy] = useState(false)

    const refresh = useCallback(
        () =>
            Promise.all([
                api.getLastSerial().catch(() => null),
                api.listSerialPorts().catch(() => []),
                api.findController().catch(() => null)
            ]).then(([last, listed, controller]) => {
                setPorts(listed)
                setChosen((old) => old || (controller ?? last?.port ?? ''))
            }),
        []
    )
    useEffect(() => {
        refresh()
    }, [refresh])

    const toggle = async () => {
        setBusy(true)
        try {
            if (serialConnected) await serialDisconnect()
            else await serialConnect(chosen, 115200)
        } catch (error) {
            toast.error(tMessage(String(error)))
        } finally {
            setBusy(false)
        }
    }
    const value = (serialConnected && serialPort) || chosen
    // The last port stays listed when it is unplugged, so its name is visible.
    const listed = [
        ...new Set([...ports, value, WIFI_PORT].filter((p) => p !== ''))
    ]

    return (
        <Row
            title={t('Connection to the desk')}
            hint={t(serialConnected ? 'Desk connected' : 'Desk not connected')}
        >
            <Select
                value={value}
                onValueChange={setChosen}
                onOpenChange={(open) => open && refresh()}
                disabled={serialConnected}
            >
                <SelectTrigger aria-label={t('Port')} className="w-44">
                    <SelectValue placeholder={t('Select port')} />
                </SelectTrigger>
                <SelectContent>
                    {listed.map((p) => (
                        <SelectItem key={p} value={p}>
                            {p === WIFI_PORT ? 'Wi-Fi' : p}
                        </SelectItem>
                    ))}
                </SelectContent>
            </Select>
            <Button
                variant={serialConnected ? 'outline' : 'default'}
                onClick={toggle}
                disabled={busy || (!serialConnected && !chosen)}
            >
                {busy && <Loader2Icon className="animate-spin" />}
                {t(serialConnected ? 'Disconnect' : 'Connect')}
            </Button>
        </Row>
    )
}
