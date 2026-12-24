import { FilePenLineIcon } from 'lucide-react'
import { useProfileEditor } from '../hooks/use-profile-editor'
import { ProfileSidebar } from './profile-sidebar'
import { EditorForm } from './editor-form'
import { EditorToolbar, ValidationPanel } from './editor-toolbar'
import { useT } from '@/lib/i18n'

export function EditorLayout() {
    const t = useT()
    const editor = useProfileEditor()

    return (
        <div className="flex h-full">
            {/* Left — Profile list */}
            <ProfileSidebar editor={editor} />

            {/* Right — Editor form */}
            <div className="flex min-w-0 flex-1 flex-col">
                {editor.draft && (
                    <>
                        <EditorToolbar editor={editor} />
                        <ValidationPanel editor={editor} />
                        <EditorForm editor={editor} />
                    </>
                )}
                {!editor.draft && (
                    <div className="flex flex-1 flex-col items-center justify-center gap-4">
                        <div className="flex size-14 items-center justify-center rounded-xl border border-border bg-muted/30">
                            <FilePenLineIcon className="size-7 text-muted-foreground" />
                        </div>
                        <div className="flex flex-col items-center gap-1.5 text-center">
                            <h3 className="text-sm font-semibold">
                                {t('No profile selected')}
                            </h3>
                            <p className="max-w-xs font-caption text-muted-foreground">
                                {t(
                                    'Pick a profile from the list, or create one with the plus button.'
                                )}
                            </p>
                        </div>
                    </div>
                )}
            </div>
        </div>
    )
}
