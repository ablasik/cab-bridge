import { invoke } from '@tauri-apps/api/core'
import type {
    ControllerProfile,
    ManipulatorPreset,
    ProfileSummary,
    ValidationResult
} from '@/types/profile'
import type { Language } from '@/lib/i18n'
import type { SerialStatus } from '@/types/serial'

/** Stands in for a serial port: a W board connected over Wi-Fi (serial/wifi.rs). */
export const WIFI_PORT = 'dragonbridge.local'

/** The controller's own settings page, on its USB network or on Wi-Fi. */
export const controllerSettingsUrl = (port: string | null) =>
    `http://${port === WIFI_PORT ? WIFI_PORT : '192.168.7.1'}`

export const api = {
    setLanguage: (language: Language) =>
        invoke<void>('set_language', { language }),

    localizeProfile: (profileData: ControllerProfile) =>
        invoke<ControllerProfile>('localize_profile', { profileData }),

    listProfiles: () => invoke<ProfileSummary[]>('list_profiles'),

    loadProfile: (name: string) =>
        invoke<ControllerProfile>('load_profile', { name }),

    setActiveProfile: (name: string) =>
        invoke<ControllerProfile>('set_active_profile', { name }),

    getActiveProfile: () =>
        invoke<ControllerProfile | null>('get_active_profile'),

    getLastProfile: () => invoke<string | null>('get_last_profile'),

    /** The port of the only Raspberry Pi that is plugged in. */
    findController: () => invoke<string | null>('find_controller'),

    listSerialPorts: () => invoke<string[]>('list_serial_ports'),

    serialConnect: (port: string, baud: number) =>
        invoke<void>('serial_connect', { port, baud }),

    serialDisconnect: () => invoke<void>('serial_disconnect'),

    serialStatus: () => invoke<SerialStatus>('serial_status'),

    mqttStatus: () => invoke<boolean>('mqtt_status'),
    getBridgeMode: () => invoke<string>('get_bridge_mode'),

    setBridgeMode: (mode: string) => invoke<void>('set_bridge_mode', { mode }),

    getLastSerial: () =>
        invoke<{ port: string; baud: number; autoConnect: boolean } | null>(
            'get_last_serial'
        ),

    saveCalibration: (
        axisIndex: number,
        top: number,
        bottom: number,
        center: number,
        deadzone: number,
        stepThresholds?: number[],
        hysteresis?: number
    ) =>
        invoke<void>('save_calibration', {
            axisIndex,
            top,
            bottom,
            center,
            deadzone,
            stepThresholds: stepThresholds ?? null,
            hysteresis: hysteresis ?? null
        }),

    /** `originalName` is the name it was loaded with, null for a new profile. */
    saveProfile: (
        profileData: ControllerProfile,
        originalName: string | null
    ) => invoke<void>('save_profile', { profileData, originalName }),

    deleteProfile: (name: string) => invoke<void>('delete_profile', { name }),

    duplicateProfile: (sourceName: string, newName: string) =>
        invoke<ControllerProfile>('duplicate_profile', { sourceName, newName }),

    validateProfile: (profileData: ControllerProfile) =>
        invoke<ValidationResult>('validate_profile', { profileData }),

    importProfile: (path: string) =>
        invoke<ControllerProfile>('import_profile', { path }),

    exportProfile: (name: string, path: string) =>
        invoke<void>('export_profile', { name, path }),

    getManipulatorPresets: () =>
        invoke<ManipulatorPreset[]>('get_manipulator_presets')
}
