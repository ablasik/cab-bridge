import { useState } from 'react'
import {
    ArrowLeftIcon,
    PlusIcon,
    Trash2Icon,
    CopyIcon,
    FolderInputIcon
} from 'lucide-react'
import { open } from '@tauri-apps/plugin-dialog'
import { toast } from 'sonner'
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
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { api } from '@/lib/tauri'
import { cn } from '@/lib/utils'
import type {
    EditorSubTab,
    ProfileEditorState
} from '../hooks/use-profile-editor'
import { tMessage, useT, type TextKey } from '@/lib/i18n'

export function ProfileSidebar({ editor }: { editor: ProfileEditorState }) {
    const t = useT()
    const { profiles, activeProfile, refreshProfiles, setPage } =
        useBridgeStore()

    const handleImport = async () => {
        const path = await open({
            filters: [{ name: 'JSON', extensions: ['json'] }],
            multiple: false
        })
        if (!path) return
        try {
            const imported = await api.importProfile(path)
            await refreshProfiles()
            editor.selectProfile(imported.name)
            toast.success(t('Imported "{name}"', { name: imported.name }))
        } catch (err) {
            toast.error(tMessage(String(err)))
        }
    }

    return (
        <div className="flex w-56 shrink-0 flex-col border-r">
            <Button
                variant="ghost"
                className="mx-2 mt-2 justify-start"
                onClick={() => setPage('settings')}
            >
                <ArrowLeftIcon />
                {t('Back to settings')}
            </Button>
            {/* Header */}
            <div className="flex h-11 shrink-0 items-center justify-between border-b pr-2 pl-4">
                <h2 className="text-sm font-semibold">{t('Profiles')}</h2>
                <div className="flex gap-1">
                    <Button
                        variant="ghost"
                        size="icon"
                        className="size-6"
                        onClick={editor.createNew}
                        aria-label={t('New profile')}
                        title={t('New profile (Ctrl+N)')}
                    >
                        <PlusIcon className="size-3.5" />
                    </Button>
                    <Button
                        variant="ghost"
                        size="icon"
                        className="size-6"
                        onClick={handleImport}
                        aria-label={t('Import profile')}
                        title={t('Import profile')}
                    >
                        <FolderInputIcon className="size-3.5" />
                    </Button>
                </div>
            </div>

            {/* List */}
            <div className="min-h-24 flex-1 overflow-auto p-2">
                {profiles.map((p) => (
                    <button
                        key={p.name}
                        onClick={() => editor.selectProfile(p.name)}
                        className={cn(
                            'flex w-full flex-col items-start rounded-md px-2.5 py-2 text-left transition-colors cursor-pointer',
                            editor.selectedName === p.name
                                ? 'bg-accent'
                                : 'hover:bg-muted'
                        )}
                    >
                        <span className="flex w-full items-center gap-2 text-sm font-medium">
                            <span className="truncate">{p.name}</span>
                            {activeProfile?.name === p.name && (
                                <span className="ml-auto font-caption font-normal text-primary">
                                    {t('Active')}
                                </span>
                            )}
                        </span>
                        <span className="font-caption text-muted-foreground">
                            {p.locomotive} · {p.simulator}
                        </span>
                        {p.changed && (
                            <span className="mt-0.5 font-caption text-muted-foreground">
                                {t(
                                    'Changed by you, so updates of DragonBridge leave it as it is. Delete it to get the original back.'
                                )}
                            </span>
                        )}
                        {p.description && (
                            <span className="mt-0.5 line-clamp-1 font-caption text-muted-foreground">
                                {p.description}
                            </span>
                        )}
                    </button>
                ))}
            </div>

            {/* Context actions */}
            {editor.selectedName && (
                <div className="flex gap-1 px-2 pb-2">
                    <DuplicateDialog editor={editor} />
                    <DeleteDialog editor={editor} />
                </div>
            )}

            {editor.draft && <SectionNav editor={editor} />}
        </div>
    )
}

