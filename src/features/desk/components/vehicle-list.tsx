import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { useProfileDraft } from '@/hooks/use-profile-draft'
import { tMessage, useT } from '@/lib/i18n'
import { cn } from '@/lib/utils'

export function VehicleList() {
    const t = useT()
    const { profiles, activeProfile, setActiveProfile, setPage } =
        useBridgeStore()
    const { leave } = useProfileDraft()

    const choose = async (name: string) => {
        if (name === activeProfile?.name || !(await leave())) return
        try {
            await setActiveProfile(name)
        } catch (error) {
            toast.error(tMessage(String(error)))
        }
    }
    const add = async () => {
        if (await leave()) setPage('editor')
    }

    return (
        <aside className="min-h-0 overflow-auto border-l bg-card px-5 py-6">
            <h3 className="mb-3 text-base font-semibold">{t('Vehicle')}</h3>
            <ul className="grid gap-2">
                {profiles.map((p) => (
                    <li key={p.name}>
                        <button
                            type="button"
                            aria-pressed={p.name === activeProfile?.name}
                            onClick={() => choose(p.name)}
                            title={p.description}
                            className={cn(
                                'w-full rounded-lg border px-3.5 py-3 text-left outline-none hover:border-primary focus-visible:ring-2 focus-visible:ring-ring',
                                p.name === activeProfile?.name &&
                                    'border-primary bg-accent'
                            )}
                        >
                            <b className="block font-semibold">
                                {p.locomotive || p.name}
                            </b>
                            <span className="line-clamp-2 text-sm text-muted-foreground">
                                {p.description || p.name}
                            </span>
                        </button>
                    </li>
                ))}
            </ul>
            <Button variant="outline" className="mt-3 w-full" onClick={add}>
                {t('Add a vehicle')}
            </Button>
        </aside>
    )
}
