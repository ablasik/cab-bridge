import { open as shellOpen } from '@tauri-apps/plugin-shell'
import { Row } from '@/components/stage'
import { Button } from '@/components/ui/button'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { useController } from '@/hooks/use-controller'
import { useT } from '@/lib/i18n'
import { controllerSettingsUrl, WIFI_PORT } from '@/lib/tauri'

/** Wiring, Wi-Fi and updates restart the controller, so they stay on its own page. */
export function ControllerRow() {
    const t = useT()
    const { serialConnected, serialPort } = useBridgeStore()
    const { config } = useController(serialConnected)
    const about =
        config &&
        `${config.board}, ${t('firmware {version}', { version: config.version })}. `

    return (
        <Row
            title={t('Modules, Wi-Fi and updates')}
            hint={`${about ?? ''}${t('Opens the page of the desk in your browser.')}${serialPort === WIFI_PORT ? ` ${t('It asks for a name and a password: dragonbridge, and what the desk shows on its page Status.')}` : ''}`}
        >
            <Button
                variant="outline"
                disabled={!serialConnected}
                onClick={() => shellOpen(controllerSettingsUrl(serialPort))}
            >
                {t('Open')}
            </Button>
        </Row>
    )
}
