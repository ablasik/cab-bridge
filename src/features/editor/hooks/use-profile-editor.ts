import { useCallback, useEffect, useRef, useState } from 'react'
import { ask } from '@tauri-apps/plugin-dialog'
import { toast } from 'sonner'
import { config, locales } from 'zod'
import { api } from '@/lib/tauri'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import type { ControllerProfile, ValidationResult } from '@/types/profile'
import { profileSchema } from '../schemas/profile-schema'
import { getLanguage, tMessage, useLanguage, t } from '@/lib/i18n'

export type EditorSubTab =
    | 'general'
    | 'controller'
    | 'axes'
    | 'buttons'
    | 'groups'
    | 'leds'
    | 'gauges'
    | 'screen'
    | 'drivingState'

export interface ProfileEditorState {
    selectedName: string | null
    draft: ControllerProfile | null
    isDirty: boolean
    activeSubTab: EditorSubTab
    validationResult: ValidationResult | null
    selectProfile: (name: string) => Promise<void>
    createNew: () => Promise<void>
    updateDraft: (updater: (d: ControllerProfile) => ControllerProfile) => void
    save: () => Promise<void>
    saveAs: (newName: string) => Promise<void>
    revert: () => Promise<void>
    activate: () => Promise<void>
    deleteSelected: () => Promise<void>
    duplicateSelected: (newName: string) => Promise<void>
    setActiveSubTab: (tab: EditorSubTab) => void
}

const DEFAULT_PROFILE: ControllerProfile = {
    name: '',
    language: 'en',
    version: '1.0',
    simulator: 'SimRail',
    description: '',
    locomotive: '',
    axes: [],
    buttons: [],
    leds: [],
    gauges: [],
    screenControls: [],
    buttonGroups: [],
    drivingState: {
        pipePressureThreshold: 4.7,
        cylinderPressureThreshold: 0.3,
        edMotorCurrentThreshold: 50,
        edSpeedThreshold: 15,
        emergencyBrakeNorm: 0.95,
        tractionThrottleNorm: 0.05,
        tractionMotorThreshold: 40,
        energyFlow: []
    }
}

function schemaErrors(profile: ControllerProfile): string[] {
    config(getLanguage() === 'pl' ? locales.pl() : locales.en())
    const parsed = profileSchema.safeParse(profile)
    if (parsed.success) return []
    return parsed.error.issues.map((i) => {
        const path = i.path.join('.')
        return path ? `${path}: ${i.message}` : i.message
    })
}

