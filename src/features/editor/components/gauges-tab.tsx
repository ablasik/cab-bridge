import { useState } from 'react'
import {
    ChevronDownIcon,
    ChevronRightIcon,
    PlusIcon,
    Trash2Icon
} from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { NumberInput } from '@/components/ui/number-input'
import { Label } from '@/components/ui/label'
import {
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue
} from '@/components/ui/select'
import type { DashboardGauge, GaugeZone } from '@/types/profile'
import type { ProfileEditorState } from '../hooks/use-profile-editor'
import { useT } from '@/lib/i18n'

const ZONE_SEVERITIES = ['normal', 'warning', 'critical'] as const

const DEFAULT_GAUGE: DashboardGauge = {
    name: '',
    mqttTopic: '',
    unit: '',
    min: 0,
    max: 100,
    decimals: 0,
    tier: 1,
    zones: []
}

export function GaugesTab({ editor }: { editor: ProfileEditorState }) {
    const t = useT()
    const [expandedIndex, setExpandedIndex] = useState<number | null>(null)

    if (!editor.draft) return null
    const gauges = editor.draft.gauges

    const addGauge = () => {
        editor.updateDraft((d) => ({
            ...d,
            gauges: [...d.gauges, { ...DEFAULT_GAUGE }]
        }))
    }

    const removeGauge = (idx: number) => {
        editor.updateDraft((d) => ({
            ...d,
            gauges: d.gauges.filter((_, i) => i !== idx)
        }))
        if (expandedIndex === idx) setExpandedIndex(null)
    }

    const updateGauge = (idx: number, partial: Partial<DashboardGauge>) => {
        editor.updateDraft((d) => ({
            ...d,
            gauges: d.gauges.map((g, i) =>
                i === idx ? { ...g, ...partial } : g
            )
        }))
    }

    const addZone = (gaugeIdx: number) => {
        editor.updateDraft((d) => ({
            ...d,
            gauges: d.gauges.map((g, i) =>
                i === gaugeIdx
                    ? {
                          ...g,
                          zones: [...g.zones, { hi: g.max, severity: 'normal' }]
                      }
                    : g
            )
        }))
    }

    const updateZone = (
        gaugeIdx: number,
        zoneIdx: number,
        partial: Partial<GaugeZone>
    ) => {
        editor.updateDraft((d) => ({
            ...d,
            gauges: d.gauges.map((g, i) =>
                i === gaugeIdx
                    ? {
                          ...g,
                          zones: g.zones.map((z, zi) =>
                              zi === zoneIdx ? { ...z, ...partial } : z
                          )
                      }
                    : g
            )
        }))
    }

    const removeZone = (gaugeIdx: number, zoneIdx: number) => {
        editor.updateDraft((d) => ({
            ...d,
            gauges: d.gauges.map((g, i) =>
                i === gaugeIdx
                    ? { ...g, zones: g.zones.filter((_, zi) => zi !== zoneIdx) }
                    : g
            )
        }))
    }

    return (
        <div className="flex flex-col gap-2">
            {/* Header */}
            <div className="flex items-center justify-between">
                <span className="text-xs text-muted-foreground">
                    {t('{n} gauges', { n: gauges.length })}
                </span>
                <Button
                    variant="outline"
                    size="sm"
                    className="h-7 gap-1 text-xs"
                    onClick={addGauge}
                >
                    <PlusIcon className="size-3" />
                    {t('Add Gauge')}
                </Button>
            </div>

            {/* Gauge list */}
            {gauges.map((gauge, idx) => (
                <div
                    key={idx}
                    className="rounded-md border border-border bg-card"
                >
                    {/* Row summary */}
                    <div
                        role="button"
                        tabIndex={0}
                        onKeyDown={(e) => {
                            // Ignore keys from the nested delete button
                            if (e.target !== e.currentTarget) return
                            if (e.key === 'Enter' || e.key === ' ') {
                                e.preventDefault()
                                setExpandedIndex(
                                    expandedIndex === idx ? null : idx
                                )
                            }
                        }}
                        className="flex w-full items-center gap-3 px-3 py-2 text-left cursor-pointer hover:bg-muted/30"
                        onClick={() =>
                            setExpandedIndex(expandedIndex === idx ? null : idx)
                        }
                    >
                        {expandedIndex === idx ? (
                            <ChevronDownIcon className="size-3.5 text-muted-foreground" />
                        ) : (
                            <ChevronRightIcon className="size-3.5 text-muted-foreground" />
                        )}
                        <span className="flex-1 text-sm font-medium">
                            {gauge.name || t('Unnamed')}
                        </span>
                        <span className="font-caption text-muted-foreground">
                            {gauge.min}–{gauge.max} {gauge.unit}
                        </span>
                        <span className="font-caption text-muted-foreground">
                            {t('Zones: {n}', { n: gauge.zones.length })}
                        </span>
                        <Button
                            variant="ghost"
                            size="icon"
                            className="size-6"
                            onClick={(e) => {
                                e.stopPropagation()
                                removeGauge(idx)
                            }}
                        >
                            <Trash2Icon className="size-3 text-destructive" />
                        </Button>
                    </div>

                    {/* Expanded detail */}
                    {expandedIndex === idx && (
                        <div className="border-t border-border px-3 py-3">
                            <div className="grid grid-cols-2 gap-3">
                                <div className="grid gap-1">
                                    <Label className="font-caption">
                                        {t('Name')}
                                    </Label>
                                    <Input
                                        value={gauge.name}
                                        onChange={(e) =>
                                            updateGauge(idx, {
                                                name: e.target.value
                                            })
                                        }
                                        className="h-7 text-xs"
                                    />
                                </div>
                                <div className="grid gap-1">
                                    <Label className="font-caption">
                                        {t('MQTT Topic')}
                                    </Label>
                                    <Input
                                        value={gauge.mqttTopic}
                                        onChange={(e) =>
                                            updateGauge(idx, {
                                                mqttTopic: e.target.value
                                            })
                                        }
                                        className="h-7 text-xs"
                                        placeholder={t('e.g. {topic}', {
                                            topic: 'physics_output_eu07/hasler_speed'
                                        })}
                                    />
                                </div>
                                <div className="grid gap-1">
                                    <Label className="font-caption">
                                        {t('Unit')}
                                    </Label>
                                    <Input
                                        value={gauge.unit}
                                        onChange={(e) =>
                                            updateGauge(idx, {
                                                unit: e.target.value
                                            })
                                        }
                                        className="h-7 w-24 text-xs"
                                        placeholder="km/h"
                                    />
                                </div>
                                <div className="grid gap-1">
                                    <Label className="font-caption">
                                        {t('Decimals')}
                                    </Label>
                                    <NumberInput
                                        min={0}
                                        max={4}
                                        value={gauge.decimals}
                                        onChange={(e) =>
                                            updateGauge(idx, {
                                                decimals: Number(e.target.value)
                                            })
                                        }
                                        className="h-7 w-20 text-xs"
                                    />
                                </div>
                                <div className="grid gap-1">
                                    <Label className="font-caption">
                                        {t('Min')}
                                    </Label>
                                    <NumberInput
                                        value={gauge.min}
                                        onChange={(e) =>
                                            updateGauge(idx, {
                                                min: Number(e.target.value)
                                            })
                                        }
                                        className="h-7 w-24 text-xs"
                                    />
                                </div>
                                <div className="grid gap-1">
                                    <Label className="font-caption">
                                        {t('Max')}
                                    </Label>
                                    <NumberInput
                                        value={gauge.max}
                                        onChange={(e) =>
                                            updateGauge(idx, {
                                                max: Number(e.target.value)
                                            })
                                        }
                                        className="h-7 w-24 text-xs"
                                    />
                                </div>
                                <div className="grid gap-1">
                                    <Label className="font-caption">
                                        {t('Tier')}
                                    </Label>
                                    <NumberInput
                                        min={1}
                                        max={3}
                                        value={gauge.tier}
                                        onChange={(e) =>
                                            updateGauge(idx, {
                                                tier: Number(e.target.value)
                                            })
                                        }
                                        className="h-7 w-20 text-xs"
                                    />
                                </div>
                            </div>

                            {/* Zones */}
                            <div className="mt-4">
                                <div className="flex items-center justify-between">
                                    <Label className="font-caption">
                                        {t('Zones')}
                                    </Label>
                                    <Button
                                        variant="outline"
                                        size="sm"
                                        className="h-6 gap-1 font-caption"
                                        onClick={() => addZone(idx)}
                                    >
                                        <PlusIcon className="size-2.5" />
                                        {t('Add Zone')}
                                    </Button>
                                </div>
                                {gauge.zones.length > 0 && (
                                    <div className="mt-2 flex flex-col gap-1.5">
                                        {gauge.zones.map((zone, zi) => (
                                            <div
                                                key={zi}
                                                className="flex items-center gap-2"
                                            >
                                                <Label className="w-16 font-caption text-muted-foreground">
                                                    ≤
                                                </Label>
                                                <NumberInput
                                                    value={zone.hi}
                                                    onChange={(e) =>
                                                        updateZone(idx, zi, {
                                                            hi: Number(
                                                                e.target.value
                                                            )
                                                        })
                                                    }
                                                    className="h-6 w-20 text-xs"
                                                />
                                                <Select
                                                    value={zone.severity}
                                                    onValueChange={(v) =>
                                                        updateZone(idx, zi, {
                                                            severity: v
                                                        })
                                                    }
                                                >
                                                    <SelectTrigger className="h-6 w-24 text-xs">
                                                        <SelectValue />
                                                    </SelectTrigger>
                                                    <SelectContent>
                                                        {ZONE_SEVERITIES.map(
                                                            (s) => (
                                                                <SelectItem
                                                                    key={s}
                                                                    value={s}
                                                                    className="text-xs"
                                                                >
                                                                    {t(s)}
                                                                </SelectItem>
                                                            )
                                                        )}
                                                    </SelectContent>
                                                </Select>
                                                <Button
                                                    variant="ghost"
                                                    size="icon"
                                                    className="size-5"
                                                    onClick={() =>
                                                        removeZone(idx, zi)
                                                    }
                                                >
                                                    <Trash2Icon className="size-2.5 text-destructive" />
                                                </Button>
                                            </div>
                                        ))}
                                    </div>
                                )}
                            </div>
                        </div>
                    )}
                </div>
            ))}

            {gauges.length === 0 && (
                <div className="flex h-24 items-center justify-center text-sm text-muted-foreground">
                    {t('No gauges configured')}
                </div>
            )}
        </div>
    )
}
