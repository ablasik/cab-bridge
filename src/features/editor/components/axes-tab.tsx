import { MAX_AXES } from '@/types/controller'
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
import { Switch } from '@/components/ui/switch'
import { MANIPULATOR_TYPES, manipulatorLabel } from '@/lib/colors'
import { freeIndex } from '@/lib/utils'
import type { AxisMapping } from '@/types/profile'
import type { ProfileEditorState } from '../hooks/use-profile-editor'
import { useT } from '@/lib/i18n'
import { PRESETS } from '../presets'

const DEFAULT_AXIS: AxisMapping = {
    index: 0,
    name: '',
    mqttTopic: '',
    outputMin: 0,
    outputMax: 43,
    steps: 43,
    inverted: false,
    stepLabels: [],
    manipulatorType: 'universal'
}

export function AxesTab({ editor }: { editor: ProfileEditorState }) {
    const t = useT()
    const [expandedIndex, setExpandedIndex] = useState<number | null>(null)

    if (!editor.draft) return null
    const axes = editor.draft.axes

    const addAxis = () => {
        if (axes.length >= MAX_AXES) return
        const nextIndex = freeIndex(axes)
        editor.updateDraft((d) => ({
            ...d,
            axes: [...d.axes, { ...DEFAULT_AXIS, index: nextIndex }]
        }))
    }

    const removeAxis = (idx: number) => {
        editor.updateDraft((d) => ({
            ...d,
            axes: d.axes.filter((_, i) => i !== idx)
        }))
        if (expandedIndex === idx) setExpandedIndex(null)
    }

    const updateAxis = (idx: number, partial: Partial<AxisMapping>) => {
        editor.updateDraft((d) => ({
            ...d,
            axes: d.axes.map((a, i) => (i === idx ? { ...a, ...partial } : a))
        }))
    }

    const applyPreset = (idx: number, preset: (typeof PRESETS)[number]) => {
        updateAxis(idx, {
            name: t(preset.name),
            manipulatorType: preset.manipulatorType,
            outputMin: preset.outputMin,
            outputMax: preset.outputMax,
            steps: preset.steps,
            stepLabels: preset.stepLabels.map((label) => t(label)),
            // They belong to the old range.
            neutral: undefined,
            offBelow: undefined,
            stepValues: undefined
        })
    }

    const presetsForType = (type: string) =>
        PRESETS.filter((p) => p.manipulatorType === type)

    return (
        <div className="flex flex-col gap-2">
            {/* Header */}
            <div className="flex items-center justify-between">
                <span className="text-xs text-muted-foreground">
                    {t('{n}/{max} axes', { n: axes.length, max: MAX_AXES })}
                </span>
                <Button
                    variant="outline"
                    size="sm"
                    className="h-7 gap-1 text-xs"
                    onClick={addAxis}
                    disabled={axes.length >= MAX_AXES}
                >
                    <PlusIcon className="size-3" />
                    {t('Add Axis')}
                </Button>
            </div>

            {/* Table */}
            {axes.map((axis, idx) => (
                <div
                    key={idx}
                    className="overflow-clip rounded-lg border border-border bg-card"
                >
                    {/* Row summary */}
                    <div
                        role="button"
                        tabIndex={0}
                        className="flex w-full items-center gap-3 px-4 py-2.5 text-left cursor-pointer hover:bg-muted/30"
                        onClick={() =>
                            setExpandedIndex(expandedIndex === idx ? null : idx)
                        }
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
                    >
                        {expandedIndex === idx ? (
                            <ChevronDownIcon className="size-3.5 text-muted-foreground" />
                        ) : (
                            <ChevronRightIcon className="size-3.5 text-muted-foreground" />
                        )}
                        <span className="w-6 text-xs text-muted-foreground">
                            {axis.index}
                        </span>
                        <span className="min-w-0 flex-1 text-sm font-medium [overflow-wrap:anywhere]">
                            {axis.name || t('Unnamed')}
                        </span>
                        <span className="font-caption text-muted-foreground">
                            {t(manipulatorLabel(axis.manipulatorType))}
                        </span>
                        <span className="font-caption text-muted-foreground">
                            {t('{min} to {max}', {
                                min: axis.outputMin,
                                max: axis.outputMax
                            })}
                        </span>
                        <Button
                            variant="ghost"
                            size="icon"
                            className="size-6"
                            onClick={(e) => {
                                e.stopPropagation()
                                removeAxis(idx)
                            }}
                        >
                            <Trash2Icon className="size-3 text-destructive" />
                        </Button>
                    </div>

                    {/* Expanded detail */}
                    {expandedIndex === idx && (
                        <div className="grid grid-cols-2 gap-3 border-t border-border p-4">
                            {/* Manipulator Type */}
                            <div className="grid min-w-0 gap-1.5">
                                <Label className="font-caption">
                                    {t('Manipulator Type')}
                                </Label>
                                <Select
                                    value={axis.manipulatorType ?? 'universal'}
                                    onValueChange={(v) =>
                                        updateAxis(idx, { manipulatorType: v })
                                    }
                                >
                                    <SelectTrigger
                                        size="sm"
                                        className="w-full min-w-0 text-xs"
                                    >
                                        <SelectValue />
                                    </SelectTrigger>
                                    <SelectContent>
                                        {MANIPULATOR_TYPES.map((m) => (
                                            <SelectItem
                                                key={m.value}
                                                value={m.value}
                                                className="text-xs"
                                            >
                                                {t(m.label)}
                                            </SelectItem>
                                        ))}
                                    </SelectContent>
                                </Select>
                            </div>

                            {/* Preset */}
                            <div className="grid min-w-0 gap-1.5">
                                <Label className="font-caption">
                                    {t('Preset')}
                                </Label>
                                <Select
                                    value=""
                                    onValueChange={(label) => {
                                        const preset = PRESETS.find(
                                            (p) => p.label === label
                                        )
                                        if (preset) applyPreset(idx, preset)
                                    }}
                                >
                                    <SelectTrigger
                                        size="sm"
                                        className="w-full min-w-0 text-xs"
                                    >
                                        <SelectValue
                                            placeholder={t('Apply preset')}
                                        />
                                    </SelectTrigger>
                                    <SelectContent>
                                        {presetsForType(
                                            axis.manipulatorType ?? 'universal'
                                        ).map((p) => (
                                            <SelectItem
                                                key={p.label}
                                                value={p.label}
                                                className="text-xs"
                                            >
                                                {t(p.label)}
                                            </SelectItem>
                                        ))}
                                        {presetsForType(
                                            axis.manipulatorType ?? 'universal'
                                        ).length === 0 && (
                                            <SelectItem
                                                value="__none"
                                                disabled
                                                className="text-xs"
                                            >
                                                {t('No presets for this type')}
                                            </SelectItem>
                                        )}
                                    </SelectContent>
                                </Select>
                            </div>

                            <div className="grid min-w-0 gap-1.5">
                                <Label className="font-caption">
                                    {t('Name')}
                                </Label>
                                <Input
                                    value={axis.name}
                                    onChange={(e) =>
                                        updateAxis(idx, {
                                            name: e.target.value
                                        })
                                    }
                                    className="h-8 text-xs"
                                />
                            </div>
                            <div className="grid min-w-0 gap-1.5">
                                <Label className="font-caption">
                                    {t('Index')}
                                </Label>
                                <NumberInput
                                    min={0}
                                    max={MAX_AXES - 1}
                                    value={axis.index}
                                    onChange={(e) =>
                                        updateAxis(idx, {
                                            index: Number(e.target.value)
                                        })
                                    }
                                    className="h-8 w-full text-xs"
                                />
                            </div>
                            <div className="grid min-w-0 gap-1.5">
                                <Label className="font-caption">
                                    {t('Output Min')}
                                </Label>
                                <NumberInput
                                    value={axis.outputMin}
                                    onChange={(e) =>
                                        updateAxis(idx, {
                                            outputMin: Number(e.target.value)
                                        })
                                    }
                                    className="h-8 w-full text-xs"
                                />
                            </div>
                            <div className="grid min-w-0 gap-1.5">
                                <Label className="font-caption">
                                    {t('Output Max')}
                                </Label>
                                <NumberInput
                                    value={axis.outputMax}
                                    onChange={(e) =>
                                        updateAxis(idx, {
                                            outputMax: Number(e.target.value)
                                        })
                                    }
                                    className="h-8 w-full text-xs"
                                />
                            </div>
                            <div className="grid min-w-0 gap-1.5">
                                <Label className="font-caption">
                                    {t('Steps')}
                                </Label>
                                <NumberInput
                                    value={axis.steps}
                                    onChange={(e) =>
                                        updateAxis(idx, {
                                            steps: Number(e.target.value)
                                        })
                                    }
                                    className="h-8 w-full text-xs"
                                />
                            </div>
                            <div className="grid min-w-0 gap-1.5">
                                <Label className="font-caption">
                                    {t('MQTT Topic')}
                                </Label>
                                <Input
                                    value={axis.mqttTopic}
                                    onChange={(e) =>
                                        updateAxis(idx, {
                                            mqttTopic: e.target.value
                                        })
                                    }
                                    className="h-8 text-xs"
                                    placeholder={t('e.g. {topic}', {
                                        topic: 'physics_input_general/drive_handle'
                                    })}
                                />
                            </div>
                            <div className="grid min-w-0 gap-1.5">
                                <Label className="font-caption">
                                    {t('Neutral')}
                                </Label>
                                <Input
                                    type="number"
                                    value={axis.neutral ?? ''}
                                    placeholder={t('None')}
                                    onChange={(e) =>
                                        updateAxis(idx, {
                                            neutral:
                                                e.target.value === ''
                                                    ? undefined
                                                    : Number(e.target.value)
                                        })
                                    }
                                    className="h-8 w-full text-xs"
                                />
                            </div>
                            <div className="grid min-w-0 gap-1.5">
                                <Label className="font-caption">
                                    {t('Off below')}
                                </Label>
                                <Input
                                    type="number"
                                    value={axis.offBelow ?? ''}
                                    placeholder={t('None')}
                                    onChange={(e) =>
                                        updateAxis(idx, {
                                            offBelow:
                                                e.target.value === ''
                                                    ? undefined
                                                    : Number(e.target.value)
                                        })
                                    }
                                    className="h-8 w-full text-xs"
                                />
                            </div>
                            <div className="flex items-center gap-2">
                                <Switch
                                    size="sm"
                                    checked={axis.inverted}
                                    onCheckedChange={(v) =>
                                        updateAxis(idx, { inverted: v })
                                    }
                                />
                                <Label className="font-caption">
                                    {t('Inverted')}
                                </Label>
                            </div>
                        </div>
                    )}
                </div>
            ))}

            {axes.length === 0 && (
                <div className="flex h-24 items-center justify-center text-sm text-muted-foreground">
                    {t('No axes configured')}
                </div>
            )}
        </div>
    )
}
