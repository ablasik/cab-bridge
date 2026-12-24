import type { ReactNode } from 'react'
import { DESK_BUTTONS, HERO_PLACES, PICTURES } from '@/assets/desk'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { useT } from '@/lib/i18n'
import { cn } from '@/lib/utils'
import type { AxisMapping } from '@/types/profile'

export function DeskPicture({
    levers,
    valueOf
}: {
    levers: AxisMapping[]
    valueOf: (axis: AxisMapping) => string
}) {
    const t = useT()
    const { serialConnected, setPage, openLever } = useBridgeStore()
    // The picture has two levers. Any others are on the page of the levers.
    const places = [HERO_PLACES.drive, HERO_PLACES.brake]

    return (
        <div className="absolute inset-0 flex items-center justify-center pt-20 [container-type:size]">
            <div className="relative aspect-[1500/1050] w-[min(100cqw,140cqh)] shrink-0">
                <img
                    src={PICTURES.hero}
                    alt={t('Your desk')}
                    draggable={false}
                    className={cn(
                        'size-full [mask-image:linear-gradient(90deg,transparent,black_14%,black_86%,transparent),linear-gradient(transparent,black_5%,black_84%,transparent)] mask-intersect transition',
                        !serialConnected && 'opacity-60 grayscale'
                    )}
                />
                {levers.slice(0, places.length).map((axis, i) => (
                    <Pin
                        key={axis.index}
                        place={places[i]}
                        onClick={() => openLever(axis.index)}
                        value={valueOf(axis)}
                    >
                        {axis.name}
                    </Pin>
                ))}
                <Pin
                    place={HERO_PLACES.screen}
                    onClick={() => setPage('screen')}
                >
                    {t('Screen')}
                </Pin>
                <Pin
                    place={HERO_PLACES.buttons}
                    onClick={() => setPage('buttons')}
                    value={`${DESK_BUTTONS.length}`}
                >
                    {t('Buttons')}
                </Pin>
            </div>
        </div>
    )
}

function Pin({
    place,
    value,
    onClick,
    children
}: {
    place: readonly [number, number]
    value?: string
    onClick: () => void
    children: ReactNode
}) {
    return (
        <button
            type="button"
            onClick={onClick}
            style={{ left: `${place[0]}%`, top: `${place[1]}%` }}
            className="absolute -translate-1/2 rounded-md border bg-card px-3 py-1.5 font-semibold whitespace-nowrap outline-none hover:border-primary focus-visible:ring-2 focus-visible:ring-ring"
        >
            {children}
            {value && (
                <span className="ml-2 font-medium text-muted-foreground tabular-nums">
                    {value}
                </span>
            )}
        </button>
    )
}
