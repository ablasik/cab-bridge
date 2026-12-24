import { PlusIcon, Trash2Icon } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { cn } from '@/lib/utils'
import type { ProfileEditorState } from '../hooks/use-profile-editor'
import { useT } from '@/lib/i18n'

export function GroupsTab({ editor }: { editor: ProfileEditorState }) {
    const t = useT()
    if (!editor.draft) return null
    const groups = editor.draft.buttonGroups
    const buttons = editor.draft.buttons

    const addGroup = () => {
        editor.updateDraft((d) => ({
            ...d,
            buttonGroups: [...d.buttonGroups, { label: '', buttonIndices: [] }]
        }))
    }

    const removeGroup = (idx: number) => {
        editor.updateDraft((d) => ({
            ...d,
            buttonGroups: d.buttonGroups.filter((_, i) => i !== idx)
        }))
    }

    const updateGroupLabel = (idx: number, label: string) => {
        editor.updateDraft((d) => ({
            ...d,
            buttonGroups: d.buttonGroups.map((g, i) =>
                i === idx ? { ...g, label } : g
            )
        }))
    }

    const toggleButtonInGroup = (groupIdx: number, buttonIndex: number) => {
        editor.updateDraft((d) => ({
            ...d,
            buttonGroups: d.buttonGroups.map((g, i) => {
                if (i !== groupIdx) return g
                const has = g.buttonIndices.includes(buttonIndex)
                return {
                    ...g,
                    buttonIndices: has
                        ? g.buttonIndices.filter((bi) => bi !== buttonIndex)
                        : [...g.buttonIndices, buttonIndex].sort(
                              (a, b) => a - b
                          )
                }
            })
        }))
    }

    return (
        <div className="flex flex-col gap-3">
            {/* Header */}
            <div className="flex items-center justify-between">
                <span className="text-xs text-muted-foreground">
                    {t('Groups: {n}', { n: groups.length })}
                </span>
                <Button
                    variant="outline"
                    size="sm"
                    className="h-7 gap-1 text-xs"
                    onClick={addGroup}
                >
                    <PlusIcon className="size-3" />
                    {t('Add Group')}
                </Button>
            </div>

            {/* Groups */}
            {groups.map((group, idx) => (
                <div
                    key={idx}
                    className="rounded-md border border-border bg-card px-3 py-3"
                >
                    <div className="flex items-center gap-2">
                        <div className="flex-1 grid gap-1">
                            <Label className="font-caption">
                                {t('Group Label')}
                            </Label>
                            <Input
                                value={group.label}
                                onChange={(e) =>
                                    updateGroupLabel(idx, e.target.value)
                                }
                                className="h-7 text-xs"
                                placeholder={t('e.g. Pantographs')}
                            />
                        </div>
                        <Button
                            variant="ghost"
                            size="icon"
                            className="size-6 mt-5"
                            onClick={() => removeGroup(idx)}
                        >
                            <Trash2Icon className="size-3 text-destructive" />
                        </Button>
                    </div>

                    {/* Button selector */}
                    <div className="mt-2">
                        <Label className="font-caption text-muted-foreground">
                            {t('Buttons')}
                        </Label>
                        {buttons.length > 0 ? (
                            <div className="mt-1 flex flex-wrap gap-1">
                                {buttons.map((btn) => {
                                    const selected =
                                        group.buttonIndices.includes(btn.index)
                                    return (
                                        <button
                                            key={btn.index}
                                            onClick={() =>
                                                toggleButtonInGroup(
                                                    idx,
                                                    btn.index
                                                )
                                            }
                                            className={cn(
                                                'rounded-md border px-2 py-0.5 font-caption transition-colors cursor-pointer',
                                                selected
                                                    ? 'border-primary bg-primary/10 text-primary'
                                                    : 'border-border text-muted-foreground hover:border-border'
                                            )}
                                        >
                                            {btn.index}:{' '}
                                            {btn.name || t('Unnamed')}
                                        </button>
                                    )
                                })}
                            </div>
                        ) : (
                            <p className="mt-1 font-caption text-muted-foreground">
                                {t('Add buttons in the Buttons tab first')}
                            </p>
                        )}
                    </div>
                </div>
            ))}

            {groups.length === 0 && (
                <div className="flex h-24 items-center justify-center text-sm text-muted-foreground">
                    {t('No button groups configured')}
                </div>
            )}
        </div>
    )
}
