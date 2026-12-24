import { DESK_BUTTONS, PICTURES } from '@/assets/desk'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { useProfileDraft } from '@/hooks/use-profile-draft'
import { lampColor } from '@/lib/colors'
import { useT } from '@/lib/i18n'
import { cn } from '@/lib/utils'

/** The desk from above. Buttons light up like the real ones. */
export function ButtonPanel({
    selected,
    pressed,
    onSelect
}: {
    selected: number | undefined
    pressed: number[]
    onSelect: (index: number) => void
}) {
    const t = useT()
    const { simulatorState } = useBridgeStore()
    const { profile } = useProfileDraft()

    return (
        <div className="flex min-h-0 flex-1 items-center justify-center [container-type:size]">
            <div className="relative aspect-[16/10] w-[min(100cqw,160cqh)]">
                <img
                    src={PICTURES.panel}
                    alt={t('Buttons of the desk')}
                    draggable={false}
                    className="size-full mask-b-from-88%"
                />
                {DESK_BUTTONS.map(({ index, name, x, y }) => {
                    const lamp = profile?.leds.find(
                        (l) =>
                            l.button === index &&
                            simulatorState.lamps[l.mqttTopic]
                    )
                    return (
                        <button
                            key={index}
                            type="button"
                            aria-label={t(name)}
                            aria-pressed={selected === index}
                            onClick={() => onSelect(index)}
                            style={{ left: `${x}%`, top: `${y}%` }}
                            className={cn(
                                'absolute aspect-square w-[5.6%] -translate-1/2 rounded-full outline-none hover:ring-3 hover:ring-white/65 focus-visible:ring-3 focus-visible:ring-ring',
                                selected === index &&
                                    'ring-4 ring-live hover:ring-4 hover:ring-live',
                                pressed.includes(index) && 'bg-white/35'
                            )}
                        >
                            {lamp && (
                                <span
                                    style={{ color: lampColor(lamp.color) }}
                                    className="absolute inset-[15%] rounded-full border-4 border-current shadow-[0_0_14px_currentColor,inset_0_0_8px_currentColor]"
                                />
                            )}
                        </button>
                    )
                })}
            </div>
        </div>
    )
}
