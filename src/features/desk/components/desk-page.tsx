import { useBridgeStore } from '@/hooks/use-bridge-store'
import { EMERGENCY_BUTTON, KNOB_AXIS, useIsDesk } from '@/hooks/use-desk'
import { Stage } from '@/components/stage'
import { useT } from '@/lib/i18n'
import { readLever } from '@/lib/readout'
import { isButtonPressed } from '@/types/controller'
import type { AxisMapping } from '@/types/profile'
import { DeskPicture } from './desk-picture'
import { FirstRunGuide } from './first-run-guide'
import { ReadyState } from './ready-state'
import { VehicleList } from './vehicle-list'

export function DeskPage() {
    const t = useT()
    const { activeProfile, controllerState, serialConnected, openLever } =
        useBridgeStore()
    const isDesk = useIsDesk()
    const levers =
        activeProfile?.axes.filter((a) => a.index !== KNOB_AXIS) ?? []

    const valueOf = (axis: AxisMapping) => {
        if (!serialConnected) return ''
        const raw = controllerState.axes[axis.index] ?? -1
        const emergency =
            isDesk &&
            ((axis.outputMin < 0 && axis.offBelow === undefined) ||
                axis.neutral !== undefined) &&
            isButtonPressed(controllerState, EMERGENCY_BUTTON)
        const { value, word } = readLever(axis, raw, emergency)
        return word ? t(word) : (value ?? '')
    }

    return (
        <div className="grid h-full grid-cols-[minmax(0,1fr)_17rem]">
            <Stage>
                <header className="absolute top-6 left-8 z-10 max-w-md">
                    <h2 className="text-[26px] leading-tight font-semibold">
                        {activeProfile?.locomotive || t('Choose a vehicle')}
                    </h2>
                    <ReadyState />
                </header>
                <div className="absolute bottom-6 left-8 z-10 max-w-sm">
                    <FirstRunGuide />
                </div>
                {isDesk ? (
                    <DeskPicture levers={levers} valueOf={valueOf} />
                ) : (
                    <div className="absolute inset-x-8 top-36 grid max-w-xl gap-2">
                        {levers.map((axis) => (
                            <button
                                key={axis.index}
                                type="button"
                                onClick={() => openLever(axis.index)}
                                className="flex justify-between gap-4 rounded-lg border bg-card px-4 py-3 text-left font-semibold outline-none hover:border-primary focus-visible:ring-2 focus-visible:ring-ring"
                            >
                                {axis.name}
                                <span className="font-medium text-muted-foreground tabular-nums">
                                    {valueOf(axis)}
                                </span>
                            </button>
                        ))}
                    </div>
                )}
            </Stage>
            <VehicleList />
        </div>
    )
}
