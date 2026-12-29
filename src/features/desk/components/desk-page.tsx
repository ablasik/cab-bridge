import { toast } from 'sonner'
import { controllerApi } from '@/lib/controller'
import { screenWindow } from '@/lib/navigation'
import { useCallback, useState } from 'react'
import {
    Activity,
    Box,
    ChevronDown,
    ChevronRight,
    Joystick,
    LayoutGrid,
    Monitor,
    SlidersVertical,
    Wrench,
    type LucideIcon
} from 'lucide-react'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { useProfileDraft } from '@/hooks/use-profile-draft'
import { useTheme } from '@/hooks/use-theme'
import { useT } from '@/lib/i18n'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import {
    ButtonView,
    ButtonsPage,
    useButtons
} from '@/features/buttons/components/buttons-page'
import {
    LeverView,
    LeversPage,
    useLevers
} from '@/features/levers/components/levers-page'
import {
    ScreenPage,
    ScreenPreview
} from '@/features/screen/components/screen-page'
import { DemoControls, useDemo } from '@/features/twin/demo'
import { Stage } from '@/features/twin/stage'
import type { View } from '@/features/twin/scene'
import { TwinInspector, useTwin } from '@/features/twin/twin-page'
import { FirstRunGuide } from './first-run-guide'
import { ReadyState } from './ready-state'
import { DeskPicture } from './desk-picture'

export function Jump({
    icon: Icon,
    label,
    detail,
    value,
    onClick
}: {
    icon: LucideIcon
    label: string
    detail?: string
    value?: string
    onClick: () => void
}) {
    return (
        <button type="button" className="jump" onClick={onClick}>
            <Icon size={19} />
            <span className="min-w-0 flex-1">
                <strong className="block font-semibold">{label}</strong>
                {detail && (
                    <span className="mt-1 block text-sm text-muted-foreground">
                        {detail}
                    </span>
                )}
            </span>
            {value && (
                <span className="font-medium tabular-nums text-warning">
                    {value}
                </span>
            )}
            <ChevronRight size={16} />
        </button>
    )
}

