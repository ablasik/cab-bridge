import { Button } from '@/components/ui/button'
import { useProfileDraft } from '@/hooks/use-profile-draft'
import { useT } from '@/lib/i18n'

/** Appears under every page as long as the vehicle has changes that are not saved. */
export function SaveBar() {
    const t = useT()
    const { profile, dirty, save, discard } = useProfileDraft()
    if (!dirty || !profile) return null

    return (
        <div className="flex shrink-0 items-center gap-2.5 border-t bg-primary px-(--shell-inset) py-2.5 text-primary-foreground">
            <span role="status" className="mr-auto min-w-0 truncate">
                {t('Unsaved changes: {name}', {
                    name: profile.locomotive || profile.name
                })}
            </span>
            <Button variant="ghost" onClick={discard}>
                {t('Undo')}
            </Button>
            <Button variant="secondary" onClick={save}>
                {t('Save')}
            </Button>
        </div>
    )
}
