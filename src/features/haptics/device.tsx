import { toast } from 'sonner'
import { useEffect, useState, useRef, useEffectEvent } from 'react'
import { ask } from '@tauri-apps/plugin-dialog'
import { Button } from '@/components/ui/button'
import { controllerApi, DESK_LAYOUT, LEVER_STATUS } from '@/lib/controller'
import { useT } from '@/lib/i18n'
import type { Profile, Sample } from '@/lib/haptics'
import type { Twin } from '@/features/twin/twin-page'
import { useDemo } from '@/features/twin/demo'

export function Device({
    profile,
    side,
    twin,
    wire,
    valid,
    warning
}: {
    warning: boolean
    profile: Profile
    side: number
    twin: Twin
    wire: Sample[]
    valid: boolean
}) {
    const t = useT(),
        demo = useDemo()
    const { live, controller, indices } = twin
    const config = controller.config,
        revision = config?.revision,
        index = indices[side],
        lever = config?.levers[index],
        sensor = live?.levers[index]
    const active = !!((live?.customMask ?? 0) & (1 << index)),
        trial = !!((live?.trialMask ?? 0) & (1 << index))
    const last = useRef(false)
    const [busy, working] = useState(false),
        [error, setError] = useState(false)
    const mounted = useRef(false)
    const trialLever = useRef<number | null>(null)
    const stop = controllerApi.stopCurve
    useEffect(() => {
        mounted.current = true
        return () => {
            mounted.current = false
            if (trialLever.current !== null)
                void stop(trialLever.current).catch(() => {})
        }
    }, [stop])
    useEffect(() => {
        if (!live) return
        if (last.current && !active) toast.info(t('Factory tuning restored'))
        if (!trial) trialLever.current = null
        last.current = active
    }, [active, trial, live, t])
    const available =
        !demo.enabled &&
        config?.layout === DESK_LAYOUT &&
        index >= 0 &&
        revision !== undefined &&
        live?.revision === revision &&
        live.customMask !== undefined
    const healthy =
        available &&
        !config.gamepad &&
        live.playing === false &&
        !live.sweeping &&
        live.powerBoard &&
        live.lampSupply &&
        !live.weakFive &&
        !live.lampShort &&
        sensor?.status === LEVER_STATUS.ok &&
        sensor.motor === 3 &&
        !sensor.fault &&
        sensor.temperature !== undefined &&
        sensor.temperature < 60
    const atRest =
        lever &&
        sensor &&
        sensor.value === (lever.brake || profile.base === 4 ? 0 : 8192)
    const ready =
        valid &&
        healthy &&
        atRest &&
        !live?.trialMask &&
        lever?.feel === profile.base
    async function run(mode: 'apply' | 'trial' | 'stop') {
        if (busy || index < 0 || (!ready && mode !== 'stop')) return
        working(true)
        setError(false)
        try {
            if (mode === 'stop') {
                await stop(index)
                trialLever.current = null
            } else {
                if (
                    !(await ask(
                        (warning
                            ? t(
                                  'New detent in the power range. Check the release simulation before activation.'
                              ) + '\n'
                            : '') +
                            t(
                                mode === 'trial'
                                    ? 'Release the lever and clear its travel. Test at 25% for up to five seconds?'
                                    : 'Apply this force curve until the desk disconnects or its lever settings change?'
                            ),
                        { title: t('Physical lever'), kind: 'warning' }
                    )) ||
                    !mounted.current
                )
                    return
                if (mode === 'trial') trialLever.current = index
                else trialLever.current = null
                await controllerApi.curve({
                    mode,
                    lever: index,
                    revision: revision!,
                    base: profile.base,
                    strength: profile.strength,
                    damping: profile.damping,
                    points: wire
                })
                if (mode === 'trial' && !mounted.current) await stop(index)
            }
            if (mounted.current) await controller.reload()
        } catch {
            setError(true)
        } finally {
            working(false)
        }
    }
    const interrupt = useEffectEvent((event: KeyboardEvent) => {
        if (
            !active ||
            event.repeat ||
            !(event.code === 'Escape' || event.code === 'Space')
        )
            return
        event.preventDefault()
        event.stopPropagation()
        void run('stop')
    })
    useEffect(() => {
        const handler = (event: KeyboardEvent) => interrupt(event)
        window.addEventListener('keydown', handler, true)
        return () => window.removeEventListener('keydown', handler, true)
    }, [])
    return (
        <section className="grid gap-3 border-t pt-4">
            <h3>{t('Physical lever')}</h3>
            {active && (
                <p>
                    {t(
                        'The desk keeps its last applied curve. Changes in this window only affect the preview.'
                    )}
                </p>
            )}
            <p role="status" className="text-sm">
                {t(
                    !available
                        ? 'Preview only · connect a desk with firmware 3.3'
                        : trial
                          ? 'Test active · max 5 s'
                          : active
                            ? 'Custom curve active on this lever'
                            : 'Factory tuning active'
                )}
            </p>
            {available && !ready && !trial && (
                <p className="text-xs text-muted-foreground">
                    {t(
                        !valid
                            ? 'Correct the graph before testing.'
                            : lever?.feel !== profile.base
                              ? 'First select the matching factory profile and calibrate the lever.'
                              : !healthy
                                ? 'Close the game, disable gamepad mode and check the drive.'
                                : 'Move the lever to neutral, OFF or released.'
                    )}
                </p>
            )}
            <div className="flex flex-wrap gap-2">
                <Button
                    variant="outline"
                    size="sm"
                    disabled={!ready || busy || active}
                    onClick={() => run('trial')}
                >
                    {t('Test 5 s · 25%')}
                </Button>
                <Button
                    size="sm"
                    disabled={!ready || busy}
                    onClick={() => run('apply')}
                >
                    {t('Apply for session')}
                </Button>
            </div>
            <Button
                className={active ? 'curve-stop' : ''}
                variant={active ? 'destructive' : 'outline'}
                disabled={busy || !available || !active}
                onClick={() => run('stop')}
            >
                {t('Stop and restore preset')} {active ? '· Esc' : ''}
            </Button>
            {error && (
                <p role="alert" className="text-destructive">
                    {t('Write rejected. Check drive and connection.')}
                </p>
            )}
        </section>
    )
}