export function DeskPage() {
    const t = useT(),
        { page, setPage, openLever, activeProfile } = useBridgeStore()
    const demo = useDemo()
    const twin = useTwin(),
        buttons = useButtons(),
        levers = useLevers(twin)
    const { profile } = useProfileDraft()
    const theme = useTheme()
    const [flat, setFlat] = useState(false)
    const modular = levers.isDesk || demo.enabled
    const home = page === 'desk'
    const lever = page === 'levers'
    const side = twin.indices.indexOf(levers.index)
    const usePicture =
        flat ||
        !modular ||
        (lever && side < 0) ||
        (page === 'buttons' && buttons.others.length > 0)
    const left =
        twin.indices[0] >= 0 ? twin.indices[0] : (levers.indexes[0] ?? 0)
    const right =
        twin.indices[1] >= 0
            ? twin.indices[1]
            : (levers.indexes.find((i) => i !== left) ?? 1)
    const selectButton = buttons.setSelected
    const pick = useCallback(
        (part: number) => {
            if (part === -1 || part === -2)
                openLever(part === -1 ? left : right)
            else if (part === -4) setPage('screen')
            else {
                if (part >= 0) selectButton(part)
                setPage('buttons')
            }
        },
        [left, right, openLever, setPage, selectButton]
    )
    const labels = [
        t('Drive lever'),
        t('Train brake'),
        t('Buttons'),
        t('Screen')
    ]
    const focus: View = lever
        ? side === 1
            ? 'Train brake'
            : 'Drive lever'
        : page === 'buttons'
          ? 'Buttons'
          : page === 'screen'
            ? 'LCD'
            : 'Perspective'
    const dock = [
        {
            icon: Box,
            label: t('Whole desk'),
            active: home,
            go: () => setPage('desk')
        },
        ...(modular ? [left, right] : levers.indexes).map((id, i) => ({
            icon: i ? SlidersVertical : Joystick,
            label: modular ? labels[i] : levers.nameOf(id),
            active: lever && levers.index === id,
            go: () => openLever(id)
        })),
        {
            icon: LayoutGrid,
            label: t('Buttons'),
            active: page === 'buttons',
            go: () => setPage('buttons')
        },
        {
            icon: Monitor,
            label: t('Screen'),
            active: page === 'screen',
            go: () => setPage('screen')
        }
    ]
    const [selectedRow, selectRow] = useState(0)
    const preview = screenWindow(profile?.screenControls ?? [], selectedRow)
    const vehicle =
        page === 'screen'
            ? {
                  selected: preview.selected,
                  mode: 0,
                  rows: preview.items.map(
                      (c) =>
                          [
                              c.label,
                              c.type === 'momentary'
                                  ? ''
                                  : c.type === 'choice'
                                    ? t('Set value')
                                    : t('Toggle action')
                          ] as [string, string]
                  )
              }
            : twin.live?.vehicle
    const { data, angles, pressed, turns, live } = twin
    const frame = {
        angles,
        pressed,
        turns,
        push: live?.knobPush ?? 0,
        dashboard: vehicle ? { ...data, vehicle } : data,
        demoInput: demo.enabled ? demo.input : undefined,
        pick: demo.enabled ? undefined : pick,
        labels: home && modular ? labels : undefined,
        selected: page === 'buttons' ? buttons.index : undefined,
        dark:
            theme === 'dark' ||
            (theme === 'system' &&
                window.matchMedia('(prefers-color-scheme: dark)').matches)
    }
    return (
        <div className="workspace">
            <section className="product-stage">
                <div className="stage-head">
                    <div className="min-w-0">
                        <span className="eyebrow">
                            {t(demo.enabled ? 'Local demo' : 'Active vehicle')}
                        </span>
                        <button
                            type="button"
                            className="vehicle-name"
                            disabled={demo.enabled}
                            onClick={() => setPage('vehicles')}
                        >
                            <span className="truncate">
                                {demo.enabled
                                    ? '36WEd Impuls 2'
                                    : activeProfile?.locomotive ||
                                      activeProfile?.name ||
                                      t('Choose a vehicle')}
                            </span>
                            {!demo.enabled && <ChevronDown size={20} />}
                        </button>
                    </div>
                    <div className="flex items-center gap-2">
                        {modular && !demo.enabled && (
                            <Button
                                variant="outline"
                                size="sm"
                                onClick={() => setFlat(!flat)}
                                disabled={
                                    (lever && side < 0) ||
                                    (page === 'buttons' &&
                                        buttons.others.length > 0)
                                }
                            >
                                {usePicture ? '3D' : '2D'}
                            </Button>
                        )}
                        {page !== 'twin' && (
                            <Button
                                variant="outline"
                                size="sm"
                                onClick={() => setPage('twin')}
                            >
                                <Activity />
                                {t('Telemetry')}
                            </Button>
                        )}
                    </div>
                </div>
                <div className="relative min-h-0 flex-1">
                    {!usePicture || demo.enabled ? (
                        <Stage
                            frame={frame}
                            title={vehicle ? t('Vehicle') : twin.title}
                            focus={focus}
                        />
                    ) : page === 'buttons' ? (
                        <ButtonView buttons={buttons} />
                    ) : lever ? (
                        <LeverView levers={levers} />
                    ) : page === 'screen' ? (
                        <ScreenPreview vehicle={vehicle} />
                    ) : modular ? (
                        <DeskPicture
                            levers={levers.axes}
                            valueOf={(a) => {
                                const i = twin.indices.indexOf(a.index)
                                const v = twin.positions[i]
                                return v == null
                                    ? ''
                                    : Math.round(v * 100) + '%'
                            }}
                        />
                    ) : (
                        <div className="absolute inset-0 overflow-auto px-8">
                            {levers.indexes.map((i) => (
                                <Jump
                                    key={i}
                                    label={levers.nameOf(i)}
                                    icon={Joystick}
                                    onClick={() => openLever(i)}
                                />
                            ))}
                            <Jump
                                label={t('Buttons')}
                                icon={LayoutGrid}
                                onClick={() => setPage('buttons')}
                            />
                        </div>
                    )}
                </div>
                {demo.enabled && (
                    <div className="px-8 pt-2">
                        <DemoControls />
                    </div>
                )}
                <div className="dock-wrap">
                    <nav
                        className="part-dock"
                        aria-label={t('Desk components')}
                    >
                        {dock.map(({ icon: Icon, label, active, go }, i) => (
                            <button
                                type="button"
                                key={i}
                                aria-current={active ? 'page' : undefined}
                                onClick={go}
                            >
                                <Icon size={17} />
                                {label}
                            </button>
                        ))}
                    </nav>
                </div>
            </section>
            <aside
                key={page}
                className={cn(
                    'inspector',
                    page === 'buttons' && 'button-inspector'
                )}
            >
                {!demo.enabled && !!live?.customMask && (
                    <div className="mb-4 grid gap-2 rounded-lg border p-3 text-sm">
                        <strong>
                            {t(
                                live.trialMask
                                    ? 'Test active · max 5 s'
                                    : 'Custom haptics'
                            )}
                        </strong>
                        {twin.indices.map(
                            (id, i) =>
                                id >= 0 &&
                                ((live.customMask ?? 0) & (1 << id)) !== 0 && (
                                    <Button
                                        key={i}
                                        size="sm"
                                        variant="outline"
                                        className="h-auto whitespace-normal"
                                        onClick={() =>
                                            controllerApi
                                                .stopCurve(id)
                                                .catch(() =>
                                                    toast.error(
                                                        t(
                                                            'Write rejected. Check drive and connection.'
                                                        )
                                                    )
                                                )
                                        }
                                    >
                                        {t(i ? 'Right lever' : 'Left lever')} ·{' '}
                                        {t('Stop and restore preset')}
                                    </Button>
                                )
                        )}
                    </div>
                )}
                {home ? (
                    <>
                        {demo.enabled ? (
                            <h2>{t('Local demo')}</h2>
                        ) : (
                            <>
                                <ReadyState controller={twin.controller} />
                                <FirstRunGuide />
                            </>
                        )}
                        <div className="mt-6">
                            <span className="eyebrow">
                                {t('Desk components')}
                            </span>
                            {dock.slice(1).map(({ icon, label, go }, i) => {
                                const v = twin.positions[i]
                                const axis = levers.axes.find(
                                    (a) => a.index === (i ? right : left)
                                )
                                const detail =
                                    axis?.name.toLowerCase() ===
                                    label.toLowerCase()
                                        ? undefined
                                        : axis?.name
                                return (
                                    <Jump
                                        key={i}
                                        icon={icon}
                                        label={label}
                                        detail={
                                            modular && i < 2
                                                ? detail
                                                : undefined
                                        }
                                        value={
                                            modular && i < 2 && v != null
                                                ? Math.round(v * 100) + '%'
                                                : undefined
                                        }
                                        onClick={go}
                                    />
                                )
                            })}
                        </div>
                        {!demo.enabled && (
                            <Jump
                                icon={Wrench}
                                label={t('Check the desk')}
                                detail={t('Tests and diagnostics')}
                                onClick={() => setPage('service')}
                            />
                        )}
                    </>
                ) : page === 'levers' ? (
                    <LeversPage twin={twin} levers={levers} />
                ) : page === 'buttons' ? (
                    <ButtonsPage buttons={buttons} />
                ) : page === 'screen' ? (
                    <ScreenPage selected={selectedRow} select={selectRow} />
                ) : (
                    <TwinInspector twin={twin} />
                )}
            </aside>
        </div>
    )
}
