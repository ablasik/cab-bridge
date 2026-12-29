import { useState } from 'react'
import {
    AlertTriangleIcon,
    ChevronDownIcon,
    CircleXIcon,
    CopyIcon,
    DownloadIcon,
    PlayIcon,
    RotateCcwIcon,
    SaveIcon
} from 'lucide-react'
import { save } from '@tauri-apps/plugin-dialog'
import { toast } from 'sonner'
import { api } from '@/lib/tauri'
import { Button } from '@/components/ui/button'
import {
    Dialog,
    DialogContent,
    DialogFooter,
    DialogHeader,
    DialogTitle,
    DialogTrigger
} from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import type { ProfileEditorState } from '../hooks/use-profile-editor'
import { tMessage, useT } from '@/lib/i18n'

export function EditorToolbar({ editor }: { editor: ProfileEditorState }) {
    const t = useT()
    return (
        <div className="flex min-h-14 shrink-0 flex-wrap items-center gap-2 border-b bg-card px-5 py-3 xl:px-7">
            <h2 className="truncate text-sm font-semibold">
                {editor.draft?.name || t('New profile')}
            </h2>
            {editor.isDirty && (
                <span className="shrink-0 font-caption text-primary">
                    {t('Unsaved changes')}
                </span>
            )}

            <div className="flex-1" />

            <Button
                variant="default"
                size="sm"
                className="h-8 gap-1.5 text-xs"
                onClick={editor.save}
                disabled={!editor.isDirty}
            >
                <SaveIcon className="size-3" />
                {t('Save')}
            </Button>

            <SaveAsDialog editor={editor} />

            <ExportButton name={editor.selectedName} />

            <Button
                variant="outline"
                size="sm"
                className="h-8 gap-1.5 text-xs"
                onClick={editor.revert}
                disabled={!editor.isDirty || !editor.selectedName}
            >
                <RotateCcwIcon className="size-3" />
                {t('Revert')}
            </Button>

            <Button
                variant="outline"
                size="sm"
                className="h-8 gap-1.5 text-xs"
                onClick={editor.activate}
                disabled={!editor.selectedName}
            >
                <PlayIcon className="size-3" />
                {t('Activate')}
            </Button>
        </div>
    )
}

export function ValidationPanel({ editor }: { editor: ProfileEditorState }) {
    const t = useT()
    const [expanded, setExpanded] = useState(false)
    const vr = editor.validationResult
    if (!vr) return null

    const errorCount = vr.errors.length
    const warningCount = vr.warnings.length

    if (errorCount + warningCount === 0) return null

    return (
        <div className="shrink-0 border-b bg-card">
            <button
                type="button"
                className="flex w-full cursor-pointer items-center gap-3 px-3 py-1.5 transition-colors hover:bg-muted/30"
                onClick={() => setExpanded((v) => !v)}
            >
                {errorCount > 0 && (
                    <span className="flex items-center gap-1 font-caption font-medium text-destructive">
                        <CircleXIcon className="size-3" />
                        {errorCount}
                    </span>
                )}
                {warningCount > 0 && (
                    <span className="flex items-center gap-1 font-caption font-medium text-warning">
                        <AlertTriangleIcon className="size-3" />
                        {warningCount}
                    </span>
                )}
                <span className="font-caption text-muted-foreground">
                    {errorCount > 0 ? t('Profile has issues') : t('Warnings')}
                </span>
                <ChevronDownIcon
                    className={`ml-auto size-3 text-muted-foreground transition-transform ${expanded ? 'rotate-180' : ''}`}
                />
            </button>
            {expanded && (
                <div className="border-t border-border">
                    <div className="flex justify-end px-3 pt-1">
                        <button
                            type="button"
                            className="flex cursor-pointer items-center gap-1 rounded px-1.5 py-0.5 font-caption text-muted-foreground transition-colors hover:bg-muted/50 hover:text-foreground"
                            onClick={(e) => {
                                e.stopPropagation()
                                const text = [
                                    ...vr.errors.map((e) =>
                                        t('ERROR: {text}', {
                                            text: tMessage(e)
                                        })
                                    ),
                                    ...vr.warnings.map((w) =>
                                        t('WARN: {text}', { text: tMessage(w) })
                                    )
                                ].join('\n')
                                navigator.clipboard.writeText(text)
                                toast.success(t('Copied to clipboard'))
                            }}
                        >
                            <CopyIcon className="size-3" />
                            {t('Copy all')}
                        </button>
                    </div>
                    <ul className="flex max-h-28 flex-col gap-px overflow-y-auto px-3 pb-1.5 select-text">
                        {vr.errors.map((err, i) => (
                            <li
                                key={`e${i}`}
                                className="flex items-start gap-1.5 py-px font-caption text-foreground/80"
                            >
                                <CircleXIcon className="mt-0.5 size-3 shrink-0 text-destructive" />
                                {tMessage(err)}
                            </li>
                        ))}
                        {vr.warnings.map((warn, i) => (
                            <li
                                key={`w${i}`}
                                className="flex items-start gap-1.5 py-px font-caption text-foreground/80"
                            >
                                <AlertTriangleIcon className="mt-0.5 size-3 shrink-0 text-warning" />
                                {tMessage(warn)}
                            </li>
                        ))}
                    </ul>
                </div>
            )}
        </div>
    )
}

function ExportButton({ name }: { name: string | null }) {
    const t = useT()
    const handleExport = async () => {
        if (!name) return
        const path = await save({
            defaultPath: `${name}.json`,
            filters: [{ name: 'JSON', extensions: ['json'] }]
        })
        if (!path) return
        try {
            await api.exportProfile(name, path)
            toast.success(t('Exported "{name}"', { name }))
        } catch (err) {
            toast.error(tMessage(String(err)))
        }
    }

    return (
        <Button
            variant="outline"
            size="sm"
            className="h-8 gap-1.5 text-xs"
            onClick={handleExport}
            disabled={!name}
        >
            <DownloadIcon className="size-3" />
            {t('Export')}
        </Button>
    )
}

function SaveAsDialog({ editor }: { editor: ProfileEditorState }) {
    const t = useT()
    const [open, setOpen] = useState(false)
    const [name, setName] = useState('')

    const handleSave = async () => {
        if (!name.trim()) return
        await editor.saveAs(name.trim())
        setOpen(false)
        setName('')
    }

    return (
        <Dialog open={open} onOpenChange={setOpen}>
            <DialogTrigger asChild>
                <Button variant="outline" size="sm" className="h-7 text-xs">
                    {t('Save As')}
                </Button>
            </DialogTrigger>
            <DialogContent>
                <DialogHeader>
                    <DialogTitle>{t('Save As')}</DialogTitle>
                </DialogHeader>
                <Input
                    value={name}
                    onChange={(e) => setName(e.target.value)}
                    placeholder={t('New profile name')}
                    onKeyDown={(e) => e.key === 'Enter' && handleSave()}
                />
                <DialogFooter>
                    <Button onClick={handleSave} disabled={!name.trim()}>
                        {t('Save')}
                    </Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    )
}
