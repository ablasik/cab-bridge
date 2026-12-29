import { useEffect, useState } from 'react'
import { Check, ChevronRight, FilePenLine, TrainFront } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Row } from '@/components/stage'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { useProfileDraft } from '@/hooks/use-profile-draft'
import { tMessage, useT } from '@/lib/i18n'
import { api } from '@/lib/tauri'
import type { ControllerProfile } from '@/types/profile'

export function VehicleList() {
    const t = useT(),
        { profiles, activeProfile, setActiveProfile, setPage, openEditor } =
            useBridgeStore()
    const { leave } = useProfileDraft()
    const [name, select] = useState(activeProfile?.name)
    const [query, filter] = useState('')
    const [detail, loaded] = useState<ControllerProfile>()
    const [busy, setBusy] = useState(false)
    const visible = profiles.filter((p) =>
        (p.name + ' ' + p.locomotive + ' ' + p.description)
            .toLocaleLowerCase()
            .includes(query.trim().toLocaleLowerCase())
    )
    const chosen = visible.find((p) => p.name === name) ?? visible[0]
    const selected = chosen?.name,
        current = selected === activeProfile?.name
    const data = current
        ? activeProfile
        : detail?.name === selected
          ? detail
          : null
    useEffect(() => {
        if (!selected || current) return
        let valid = true
        api.loadProfile(selected)
            .then((p) => {
                if (valid) loaded(p)
            })
            .catch((e) => {
                if (valid) toast.error(tMessage(String(e)))
            })
        return () => {
            valid = false
        }
    }, [current, selected])
    async function apply() {
        if (!selected || busy) return
        setBusy(true)
        try {
            if (!current) {
                if (!(await leave())) return
                await setActiveProfile(selected)
            }
            await setPage('desk')
        } catch (e) {
            toast.error(tMessage(String(e)))
        } finally {
            setBusy(false)
        }
    }
    return (
        <div className="workspace">
            <section className="work-list">
                <h1>{t('Vehicles')}</h1>
                <div className="mt-4 mb-5 flex gap-3">
                    <Input
                        type="search"
                        value={query}
                        placeholder={t('Find a vehicle')}
                        aria-label={t('Find a vehicle')}
                        onChange={(e) => filter(e.target.value)}
                    />
                    <Button
                        variant="outline"
                        onClick={async () => {
                            if (await leave()) openEditor()
                        }}
                    >
                        {t('Add a vehicle')}
                    </Button>
                </div>
                <ul className="divide-y border-y">
                    {visible.map((p) => (
                        <li key={p.name}>
                            <button
                                className="vehicle-row"
                                aria-pressed={p.name === selected}
                                onClick={() => select(p.name)}
                            >
                                <TrainFront size={22} />
                                <span className="min-w-0 flex-1">
                                    <strong className="block">
                                        {p.locomotive || p.name}
                                    </strong>
                                    <span className="line-clamp-2 text-sm text-muted-foreground">
                                        {p.description || p.name}
                                    </span>
                                </span>
                                {p.name === activeProfile?.name && (
                                    <span className="flex shrink-0 items-center gap-1 text-sm font-medium text-success">
                                        <Check size={16} />
                                        {t('Active')}
                                    </span>
                                )}
                                <ChevronRight size={16} />
                            </button>
                        </li>
                    ))}
                </ul>
                {!chosen && (
                    <p className="py-5 text-muted-foreground">
                        {t('No matching vehicles')}
                    </p>
                )}
            </section>
            <aside className="inspector">
                {chosen && (
                    <>
                        <span className="eyebrow">{t('Vehicle profile')}</span>
                        <h2>{chosen.locomotive || chosen.name}</h2>
                        <p className="my-3 text-muted-foreground">
                            {chosen.description}
                        </p>
                        {data && (
                            <>
                                {(
                                    [
                                        [
                                            'Levers',
                                            data.axes.filter(
                                                (a) => a.index !== 8
                                            )
                                        ],
                                        ['Buttons', data.buttons],
                                        ['Button lights', data.leds],
                                        ['Screen', data.screenControls]
                                    ] as const
                                ).map(([label, items]) => (
                                    <Row key={label} title={t(label)}>
                                        {items.length}
                                    </Row>
                                ))}
                            </>
                        )}
                        <Button
                            disabled={busy}
                            className="mt-6 w-full"
                            onClick={apply}
                        >
                            <Check />
                            {t(current ? 'Back to desk' : 'Use this profile')}
                        </Button>
                        <Button
                            variant="outline"
                            className="mt-3 w-full"
                            onClick={async () => {
                                if (await leave()) openEditor(selected)
                            }}
                        >
                            <FilePenLine />
                            {t('Profile editor')}
                        </Button>
                    </>
                )}
            </aside>
        </div>
    )
}
