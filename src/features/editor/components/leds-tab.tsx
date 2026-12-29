import { PlusIcon, Trash2Icon } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { NumberInput } from '@/components/ui/number-input'
import {
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue
} from '@/components/ui/select'
import type { LedMapping } from '@/types/profile'
import type { ProfileEditorState } from '../hooks/use-profile-editor'
import { MAX_BUTTONS } from '@/types/controller'
import { useT } from '@/lib/i18n'

/** MAX_LEDS in src-tauri/src/profile/validator.rs. */
const MAX_LEDS = 24

const LED_COLORS = [
    'red',
    'orange',
    'yellow',
    'green',
    'blue',
    'white'
] as const

const DEFAULT_LED: LedMapping = {
    index: 0,
    name: '',
    mqttTopic: '',
    threshold: 0.01,
    color: 'red'
}

export function LedsTab({ editor }: { editor: ProfileEditorState }) {
    const t = useT()
    if (!editor.draft) return null
    const leds = editor.draft.leds

    const addLed = () => {
        if (leds.length >= MAX_LEDS) return
        const nextIndex =
            leds.length > 0 ? Math.max(...leds.map((l) => l.index)) + 1 : 0
        editor.updateDraft((d) => ({
            ...d,
            leds: [...d.leds, { ...DEFAULT_LED, index: nextIndex }]
        }))
    }

    const removeLed = (idx: number) => {
        editor.updateDraft((d) => ({
            ...d,
            leds: d.leds.filter((_, i) => i !== idx)
        }))
    }

    const updateLed = (idx: number, partial: Partial<LedMapping>) => {
        editor.updateDraft((d) => ({
            ...d,
            leds: d.leds.map((l, i) => (i === idx ? { ...l, ...partial } : l))
        }))
    }

    return (
        <div className="flex flex-col gap-2">
            {/* Header */}
            <div className="flex items-center justify-between">
                <span className="text-xs text-muted-foreground">
                    {t('{n}/{max} LEDs', { n: leds.length, max: MAX_LEDS })}
                </span>
                <Button
                    variant="outline"
                    size="sm"
                    className="h-7 gap-1 text-xs"
                    onClick={addLed}
                    disabled={leds.length >= MAX_LEDS}
                >
                    <PlusIcon className="size-3" />
                    {t('Add LED')}
                </Button>
            </div>

            {/* Table header */}
            {leds.length > 0 && (
                <div className="led-grid gap-2 border-x border-transparent px-3 font-caption text-muted-foreground">
                    <span>{t('Idx')}</span>
                    <span>{t('Name')}</span>
                    <span>{t('MQTT Topic')}</span>
                    <span>{t('Threshold')}</span>
                    <span>{t('Color')}</span>
                    <span>{t('In button')}</span>
                    <span />
                </div>
            )}

            {/* Rows */}
            {leds.map((led, idx) => (
                <div
                    key={idx}
                    className="led-grid items-center gap-2 rounded-md border border-border bg-card px-3 py-2"
                >
                    <NumberInput
                        min={0}
                        max={15}
                        value={led.index}
                        onChange={(e) =>
                            updateLed(idx, {
                                index: Number(e.target.value)
                            })
                        }
                        className="h-8 px-2 text-xs"
                    />
                    <Input
                        value={led.name}
                        onChange={(e) =>
                            updateLed(idx, { name: e.target.value })
                        }
                        className="h-8 px-2 text-xs"
                        placeholder={t('LED name')}
                    />
                    <Input
                        value={led.mqttTopic}
                        onChange={(e) =>
                            updateLed(idx, { mqttTopic: e.target.value })
                        }
                        className="h-8 px-2 text-xs"
                        placeholder={t('e.g. {topic}', {
                            topic: 'physics_output_eu07/shp_state'
                        })}
                    />
                    <NumberInput
                        step={0.01}
                        min={0}
                        max={1}
                        value={led.threshold}
                        onChange={(e) =>
                            updateLed(idx, {
                                threshold: Number(e.target.value)
                            })
                        }
                        className="h-8 px-2 text-xs"
                    />
                    <Select
                        value={led.color}
                        onValueChange={(v) => updateLed(idx, { color: v })}
                    >
                        <SelectTrigger
                            size="sm"
                            className="w-full min-w-0 gap-1 px-2 text-xs"
                        >
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                            {LED_COLORS.map((c) => (
                                <SelectItem
                                    key={c}
                                    value={c}
                                    className="text-xs"
                                >
                                    {t(c)}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                    <NumberInput
                        min={0}
                        max={MAX_BUTTONS - 1}
                        value={led.button ?? ''}
                        onChange={(e) =>
                            updateLed(idx, {
                                button:
                                    e.target.value === ''
                                        ? undefined
                                        : Number(e.target.value)
                            })
                        }
                        className="h-8 px-2 text-xs"
                        aria-label={t('In button')}
                    />
                    <Button
                        variant="ghost"
                        size="icon"
                        className="size-8"
                        onClick={() => removeLed(idx)}
                    >
                        <Trash2Icon className="size-3 text-destructive" />
                    </Button>
                </div>
            ))}

            {leds.length === 0 && (
                <div className="flex h-24 items-center justify-center text-sm text-muted-foreground">
                    {t('No LEDs configured')}
                </div>
            )}
        </div>
    )
}
