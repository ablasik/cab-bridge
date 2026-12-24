import { Row } from '@/components/stage'
import { Switch } from '@/components/ui/switch'
import { useProfileDraft } from '@/hooks/use-profile-draft'
import { useT } from '@/lib/i18n'
import type { ScreenControl } from '@/types/profile'

export function ScreenPage() {
    const t = useT()
    const { profile, change } = useProfileDraft()
    const controls = profile?.screenControls ?? []

    const describe = (c: ScreenControl) => {
        const how =
            c.type === 'choice'
                ? c.options.map((o) => o.label).join(', ')
                : t(c.type === 'toggle' ? 'On and off' : 'One press')
        return c.confirm ? `${how}. ${t('Asks first.')}` : how
    }
    const show = (at: number, visible: boolean) =>
        change((p) => ({
            ...p,
            screenControls: p.screenControls.map((c, i) =>
                i === at ? { ...c, hidden: !visible } : c
            )
        }))

    return (
        <div className="h-full overflow-auto px-10 py-7.5">
            <div className="max-w-3xl">
                <h2 className="text-[26px] leading-tight font-semibold">
                    {t('Screen')}
                </h2>
                <p className="mb-3.5 text-muted-foreground">
                    {t(
                        controls.length > 0
                            ? 'Functions you operate with the knob on the screen of the desk.'
                            : 'This vehicle has no functions for the screen. Add them in the profile editor, under Settings.'
                    )}
                </p>
                {controls.map((c, i) => (
                    <Row key={c.label + i} title={c.label} hint={describe(c)}>
                        <Switch
                            aria-label={c.label}
                            checked={!c.hidden}
                            onCheckedChange={(on) => show(i, on)}
                        />
                    </Row>
                ))}
            </div>
        </div>
    )
}
