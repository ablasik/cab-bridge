/** A W board connected over Wi-Fi (serial/wifi.rs). */
export const WIFI_PORT = 'dragonbridge.local'

interface Serial {
    listSerialPorts(): Promise<string[]>
    serialConnect(port: string, baud: number): Promise<void>
    serialDisconnect(): Promise<void>
}

/** Only the startup attempt may reset a stale Pico CDC session. Manual actions take over immediately. */
export async function autoConnect(
    serial: Serial,
    { port, baud }: { port: string; baud: number },
    signal: AbortSignal,
    receiving: (timeout: number) => Promise<boolean>,
    wait = (ms: number) =>
        new Promise<void>((resolve) => setTimeout(resolve, ms))
) {
    await wait(800)
    if (signal.aborted) return
    if (port !== WIFI_PORT && !(await serial.listSerialPorts()).includes(port))
        return
    if (signal.aborted) return
    await serial.serialConnect(port, baud)
    if (signal.aborted) return
    const healthy = await receiving(2000)
    if (signal.aborted || healthy) return

    // A successful disconnect disables auto-connect until the port is reopened.
    try {
        await serial.serialDisconnect()
        await wait(500)
    } finally {
        if (!signal.aborted) await serial.serialConnect(port, baud)
    }
}
