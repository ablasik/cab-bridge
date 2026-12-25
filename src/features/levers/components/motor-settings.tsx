import { Setting } from '@/components/stage'
import { Button } from '@/components/ui/button'
import {
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue
} from '@/components/ui/select'
import {
    motorNeedsHelp,
    type ControllerConfig,
    type LeverConfig,
    type LeverLive,
    type MotorOrder
} from '@/lib/controller'
import { useT, type TextKey } from '@/lib/i18n'
import { cn } from '@/lib/utils'

const ORDERS: Record<MotorOrder, TextKey> = {
    again: 'Try again',
    setup: 'Full check',
    update: 'Update the motor'
}

/** A lever whose notches are made by a motor. The desk itself says how it is, in the language of the app. */
export function MotorSettings({
    lever,
    live,
    feels,
    onFeel,
    onOrder
}: {
    lever: LeverConfig
    live: LeverLive | undefined
    feels: ControllerConfig['feels']
    onFeel: (feel: number) => void
    onOrder: (order: MotorOrder) => void
}) {
    const t = useT()
    const order = (what: MotorOrder) => {
        const question = t(
            'The lever moves by itself for 20 seconds, from stop to stop. Is it in its middle, and are all hands away?'
        )
        if (what !== 'setup' || window.confirm(question)) onOrder(what)
    }
    return (
        <>
            <Setting title={t('Motor of the lever')}>
                <p
                    role="status"
                    className={cn(motorNeedsHelp(live) && 'text-destructive')}
                >
                    {live?.motorText}
                </p>
                {live?.motorFix && (
                    <p className="mt-1 text-muted-foreground">
                        {live.motorFix}
                    </p>
                )}
                <div className="mt-3 flex flex-wrap gap-2">
                    {live?.motorOrders.map((what) => (
                        <Button
                            key={what}
                            variant="outline"
                            onClick={() => order(what)}
                        >
                            {t(ORDERS[what])}
                        </Button>
                    ))}
                </div>
            </Setting>
            <Setting
                title={t('Feel of the motor')}
                hint={t(
                    'Which real lever the motor imitates, as numbered in LEVERS.md. S1 is the drive lever of the Impuls, S10 its train brake.'
                )}
            >
                <Select
                    value={`${lever.feel}`}
                    onValueChange={(v) => onFeel(Number(v))}
                >
                    <SelectTrigger
                        className="w-full"
                        aria-label={t('Feel of the motor')}
                    >
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {feels.map((name, i) => (
                            <SelectItem key={name} value={`${i + 1}`}>
                                {name}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
            </Setting>
        </>
    )
}
