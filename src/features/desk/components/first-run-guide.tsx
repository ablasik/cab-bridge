import { Button } from '@/components/ui/button'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { setFirstRunFlag, useFirstRunStep } from '@/hooks/use-first-run'
import { FIRST_RUN_STEPS, type FirstRunStep } from '@/lib/first-run'
import { useT, type TextKey } from '@/lib/i18n'

const TEXTS: Record<FirstRunStep, { title: TextKey; hint: TextKey }> = {
    desk: {
        title: 'Connect the desk',
        hint: 'Plug the charger into POWER and the computer into DATA. The screen of the desk lights up. After the first time it also works over Wi-Fi: choose it in the settings.'
    },
    game: {
        title: 'Connect SimRail',
        hint: 'Start SimRail and turn on External input in its control options. It connects once you sit in the cab. Turned on during a ride, it works from the next session.'
    },
    vehicle: {
        title: 'Choose the vehicle',
        hint: 'Choose the vehicle you will drive in Vehicles.'
    },
    levers: {
        title: 'Calibrate the levers',
        hint: 'Move each lever through its whole range once, so the desk knows its ends.'
    },
    buttons: {
        title: 'Check the buttons',
        hint: 'Press any button of the desk. The buttons page shows what the desk sends.'
    }
}

/** The next step from a new install to the first drive. Gone when all is done, never in the way. */
export function FirstRunGuide() {
    const t = useT()
    const store = useBridgeStore()
    const { step, uncalibrated, flags } = useFirstRunStep()
    if (flags.hidden || flags.done || !step) return null

    type Action = { label: TextKey; run: () => void } | undefined
    const action = (
        {
            vehicle: {
                label: 'Vehicles',
                run: () => store.setPage('vehicles')
            },
            desk: {
                label: 'Open settings',
                run: () => store.setPage('settings')
            },
            game:
                store.bridgeMode === 'Disabled'
                    ? {
                          label: 'Turn on',
                          run: () => void store.setBridgeMode('Mqtt')
                      }
                    : undefined,

            levers: {
                label: 'Calibrate',
                run: () => store.openLever(uncalibrated ?? 0, true)
            },
            buttons: { label: 'Buttons', run: () => store.setPage('buttons') }
        } satisfies Record<FirstRunStep, Action>
    )[step]

    return (
        <section
            aria-label={t('First drive')}
            className="rounded-lg border bg-card p-4 text-card-foreground"
        >
            <p className="font-caption text-muted-foreground">
                {t('First drive')} ·{' '}
                {t('Step {n} of {total}', {
                    n: FIRST_RUN_STEPS.indexOf(step) + 1,
                    total: FIRST_RUN_STEPS.length
                })}
            </p>
            {step === 'desk' && !store.serialConnected ? (
                <p className="mt-1 text-sm text-muted-foreground">
                    {t(
                        'After the first USB connection, you can also set up Wi-Fi.'
                    )}
                </p>
            ) : (
                <>
                    <h3 className="mt-1 text-base font-semibold">
                        {t(TEXTS[step].title)}
                    </h3>
                    <p className="mt-0.5 text-sm text-muted-foreground">
                        {t(TEXTS[step].hint)}
                    </p>
                </>
            )}
            <div className="mt-3 flex gap-2">
                {action && (
                    <Button size="sm" onClick={action.run}>
                        {t(action.label)}
                    </Button>
                )}
                <Button
                    size="sm"
                    variant="ghost"
                    onClick={() => setFirstRunFlag('hidden')}
                >
                    {t('Hide')}
                </Button>
            </div>
        </section>
    )
}