export function useProfileEditor(): ProfileEditorState {
    const {
        activeProfile,
        setActiveProfile,
        reloadActive,
        refreshProfiles,
        guardPage
    } = useBridgeStore()
    const [selectedName, setSelectedName] = useState<string | null>(null)
    const [draft, setDraft] = useState<ControllerProfile | null>(null)
    const [isDirty, setIsDirty] = useState(false)
    const [activeSubTab, setActiveSubTab] = useState<EditorSubTab>('general')
    const [validationResult, setValidationResult] =
        useState<ValidationResult | null>(null)
    const validateTimer = useRef<ReturnType<typeof setTimeout> | null>(null)
    const dirtyRef = useRef(false)
    const language = useLanguage()

    // Keep ref in sync so window-close handler sees latest value
    useEffect(() => {
        dirtyRef.current = isDirty
    }, [isDirty])

    const mayDiscard = useCallback(
        async () =>
            !dirtyRef.current ||
            ask(t('You have unsaved changes. Discard them?'), {
                title: t('Unsaved changes'),
                kind: 'warning'
            }),
        []
    )

    // Leaving the page or closing the window drops the draft
    useEffect(() => {
        guardPage(mayDiscard)
        return () => guardPage(null)
    }, [guardPage, mayDiscard])

    const runValidation = useCallback(async (profile: ControllerProfile) => {
        const zodErrors = schemaErrors(profile)

        // Backend validation (always runs, catches things Zod doesn't)
        try {
            const result = await api.validateProfile(profile)
            const errors = [...zodErrors, ...result.errors]
            setValidationResult({
                isValid: errors.length === 0,
                errors,
                warnings: result.warnings
            })
        } catch {
            setValidationResult({
                isValid: zodErrors.length === 0,
                errors: zodErrors,
                warnings: []
            })
        }
    }, [])

    const selectProfile = useCallback(
        async (name: string) => {
            if (!(await mayDiscard())) return
            const profile = await api.loadProfile(name)
            setSelectedName(name)
            setDraft(structuredClone(profile))
            setIsDirty(false)
            setActiveSubTab('general')
            runValidation(profile)
        },
        [runValidation, mayDiscard]
    )

    // Auto-select active profile when editor opens with nothing selected
    useEffect(() => {
        if (!selectedName && !draft && activeProfile) {
            const name = activeProfile.name
            api.loadProfile(name).then((profile) => {
                setSelectedName(name)
                setDraft(structuredClone(profile))
                setIsDirty(false)
                setActiveSubTab('general')
                runValidation(profile)
            })
        }
    }, [selectedName, draft, activeProfile, runValidation])

    const createNew = useCallback(async () => {
        if (!(await mayDiscard())) return
        setSelectedName(null)
        setDraft({
            ...structuredClone(DEFAULT_PROFILE),
            language: getLanguage()
        })
        setIsDirty(true)
        setValidationResult(null)
        setActiveSubTab('general')
    }, [mayDiscard])

    const updateDraft = useCallback(
        (updater: (d: ControllerProfile) => ControllerProfile) => {
            setDraft((prev) => {
                if (!prev) return prev
                const next = updater(structuredClone(prev))
                setIsDirty(true)

                // Debounced validation
                if (validateTimer.current) clearTimeout(validateTimer.current)
                validateTimer.current = setTimeout(
                    () => runValidation(next),
                    300
                )

                return next
            })
        },
        [runValidation]
    )

    const save = useCallback(async () => {
        if (!draft) return
        const [error] = schemaErrors(draft)
        if (error) return void toast.error(error)
        try {
            await api.saveProfile(draft, selectedName)
            setSelectedName(draft.name)
            setIsDirty(false)
            await refreshProfiles()
            // The vehicle in use follows its profile at once.
            if (activeProfile && selectedName === activeProfile.name)
                await setActiveProfile(draft.name)
            toast.success(t('Saved "{name}"', { name: draft.name }))
        } catch (err) {
            toast.error(tMessage(String(err)))
        }
    }, [draft, selectedName, refreshProfiles, activeProfile, setActiveProfile])

    const saveAs = useCallback(
        async (newName: string) => {
            if (!draft) return
            const copy = { ...structuredClone(draft), name: newName }
            const [error] = schemaErrors(copy)
            if (error) return void toast.error(error)
            try {
                await api.saveProfile(copy, null)
                setDraft(copy)
                setSelectedName(newName)
                setIsDirty(false)
                await refreshProfiles()
                toast.success(t('Saved as "{name}"', { name: newName }))
            } catch (err) {
                toast.error(tMessage(String(err)))
            }
        },
        [draft, refreshProfiles]
    )

    const revert = useCallback(async () => {
        if (!selectedName) return
        const profile = await api.loadProfile(selectedName)
        setDraft(structuredClone(profile))
        setIsDirty(false)
        setValidationResult(null)
    }, [selectedName])

    const activate = useCallback(async () => {
        if (!draft) return
        try {
            await setActiveProfile(draft.name)
            toast.success(t('Activated "{name}"', { name: draft.name }))
        } catch (err) {
            toast.error(tMessage(String(err)))
        }
    }, [draft, setActiveProfile])

    const deleteSelected = useCallback(async () => {
        if (!selectedName) return
        try {
            await api.deleteProfile(selectedName)
            setSelectedName(null)
            setDraft(null)
            setIsDirty(false)
            await refreshProfiles()
            if (selectedName === activeProfile?.name) await reloadActive()
            toast.success(t('Deleted "{name}"', { name: selectedName }))
        } catch (err) {
            toast.error(tMessage(String(err)))
        }
    }, [selectedName, activeProfile, reloadActive, refreshProfiles])

    const duplicateSelected = useCallback(
        async (newName: string) => {
            if (!selectedName || !(await mayDiscard())) return
            try {
                const copy = await api.duplicateProfile(selectedName, newName)
                await refreshProfiles()
                setSelectedName(newName)
                setDraft(structuredClone(copy))
                setIsDirty(false)
                toast.success(t('Duplicated as "{name}"', { name: newName }))
            } catch (err) {
                toast.error(tMessage(String(err)))
            }
        },
        [selectedName, refreshProfiles, mayDiscard]
    )

    // The names of the draft follow the language, also with unsaved changes
    const draftRef = useRef(draft)
    useEffect(() => {
        draftRef.current = draft
    }, [draft])
    useEffect(() => {
        if (!draftRef.current) return
        api.localizeProfile(draftRef.current).then((localized) => {
            setDraft(localized)
            runValidation(localized)
        })
    }, [language, runValidation])

    // Listen for global keyboard shortcut events (Ctrl+S, Ctrl+N)
    useEffect(() => {
        const onSave = () => {
            if (dirtyRef.current) save()
        }
        const onNew = () => createNew()
        window.addEventListener('editor:save', onSave)
        window.addEventListener('editor:new', onNew)
        return () => {
            window.removeEventListener('editor:save', onSave)
            window.removeEventListener('editor:new', onNew)
        }
    }, [save, createNew])

    return {
        selectedName,
        draft,
        isDirty,
        activeSubTab,
        validationResult,
        selectProfile,
        createNew,
        updateDraft,
        save,
        saveAs,
        revert,
        activate,
        deleteSelected,
        duplicateSelected,
        setActiveSubTab
    }
}
