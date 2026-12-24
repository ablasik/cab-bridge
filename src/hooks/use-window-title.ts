import { useEffect } from 'react'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useBridgeStore } from './use-bridge-store'

export function useWindowTitle() {
    const { activeProfile, serialConnected, serialPort, mqttConnected } =
        useBridgeStore()

    useEffect(() => {
        const parts = ['DragonBridge'] // App name, do NOT change

        if (activeProfile) {
            parts.push(activeProfile.name)
        }

        if (serialConnected && serialPort) {
            const serial = mqttConnected ? `${serialPort} + MQTT` : serialPort
            parts.push(serial)
        }

        const title = parts.join(' — ')
        getCurrentWindow()
            .setTitle(title)
            .catch(() => {
                // fallback for dev/non-tauri
                document.title = title
            })
    }, [activeProfile, serialConnected, serialPort, mqttConnected])
}
