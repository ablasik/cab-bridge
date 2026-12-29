import { PlusIcon, Trash2Icon, XIcon } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import {
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue
} from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import type { ScreenControl, ScreenOption } from '@/types/profile'
import type { ProfileEditorState } from '../hooks/use-profile-editor'
import { useT, t, type TextKey } from '@/lib/i18n'

/** Limits of the controller's screen (src-firmware/firmware/telemetry.h). */
const MAX_CONTROLS = 32
const MAX_LABEL = 16
const MAX_VALUE = 8

const TYPES: { value: ScreenControl['type']; label: TextKey }[] = [
    { value: 'toggle', label: 'On/off' },
    { value: 'momentary', label: 'Push' },
    { value: 'choice', label: 'Choice' }
]

const newControl = (): ScreenControl => ({
    label: '',
    type: 'toggle',
    mqttTopic: '',
    options: [
        { label: t('Off'), value: 0 },
        { label: t('On'), value: 1 }
    ],
    confirm: false
})

/** Functions operated from the controller's own screen. */
export function ScreenTab({ editor }: { editor: ProfileEditorState }) {
    const t = useT()
    if (!editor.draft) return null
    const controls = editor.draft.screenControls

    const setControls = (next: ScreenControl[]) =>
        editor.updateDraft((d) => ({ ...d, screenControls: next }))
    const update = (idx: number, partial: Partial<ScreenControl>) =>
        setControls(
            controls.map((c, i) => (i === idx ? { ...c, ...partial } : c))
        )
    const updateOption = (
        idx: number,
        option: number,
        partial: Partial<ScreenOption>
    ) =>
        update(idx, {
            options: controls[idx].options.map((o, i) =>
                i === option ? { ...o, ...partial } : o
            )
        })

    return (
        <div className="flex flex-col gap-2">
            <div className="flex items-center justify-between">
                <span className="text-xs text-muted-foreground">
                    {t("{n}/{max} functions on the controller's screen", {
                        n: controls.length,
                        max: MAX_CONTROLS
                    })}
                </span>
                <Button
                    variant="outline"
                    size="sm"
                    className="h-7 gap-1 text-xs"
                    onClick={() => setControls([...controls, newControl()])}
                    disabled={controls.length >= MAX_CONTROLS}
                >
                    <PlusIcon className="size-3" />
                    {t('Add function')}
                </Button>
            </div>

            {controls.map((control, idx) => (
                <div
                    key={idx}
                    className="flex flex-col gap-3 rounded-md border border-border bg-card p-3"
                >
                    <div className="grid grid-cols-[minmax(9rem,1fr)_8.75rem_minmax(0,2fr)_2rem] items-end gap-2">
                        <div className="grid min-w-0 gap-1.5">
                            <Label
                                htmlFor={`screen-label-${idx}`}
                                className="font-caption"
                            >
                                {t('Label')}
                            </Label>
                            <Input
                                id={`screen-label-${idx}`}
                                value={control.label}
                                maxLength={MAX_LABEL}
                                onChange={(e) =>
                                    update(idx, { label: e.target.value })
                                }
                                className="h-8 px-2 text-xs"
                                placeholder={t('e.g. Wiper')}
                            />
                        </div>
                        <div className="grid min-w-0 gap-1.5">
                            <Label className="font-caption">{t('Type')}</Label>
                            <Select
                                value={control.type}
                                onValueChange={(v) => {
                                    const type = v as ScreenControl['type']
                                    update(idx, {
                                        type,
                                        // Only a choice has more than two values
                                        options:
                                            type === 'choice'
                                                ? control.options
                                                : control.options.slice(0, 2)
                                    })
                                }}
                            >
                                <SelectTrigger
                                    size="sm"
                                    aria-label={t('Type')}
                                    className="w-full min-w-0 gap-1 px-2 text-xs"
                                >
                                    <SelectValue />
                                </SelectTrigger>
                                <SelectContent>
                                    {TYPES.map((type) => (
                                        <SelectItem
                                            key={type.value}
                                            value={type.value}
                                            className="text-xs"
                                        >
                                            {t(type.label)}
                                        </SelectItem>
                                    ))}
                                </SelectContent>
                            </Select>
                        </div>
                        <div className="grid min-w-0 gap-1.5">
                            <Label
                                htmlFor={`screen-topic-${idx}`}
                                className="font-caption"
                            >
                                {t('MQTT Topic')}
                            </Label>
                            <Input
                                id={`screen-topic-${idx}`}
                                value={control.mqttTopic}
                                onChange={(e) =>
                                    update(idx, { mqttTopic: e.target.value })
                                }
                                className="h-8 px-2 text-xs"
                                placeholder={t('e.g. {topic}', {
                                    topic: 'physics_input_impuls/wiper'
                                })}
                            />
                        </div>
                        <Button
                            variant="ghost"
                            size="icon"
                            className="size-8"
                            aria-label={t('Remove {name}', {
                                name: control.label || t('function')
                            })}
                            onClick={() =>
                                setControls(
                                    controls.filter((_, i) => i !== idx)
                                )
                            }
                        >
                            <Trash2Icon className="size-3 text-destructive" />
                        </Button>
                    </div>

                    <div className="flex flex-wrap items-center gap-2">
                        {control.options.map((option, o) => (
                            <div key={o} className="flex items-center gap-2">
                                {control.type === 'momentary' ? (
                                    <span className="font-caption text-muted-foreground">
                                        {o === 0 ? t('Released') : t('Pressed')}
                                    </span>
                                ) : (
                                    <Input
                                        aria-label={t('Name of value {n}', {
                                            n: o + 1
                                        })}
                                        value={option.label}
                                        maxLength={MAX_VALUE}
                                        onChange={(e) =>
                                            updateOption(idx, o, {
                                                label: e.target.value
                                            })
                                        }
                                        className="h-8 w-24 text-xs"
                                    />
                                )}
                                <Input
                                    aria-label={t('Value {n}', { n: o + 1 })}
                                    type="number"
                                    step="any"
                                    value={option.value}
                                    onChange={(e) =>
                                        updateOption(idx, o, {
                                            value: Number(e.target.value)
                                        })
                                    }
                                    className="h-8 w-20 text-xs"
                                />
                                {control.options.length > 2 && (
                                    <Button
                                        variant="ghost"
                                        size="icon"
                                        className="size-6"
                                        aria-label={t('Remove value {name}', {
                                            name: option.label
                                        })}
                                        onClick={() =>
                                            update(idx, {
                                                options: control.options.filter(
                                                    (_, i) => i !== o
                                                )
                                            })
                                        }
                                    >
                                        <XIcon className="size-3" />
                                    </Button>
                                )}
                            </div>
                        ))}
                        {control.type === 'choice' && (
                            <Button
                                variant="ghost"
                                size="sm"
                                className="h-7 gap-1 text-xs"
                                onClick={() =>
                                    update(idx, {
                                        options: [
                                            ...control.options,
                                            { label: '', value: 0 }
                                        ]
                                    })
                                }
                            >
                                <PlusIcon className="size-3" />
                                {t('Add value')}
                            </Button>
                        )}
                        <Label
                            htmlFor={`screen-confirm-${idx}`}
                            className="ml-auto h-7 gap-2 text-xs"
                        >
                            <Switch
                                id={`screen-confirm-${idx}`}
                                size="sm"
                                checked={control.confirm}
                                onCheckedChange={(v) =>
                                    update(idx, { confirm: v })
                                }
                            />
                            {t('Ask first')}
                        </Label>
                    </div>
                </div>
            ))}
        </div>
    )
}
