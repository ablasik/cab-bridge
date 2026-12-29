import { TriangleAlertIcon } from 'lucide-react'
import { toast } from 'sonner'
import { Setting } from '@/components/stage'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import {
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue
} from '@/components/ui/select'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import type { useController } from '@/hooks/use-controller'
import { useProfileDraft } from '@/hooks/use-profile-draft'
import {
    controllerApi,
    LEVER_STATUS,
    type LeverConfig,
    type LeverPoint
} from '@/lib/controller'
import { cruiseFromStop, needsManualNeutral, isCalibrated } from '@/lib/lever'
import { assignLever } from '@/lib/functions'
import { tMessage, useT, type TextKey } from '@/lib/i18n'
import type { AxisMapping } from '@/types/profile'
import { StepSettings } from './step-settings'
import { TravelSettings } from './travel-settings'
import { ZoneSettings } from './zone-settings'

const PROBLEMS: Record<number, TextKey> = {
    [LEVER_STATUS.noSensor]:
        'The desk gets no angle from this lever. Its settings page names the reason under Diagnosis.',
    [LEVER_STATUS.noMagnet]:
        'The sensor does not see the magnet of this lever. Check that the cap with the magnet sits on the axle up to its stop.',
    [LEVER_STATUS.notCalibrated]:
        'Store both ends of the travel to use this lever.',
    [LEVER_STATUS.searching]:
        'This lever looks for its zero and moves by itself. Keep your hands off it for some seconds.',
    [LEVER_STATUS.noPower]:
        'This lever needs a USB-C charger with 20 V and 1.5 A (30 W or more).'
}

export function LeverSettings({
    calibration,
    index,
    axis,
    axes,
    twoEnds,
    step,
    controller
}: {
    calibration: boolean
    index: number
    axis: AxisMapping | undefined
    axes: AxisMapping[]
    twoEnds: boolean
    step: number | undefined
    controller: ReturnType<typeof useController>
}) {
    const t = useT()
    const { serialConnected } = useBridgeStore()
    const { change } = useProfileDraft()
    const { config, state, failed, reload } = controller
    const lever = config?.levers[index]
    const live = state?.levers[index]
    const problem =
        live?.status === LEVER_STATUS.notCalibrated &&
        lever &&
        isCalibrated(lever) &&
        needsManualNeutral(lever)
            ? 'Both stops are stored. Set neutral at the detent to enable this lever.'
            : live && PROBLEMS[live.status]

    /** The controller stores it at once and answers when it is done. */
    const send = async (command: Promise<void>) => {
        try {
            await command
        } catch (error) {
            toast.error(tMessage(String(error)))
        }
        await reload()
    }
    const set = (next: Partial<LeverConfig>) =>
        send(controllerApi.setLever(index, next))
    const store = (point: LeverPoint) =>
        send(controllerApi.calibrate(index, point))

    return (
        <>
            {calibration && !serialConnected && (
                <p className="mt-2 text-muted-foreground">
                    {t('Connect the desk to set its range and zones.')}
                </p>
            )}
            {calibration && failed && (
                <Alert className="mt-4">
                    <TriangleAlertIcon />
                    <AlertTitle>
                        {t('The settings of the desk are not reachable')}
                    </AlertTitle>
                    <AlertDescription>
                        {t(
                            'The levers still work. Windows 10 has no driver for the USB network of the desk: connect over Wi-Fi there.'
                        )}
                    </AlertDescription>
                </Alert>
            )}
            {problem && (
                <Alert variant="destructive" className="mt-4">
                    <TriangleAlertIcon />
                    <AlertTitle>{t(problem)}</AlertTitle>
                </Alert>
            )}

            {calibration && lever && lever.source !== 0 && (
                <>
                    <TravelSettings
                        lever={lever}
                        raw={live?.raw}
                        onStore={store}
                    />
                    {!lever.brake && !cruiseFromStop(lever) && (
                        <ZoneSettings
                            lever={lever}
                            desk={config.layout === 1}
                            onChange={set}
                        />
                    )}
                </>
            )}
            {!calibration && axis && axis.stepLabels.length > 1 && (
                <StepSettings axis={axis} step={step} />
            )}

            {calibration && lever && lever.source !== 0 && (
                <Setting
                    title={t('Type')}
                    hint={t(
                        'Changing it clears the stored range. A lever with neutral gives no power when its sensor fails, any other stays where it was.'
                    )}
                >
                    <Select
                        value={twoEnds ? 'ends' : 'neutral'}
                        onValueChange={(v) => set({ brake: v === 'ends' })}
                    >
                        <SelectTrigger
                            className="w-full"
                            aria-label={t('Type')}
                        >
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                            <SelectItem value="neutral">
                                {t('Driving, with a neutral position')}
                            </SelectItem>
                            <SelectItem value="ends">
                                {t('Train brake or other, two ends')}
                            </SelectItem>
                        </SelectContent>
                    </Select>
                </Setting>
            )}
            {!calibration && (
                <Setting title={t('Function in the game')}>
                    <Select
                        value={axis ? `${axis.index}` : ''}
                        onValueChange={(from) =>
                            change((p) => assignLever(p, index, Number(from)))
                        }
                    >
                        <SelectTrigger
                            className="w-full"
                            aria-label={t('Function in the game')}
                        >
                            <SelectValue placeholder={t('Not used')} />
                        </SelectTrigger>
                        <SelectContent>
                            {axes.map((a) => (
                                <SelectItem key={a.index} value={`${a.index}`}>
                                    {a.name}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                </Setting>
            )}
        </>
    )
}