const SECTIONS: { id: EditorSubTab; label: TextKey }[] = [
    { id: 'general', label: 'General' },
    { id: 'controller', label: 'Controller' },
    { id: 'axes', label: 'Axes' },
    { id: 'buttons', label: 'Buttons' },
    { id: 'groups', label: 'Groups' },
    { id: 'leds', label: 'LEDs' },
    { id: 'gauges', label: 'Gauges' },
    { id: 'screen', label: 'Screen' },
    { id: 'drivingState', label: 'Driving state' }
]

function SectionNav({ editor }: { editor: ProfileEditorState }) {
    const t = useT()
    const d = editor.draft
    const counts: Partial<Record<EditorSubTab, number>> = {
        axes: d?.axes.length,
        buttons: d?.buttons.length,
        groups: d?.buttonGroups.length,
        leds: d?.leds.length,
        gauges: d?.gauges.length,
        screen: d?.screenControls.length
    }

    return (
        <nav
            aria-label={t('Profile sections')}
            className="flex shrink-0 flex-col gap-0.5 border-t p-2"
        >
            {SECTIONS.map(({ id, label }) => {
                const active = editor.activeSubTab === id
                return (
                    <button
                        key={id}
                        type="button"
                        aria-current={active ? 'true' : undefined}
                        onClick={() => editor.setActiveSubTab(id)}
                        className={cn(
                            'flex h-7 shrink-0 items-center justify-between rounded-md px-2.5 text-sm transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring',
                            active
                                ? 'bg-accent font-medium'
                                : 'text-muted-foreground hover:bg-muted hover:text-foreground'
                        )}
                    >
                        {t(label)}
                        <span className="font-data text-xs text-muted-foreground">
                            {counts[id]}
                        </span>
                    </button>
                )
            })}
        </nav>
    )
}

function DuplicateDialog({ editor }: { editor: ProfileEditorState }) {
    const t = useT()
    const [open, setOpen] = useState(false)
    const [name, setName] = useState('')

    const handleDuplicate = async () => {
        if (!name.trim()) return
        await editor.duplicateSelected(name.trim())
        setOpen(false)
        setName('')
    }

    return (
        <Dialog open={open} onOpenChange={setOpen}>
            <DialogTrigger asChild>
                <Button
                    variant="ghost"
                    size="sm"
                    className="h-7 gap-1 font-caption"
                >
                    <CopyIcon className="size-3" />
                    {t('Duplicate')}
                </Button>
            </DialogTrigger>
            <DialogContent>
                <DialogHeader>
                    <DialogTitle>{t('Duplicate Profile')}</DialogTitle>
                </DialogHeader>
                <Input
                    value={name}
                    onChange={(e) => setName(e.target.value)}
                    placeholder={t('New profile name')}
                    onKeyDown={(e) => e.key === 'Enter' && handleDuplicate()}
                />
                <DialogFooter>
                    <Button onClick={handleDuplicate} disabled={!name.trim()}>
                        {t('Duplicate')}
                    </Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    )
}

function DeleteDialog({ editor }: { editor: ProfileEditorState }) {
    const t = useT()
    const [open, setOpen] = useState(false)

    return (
        <Dialog open={open} onOpenChange={setOpen}>
            <DialogTrigger asChild>
                <Button
                    variant="ghost"
                    size="sm"
                    className="h-7 gap-1 font-caption text-destructive"
                >
                    <Trash2Icon className="size-3" />
                    {t('Delete')}
                </Button>
            </DialogTrigger>
            <DialogContent>
                <DialogHeader>
                    <DialogTitle>
                        {t('Delete "{name}"?', {
                            name: editor.selectedName ?? ''
                        })}
                    </DialogTitle>
                </DialogHeader>
                <p className="text-sm text-muted-foreground">
                    {t('This cannot be undone.')}
                </p>
                <DialogFooter>
                    <Button variant="outline" onClick={() => setOpen(false)}>
                        {t('Cancel')}
                    </Button>
                    <Button
                        variant="destructive"
                        onClick={() => {
                            editor.deleteSelected()
                            setOpen(false)
                        }}
                    >
                        {t('Delete')}
                    </Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    )
}
