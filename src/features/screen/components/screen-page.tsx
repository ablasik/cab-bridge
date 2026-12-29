import { ArrowUp, ArrowDown, GripVertical } from 'lucide-react'
import { useRef } from 'react'
import { Button } from '@/components/ui/button'
import { moveItem } from '@/lib/navigation'
import { Monitor } from '@/features/twin/twin-page'

import { Switch } from '@/components/ui/switch'
import { useProfileDraft } from '@/hooks/use-profile-draft'
import { useT } from '@/lib/i18n'
import type { ScreenControl } from '@/types/profile'

export function ScreenPage({
    selected,
    select
}: {
    selected: number
    select: (i: number) => void
}) {
    const t = useT()
    const { profile, change } = useProfileDraft()
    const controls = profile?.screenControls ?? []

    const describe = (c: ScreenControl) => {
        const how =
            c.type === 'choice'
                ? c.options.map((o) => o.label).join(', ')
                : t(c.type === 'toggle' ? 'On and off' : 'One press')
        return c.confirm ? `${how}. ${t('Asks first.')}` : how
    }
    const show = (at: number, visible: boolean) =>
        change((p) => ({
            ...p,
            screenControls: p.screenControls.map((c, i) =>
                i === at ? { ...c, hidden: !visible } : c
            )
        }))

    const dragged = useRef(-1)
    function move(from: number, to: number) {
        if (moveItem(controls, from, to) === controls) return
        select(to)
        change((p) => ({
            ...p,
            screenControls: moveItem(p.screenControls, from, to)
        }))
    }
    return (
        <>
            {' '}
            <h2 className="text-[26px] leading-tight font-semibold">
                {t('Screen')}
            </h2>
            <p className="mb-3.5 text-muted-foreground">
                {t(
                    controls.length > 0
                        ? 'Functions you operate with the knob on the screen of the desk.'
                        : 'This vehicle has no functions for the screen. Add them in the profile editor, under Settings.'
                )}
            </p>
            {controls.map((c, i) => (
                <div
                    className="control-row"
                    data-selected={selected === i}
                    onClick={(e) => {
                        if (!(e.target as Element).closest('button')) select(i)
                    }}
                    draggable
                    key={c.label + i}
                    onDragStart={(e) => {
                        dragged.current = i
                        e.dataTransfer.setData('text/plain', c.label)
                    }}
                    onDragEnd={() => {
                        dragged.current = -1
                    }}
                    onDragOver={(e) => e.preventDefault()}
                    onDrop={(e) => {
                        e.preventDefault()
                        move(dragged.current, i)
                        dragged.current = -1
                    }}
                >
                    <GripVertical
                        size={16}
                        className="cursor-grab text-muted-foreground"
                    />
                    <button
                        type="button"
                        className="min-w-0 flex-1 text-left"
                        aria-pressed={i === selected}
                        onClick={() => select(i)}
                    >
                        <strong className="block font-medium">{c.label}</strong>
                        <span className="block text-xs text-muted-foreground">
                            {describe(c)}
                        </span>
                    </button>
                    <div className="flex shrink-0 gap-1">
                        <Button
                            variant="ghost"
                            size="icon"
                            className="size-7"
                            disabled={i === 0}
                            aria-label={t('Move up') + ' ' + c.label}
                            onClick={() => move(i, i - 1)}
                        >
                            <ArrowUp />
                        </Button>
                        <Button
                            variant="ghost"
                            size="icon"
                            className="size-7"
                            disabled={i === controls.length - 1}
                            aria-label={t('Move down') + ' ' + c.label}
                            onClick={() => move(i, i + 1)}
                        >
                            <ArrowDown />
                        </Button>
                    </div>
                    <Switch
                        aria-label={c.label}
                        checked={!c.hidden}
                        onCheckedChange={(on) => {
                            select(i)
                            show(i, on)
                        }}
                    />
                </div>
            ))}
        </>
    )
}

export function ScreenPreview({
    vehicle
}: {
    vehicle: import('@/lib/controller').ControllerLive['vehicle']
}) {
    const t = useT()
    return (
        <div className="absolute inset-0 grid place-items-center [container-type:size]">
            <div className="w-[min(85cqw,123cqh,38rem)] rounded-2xl bg-slate-800 p-4 shadow-xl">
                <Monitor
                    data={{
                        gauges: [],
                        lamps: [],
                        lights: {},
                        vehicle
                    }}
                    title={t('Vehicle')}
                />
            </div>
        </div>
    )
}
