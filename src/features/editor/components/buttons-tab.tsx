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
import { BUTTON_TYPES, buttonTypeToLabel } from '@/lib/colors'
import type { ButtonMapping } from '@/types/profile'
import type { ProfileEditorState } from '../hooks/use-profile-editor'
import { MAX_BUTTONS } from '@/types/controller'
import { freeIndex } from '@/lib/utils'
import { useT } from '@/lib/i18n'

const DEFAULT_BUTTON: ButtonMapping = {
    index: 0,
    name: '',
    type: 'Momentary',
    mqttTopic: '',
    valueOff: 0,
    valueOn: 1
}

export function ButtonsTab({ editor }: { editor: ProfileEditorState }) {
    const t = useT()
    const [expandedIndex, setExpandedIndex] = useState<number | null>(null)

    if (!editor.draft) return null
    const buttons = editor.draft.buttons

    const addButton = () => {
        if (buttons.length >= MAX_BUTTONS) return
        const nextIndex = freeIndex(buttons)
        editor.updateDraft((d) => ({
            ...d,
            buttons: [...d.buttons, { ...DEFAULT_BUTTON, index: nextIndex }]
        }))
    }

    const removeButton = (idx: number) => {
        editor.updateDraft((d) => ({
            ...d,
            buttons: d.buttons.filter((_, i) => i !== idx)
        }))
        if (expandedIndex === idx) setExpandedIndex(null)
    }

    const updateButton = (idx: number, partial: Partial<ButtonMapping>) => {
        editor.updateDraft((d) => ({
            ...d,
            buttons: d.buttons.map((b, i) =>
                i === idx ? { ...b, ...partial } : b
            )
        }))
    }

    return (
        <div className="flex flex-col gap-2">
            {/* Header */}
            <div className="flex items-center justify-between">
                <span className="text-xs text-muted-foreground">
                    {t('{n}/{max} buttons', {
                        n: buttons.length,
                        max: MAX_BUTTONS
                    })}
                </span>
                <Button
                    variant="outline"
                    size="sm"
                    className="h-7 gap-1 text-xs"
                    onClick={addButton}
                    disabled={buttons.length >= MAX_BUTTONS}
                >
                    <PlusIcon className="size-3" />
                    {t('Add Button')}
                </Button>
            </div>

            {/* Table */}
            {buttons.map((btn, idx) => (
                <div
                    key={idx}
                    className="overflow-clip rounded-lg border border-border bg-card"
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
                        className="flex w-full items-center gap-3 px-4 py-2.5 text-left cursor-pointer hover:bg-muted/30"
                        onClick={() =>
                            setExpandedIndex(expandedIndex === idx ? null : idx)
                        }
                    >
                        {expandedIndex === idx ? (
                            <ChevronDownIcon className="size-3.5 text-muted-foreground" />
                        ) : (
                            <ChevronRightIcon className="size-3.5 text-muted-foreground" />
                        )}
                        <span className="w-6 text-xs text-muted-foreground">
                            {btn.index}
                        </span>
                        <span className="min-w-0 flex-1 text-sm font-medium [overflow-wrap:anywhere]">
                            {btn.name || t('Unnamed')}
                        </span>
                        <span className="font-caption text-muted-foreground">
                            {t(buttonTypeToLabel(btn.type))}
                        </span>
                        <span className="font-caption text-muted-foreground">
                            {btn.type === 'Set'
                                ? btn.valueOn
                                : `${btn.valueOff}/${btn.valueOn}`}
                        </span>
                        <Button
                            variant="ghost"
                            size="icon"
                            className="size-6"
                            onClick={(e) => {
                                e.stopPropagation()
                                removeButton(idx)
                            }}
                        >
                            <Trash2Icon className="size-3 text-destructive" />
                        </Button>
                    </div>

                    {/* Expanded detail */}
                    {expandedIndex === idx && (
                        <div className="grid grid-cols-2 gap-3 border-t border-border p-4">
                            <div className="grid min-w-0 gap-1.5">
                                <Label className="font-caption">
                                    {t('Name')}
                                </Label>
                                <Input
                                    value={btn.name}
                                    onChange={(e) =>
                                        updateButton(idx, {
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
                                    max={MAX_BUTTONS - 1}
                                    value={btn.index}
                                    onChange={(e) =>
                                        updateButton(idx, {
                                            index: Number(e.target.value)
                                        })
                                    }
                                    className="h-8 w-full text-xs"
                                />
                            </div>
                            <div className="grid min-w-0 gap-1.5">
                                <Label className="font-caption">
                                    {t('Type')}
                                </Label>
                                <Select
                                    value={btn.type}
                                    onValueChange={(v) =>
                                        updateButton(idx, { type: v })
                                    }
                                >
                                    <SelectTrigger
                                        size="sm"
                                        className="w-full min-w-0 text-xs"
                                    >
                                        <SelectValue />
                                    </SelectTrigger>
                                    <SelectContent>
                                        {BUTTON_TYPES.map((b) => (
                                            <SelectItem
                                                key={b.value}
                                                value={b.value}
                                                className="text-xs"
                                            >
                                                {t(b.label)}
                                            </SelectItem>
                                        ))}
                                    </SelectContent>
                                </Select>
                            </div>
                            <div className="grid min-w-0 gap-1.5">
                                <Label className="font-caption">
                                    {t('MQTT Topic')}
                                </Label>
                                <Input
                                    value={btn.mqttTopic}
                                    onChange={(e) =>
                                        updateButton(idx, {
                                            mqttTopic: e.target.value,
                                            // They belong to the old topic.
                                            also: undefined,
                                            offTopic: undefined,
                                            rest: undefined
                                        })
                                    }
                                    className="h-8 text-xs"
                                    placeholder={t('e.g. {topic}', {
                                        topic: 'physics_input_general/horn_signal'
                                    })}
                                />
                            </div>
                            {btn.type === 'Switch' && (
                                <div className="grid min-w-0 gap-1.5">
                                    <Label className="font-caption">
                                        {t('State topic')}
                                    </Label>
                                    <Input
                                        value={btn.stateTopic ?? ''}
                                        onChange={(e) =>
                                            updateButton(idx, {
                                                stateTopic:
                                                    e.target.value || undefined
                                            })
                                        }
                                        className="h-8 text-xs"
                                    />
                                </div>
                            )}
                            <div className="grid min-w-0 gap-1.5">
                                <Label className="font-caption">
                                    {t('Value Off')}
                                </Label>
                                <NumberInput
                                    value={btn.valueOff}
                                    onChange={(e) =>
                                        updateButton(idx, {
                                            valueOff: Number(e.target.value)
                                        })
                                    }
                                    className="h-8 w-full text-xs"
                                />
                            </div>
                            <div className="grid min-w-0 gap-1.5">
                                <Label className="font-caption">
                                    {t('Value On')}
                                </Label>
                                <NumberInput
                                    value={btn.valueOn}
                                    onChange={(e) =>
                                        updateButton(idx, {
                                            valueOn: Number(e.target.value)
                                        })
                                    }
                                    className="h-8 w-full text-xs"
                                />
                            </div>
                        </div>
                    )}
                </div>
            ))}

            {buttons.length === 0 && (
                <div className="flex h-24 items-center justify-center text-sm text-muted-foreground">
                    {t('No buttons configured')}
                </div>
            )}
        </div>
    )
}
