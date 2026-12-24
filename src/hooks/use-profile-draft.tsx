import {
    createContext,
    useCallback,
    useContext,
    useEffect,
    useRef,
    useState,
    type ReactNode
} from 'react'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { ask } from '@tauri-apps/plugin-dialog'
import { toast } from 'sonner'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { t, tMessage } from '@/lib/i18n'
import { api } from '@/lib/tauri'
import type { ControllerProfile } from '@/types/profile'

interface ProfileDraft {
    /** The active vehicle with the changes that are not saved yet. */
    profile: ControllerProfile | null
    dirty: boolean
    change: (update: (p: ControllerProfile) => ControllerProfile) => void
    save: () => Promise<void>
    discard: () => void
    /** True when nothing would get lost. Asks when there are unsaved changes, and drops them on a yes. */
    leave: () => Promise<boolean>
}

const DraftContext = createContext<ProfileDraft | null>(null)

export function useProfileDraft(): ProfileDraft {
    const draft = useContext(DraftContext)
    if (!draft) throw new Error('useProfileDraft needs ProfileDraftProvider')
    return draft
}

export function ProfileDraftProvider({ children }: { children: ReactNode }) {
    const { activeProfile, setActiveProfile, refreshProfiles, mayLeavePage } =
        useBridgeStore()
    // Belongs to one loaded profile: another vehicle or language starts without changes.
    const [draft, setDraft] = useState<{
        of: ControllerProfile
        profile: ControllerProfile
    } | null>(null)
    const current = draft && draft.of === activeProfile ? draft.profile : null
    const dirty = current !== null
    const profile = current ?? activeProfile

    const change = useCallback<ProfileDraft['change']>(
        (update) =>
            setDraft((old) => {
                if (!activeProfile) return null
                const from =
                    old?.of === activeProfile ? old.profile : activeProfile
                return { of: activeProfile, profile: update(from) }
            }),
        [activeProfile]
    )
    const discard = useCallback(() => setDraft(null), [])

    const save = useCallback(async () => {
        if (!current) return
        try {
            await api.saveProfile(current, current.name)
            await setActiveProfile(current.name)
            await refreshProfiles()
            toast.success(t('Changes saved'))
        } catch (error) {
            toast.error(tMessage(String(error)))
        }
    }, [current, setActiveProfile, refreshProfiles])

    const leave = useCallback(async () => {
        if (!dirty) return true
        const yes = await ask(t('You have unsaved changes. Discard them?'), {
            title: t('Unsaved changes'),
            kind: 'warning'
        })
        if (yes) setDraft(null)
        return yes
    }, [dirty])

    const leaveRef = useRef(leave)
    useEffect(() => {
        leaveRef.current = leave
    }, [leave])
    useEffect(() => {
        const unlisten = getCurrentWindow().onCloseRequested(async (event) => {
            // One listener for the whole app: each one closes the window when it has nothing to ask.
            if (!(await leaveRef.current()) || !(await mayLeavePage()))
                event.preventDefault()
        })
        return () => {
            unlisten.then((stop) => stop())
        }
    }, [mayLeavePage])

    return (
        <DraftContext.Provider
            value={{ profile, dirty, change, save, discard, leave }}
        >
            {children}
        </DraftContext.Provider>
    )
}
