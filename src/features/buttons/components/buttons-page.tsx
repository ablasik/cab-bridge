import { useEffect, useRef, useState } from 'react'
import { DESK_BUTTONS } from '@/assets/desk'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { EMERGENCY_BUTTON, useIsDesk } from '@/hooks/use-desk'
import { useProfileDraft } from '@/hooks/use-profile-draft'
import { useT } from '@/lib/i18n'
import { isButtonPressed, MAX_BUTTONS } from '@/types/controller'
import { ButtonPanel } from './button-panel'
import { ButtonSettings } from './button-settings'
import { ExtraButtons } from './extra-buttons'

export function useButtons() {
    const t = useT()
    const { controllerState, serialConnected, page } = useBridgeStore()
    const { profile } = useProfileDraft()
    const isDesk = useIsDesk()
    const [selected, setSelected] = useState<number | null>(null)

    const inPicture = isDesk ? DESK_BUTTONS.map((b) => b.index) : []
    // On the desk that number is the end of a lever, not a button.
    const extra = (profile?.buttons ?? [])
        .map((b) => b.index)
        .filter(
            (i) => !inPicture.includes(i) && !(isDesk && i === EMERGENCY_BUTTON)
        )
    const pressed = Array.from({ length: MAX_BUTTONS }, (_, i) => i).filter(
        (i) =>
            serialConnected &&
            isButtonPressed(controllerState, i) &&
            !(isDesk && i === EMERGENCY_BUTTON)
    )
    // A contact without a function shows up when it is pressed, and stays while it is selected.
    const others = [
        ...new Set([
            ...extra,
            ...[...pressed, ...(selected === null ? [] : [selected])].filter(
                (i) => !inPicture.includes(i)
            )
        ])
    ].sort((a, b) => a - b)
    const index = selected ?? (isDesk ? 6 : others[0])

    // Pressing a button on the desk selects it here.
    const before = useRef(pressed)
    const signature = pressed.join()
    useEffect(() => {
        const now = signature ? signature.split(',').map(Number) : []
        const fresh = now.find((i) => !before.current.includes(i))
        before.current = now
        if (page === 'buttons' && fresh !== undefined) setSelected(fresh)
    }, [signature, page])

    const nameOf = (i: number) => {
        if (isDesk && i === EMERGENCY_BUTTON) return t('End of a lever')
        const known = isDesk && DESK_BUTTONS.find((b) => b.index === i)
        return known ? t(known.name) : t('Button {n}', { n: i })
    }

    return { isDesk, index, pressed, setSelected, others, nameOf, profile }
}
export function ButtonView({
    buttons
}: {
    buttons: ReturnType<typeof useButtons>
}) {
    const { isDesk, index, pressed, setSelected, others, nameOf } = buttons
    return (
        <div className="absolute inset-0 flex flex-col">
            {isDesk && (
                <ButtonPanel
                    selected={index}
                    pressed={pressed}
                    onSelect={setSelected}
                />
            )}
            <ExtraButtons
                indexes={others}
                selected={index}
                pressed={pressed}
                fill={!isDesk}
                nameOf={nameOf}
                onSelect={setSelected}
            />
        </div>
    )
}
export function ButtonsPage({
    buttons
}: {
    buttons: ReturnType<typeof useButtons>
}) {
    const { index, profile, nameOf, isDesk } = buttons
    const t = useT()
    return (
        <>
            {index !== undefined && profile ? (
                <ButtonSettings
                    key={index}
                    index={index}
                    name={nameOf(index)}
                    nameOf={nameOf}
                    lamps={isDesk}
                />
            ) : (
                <p className="p-6.5 text-muted-foreground">
                    {t('Press a button on the controller to select it.')}
                </p>
            )}
        </>
    )
}
