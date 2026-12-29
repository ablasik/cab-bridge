import { useEffect, useMemo, useRef, useState } from 'react'
import {
    ArrowLeft,
    Download,
    Plus,
    Save,
    Trash2,
    Undo2,
    Upload
} from 'lucide-react'
import { ask } from '@tauri-apps/plugin-dialog'
import { invoke } from '@tauri-apps/api/core'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { useLanguage, useT } from '@/lib/i18n'
import { curves } from '@/lib/twin'
import {
    binding,
    compile,
    extraRest,
    end,
    forceAt,
    fromPreset,
    libraryKey,
    librarySchema,
    profileSchema,
    protectedRange,
    type Direction,
    type Library,
    type Profile
} from '@/lib/haptics'
import header from '../../../src-firmware/firmware/feels.h?raw'
import { useTwin } from '@/features/twin/twin-page'
import { useDemo } from '@/features/twin/demo'
import { Graph, clamp, locked, movePoint } from './graph'
import { imported, load, remove, upsert } from './library'
import { Simulator } from './simulator'
import { Device } from './device'
import './haptics.css'

const presets = curves(header)
const empty: Library = { profiles: [], bindings: {} }
function numeric(value: number) {
    return (value / 100).toFixed(2)
}
function Field({
    label,
    value,
    min,
    max,
    set,
    disabled
}: {
    label: string
    value: number
    min: number
    max: number
    set: (v: number) => void
    disabled?: boolean
}) {
    // Commit on blur so a minus sign or decimal separator can be typed first.
    return (
        <label className="grid gap-1">
            {label}
            <Input
                key={value}
                type="number"
                step=".01"
                min={min / 100}
                max={max / 100}
                defaultValue={numeric(value)}
                disabled={disabled}
                onKeyDown={(e) => {
                    if (e.key === 'Enter') e.currentTarget.blur()
                }}
                onBlur={(e) => {
                    const el = e.currentTarget
                    const n = el.valueAsNumber
                    if (Number.isFinite(n))
                        set(clamp(Math.round(n * 100), min, max))
                    el.value = numeric(value)
                }}
            />
        </label>
    )
}
export function HapticEditor() {
    const {
        curveStart: start,
        activeProfile,
        guardPage,
        setPage
    } = useBridgeStore()
    const demo = useDemo()
    const twin = useTwin(),
        t = useT(),
        lang = useLanguage(),
        side = start.side
    const lever = twin.tools.config?.levers[twin.indices[side]]
    const vehicle = activeProfile?.name ?? ''
    const link = binding(vehicle, side)
    const [library, setLibrary] = useState(load)
    const list = library ?? empty
    const [initial] = useState<Profile>(() => {
        const assigned = list.profiles.find(
            (p) => p.name === list.bindings[link]
        )
        if (assigned) return assigned
        const seed = presets[start.feel - 1] ?? presets[side ? 9 : 0]
        return {
            ...fromPreset(seed, seed[lang]),
            strength: start.strength,
            damping: start.damping
        }
    })
    const [saved, remember] = useState(initial)
    const [p, set] = useState(initial)
    const [selected, select] = useState(() =>
            Math.max(
                0,
                initial.points.findIndex((pt) => pt.x > 400)
            )
        ),
        [direction, choose] = useState<Direction>('away'),
        [both, linkDirections] = useState(true)
    const [compare, reference] = useState('base')
    const [x, seek] = useState(16),
        [running, play] = useState(false)
    const file = useRef<HTMLInputElement>(null)
    const [undo, setUndo] = useState<Profile[]>([]),
        last = useRef(-Infinity)
    const preset = presets[p.base - 1]
    const guard = useMemo(() => protectedRange(preset, lever), [preset, lever])
    const result = useMemo(() => compile(p, guard), [p, guard])
    const original =
        compare === 'base'
            ? fromPreset(preset, 'Base')
            : compare.startsWith('factory:')
              ? fromPreset(presets[Number(compare.slice(8)) - 1], 'Base')
              : list.profiles.find((a) => 'user:' + a.name === compare)
    const overlay =
        original &&
        compile(
            original,
            protectedRange(presets[original.base - 1], lever)
        ).points.map((k) => ({
            ...k,
            away: (k.away * original.strength) / 100,
            back: (k.back * original.strength) / 100
        }))
    const i = clamp(selected, 0, p.points.length - 1)
    const point = p.points[i],
        fixed = locked(point.x, guard)
    const dirty = JSON.stringify(saved) !== JSON.stringify(p)
    const valid = profileSchema.safeParse(p).success && !result.error
    const warning = extraRest(result.points, preset, guard)
    const stored = list.profiles.some(
        (a) => a.name === p.name && JSON.stringify(a) === JSON.stringify(p)
    )
    const linked = list.bindings[link] === p.name
    function change(next: Profile) {
        if (next === p) return
        const now = performance.now()
        if (now - last.current > 300 || !undo.length)
            setUndo([...undo.slice(-49), p])
        last.current = now
        play(false)
        set(next)
    }
    function revert() {
        const previous = undo[undo.length - 1]
        setUndo(undo.slice(0, -1))
        if (previous) {
            play(false)
            set(previous)
            last.current = -Infinity
            select(1)
        }
    }
    function publish(next: Library) {
        try {
            if (!library || !librarySchema.safeParse(next).success)
                throw Error()
            localStorage.setItem(libraryKey, JSON.stringify(next))
            setLibrary(next)
            return true
        } catch {
            toast.error(t('Cannot save the local library. Export your work.'))
            return false
        }
    }
    async function save() {
        if (!valid) {
            toast.error(t('Correct the graph before testing.'))
            return
        }
        const clean = profileSchema.parse(p)
        if (
            list.profiles.some(
                (a) =>
                    a.name === clean.name &&
                    JSON.stringify(a) !== JSON.stringify(clean)
            ) &&
            !(await ask(t('Replace this saved curve?'), { kind: 'warning' }))
        )
            return
        try {
            if (publish(upsert(list, clean))) {
                set(clean)
                remember(clean)
                toast.success(t('Saved locally'))
            }
        } catch {
            toast.error(t('Cannot save the local library. Export your work.'))
        }
    }
    async function mayLeave() {
        return (
            !dirty ||
            (await ask(t('Discard unsaved curve changes?'), {
                kind: 'warning'
            }))
        )
    }
    const actions = useRef({ mayLeave, save, revert })
    useEffect(() => {
        actions.current = { mayLeave, save, revert }
    })
    useEffect(() => {
        guardPage(() => actions.current.mayLeave())
        function keys(e: KeyboardEvent) {
            if (!(e.ctrlKey || e.metaKey)) return
            if (e.key.toLowerCase() === 's') {
                e.preventDefault()
                void actions.current.save()
            }
            if (
                e.key.toLowerCase() === 'z' &&
                !(e.target instanceof HTMLInputElement)
            ) {
                e.preventDefault()
                actions.current.revert()
            }
        }
        window.addEventListener('keydown', keys)
        return () => {
            guardPage(null)
            window.removeEventListener('keydown', keys)
        }
    }, [guardPage])
    async function open(next: Profile, local = true) {
        if (!(await mayLeave())) return
        set(next)
        remember(local ? next : { ...next, name: '' })
        play(false)
        select(
            Math.max(
                0,
                next.points.findIndex((pt) => pt.x > 400)
            )
        )
        reference('base')
        setUndo([])
        last.current = -Infinity
    }
    async function importFile(f?: File) {
        if (!f) return
        try {
            if (f.size > 32768) throw Error()
            const doc = imported(await f.text())
            const table = compile(
                doc,
                protectedRange(presets[doc.base - 1], lever)
            )
            if (table.error) {
                toast.error(t(table.error))
                return
            }
            await open(doc, false)
        } catch {
            toast.error(t('Invalid curve file'))
        }
    }
    async function exportFile() {
        try {
            if (
                await invoke<boolean>('export_curve', {
                    json: JSON.stringify(profileSchema.parse(p), null, 2)
                })
            )
                toast.success(t('Curve exported'))
        } catch {
            toast.error(t('Export failed'))
        }
    }
    function addPoint() {
        const a = Math.round(x * 100)
        if (locked(a, guard) || p.points.some((pt) => pt.x === a)) {
            toast.error(t('Choose a free angle outside the protected segment.'))
            return
        }
        const point = {
            x: a,
            away: Math.round(forceAt(p.points, a, 'away')),
            back: Math.round(forceAt(p.points, a, 'back'))
        }
        const next = [...p.points, point].sort((a, b) => a.x - b.x)
        change({ ...p, points: next })
        select(next.indexOf(point))
    }
    function shift(key: 'x' | Direction, value: number) {
        change(
            movePoint(
                p,
                i,
                key === 'x' ? direction : key,
                key !== 'x' && both,
                guard,
                key === 'x' ? value : point.x,
                key === 'x' ? point[direction] : value
            )
        )
    }
    function detent(
        index: number,
        key: 'x' | 'width' | 'force',
        value: number
    ) {
        const rows = p.detents.slice()
        const d = { ...rows[index], [key]: value }
        d.x = clamp(
            d.x,
            Math.ceil(-end + d.width / 2),
            Math.floor(end - d.width / 2)
        )
        rows[index] = d
        change({ ...p, detents: rows })
    }
    function bind() {
        const bindings = { ...list.bindings }
        if (linked) delete bindings[link]
        else bindings[link] = p.name
        publish({ ...list, bindings })
    }
    const knownName = list.profiles.find((a) => a.name === saved.name)?.name
    return (
        <div className="haptic-editor">
            <header>
                <Button variant="ghost" onClick={() => setPage(start.origin)}>
                    <ArrowLeft />
                    {t('Back')}
                </Button>
                <div className="mr-auto min-w-0">
                    <h1>{t('Haptics editor')}</h1>
                    <p className="truncate">
                        {t(side ? 'Right lever' : 'Left lever')} ·{' '}
                        {activeProfile?.locomotive || t('No vehicle')}{' '}
                        {dirty ? ' · ' + t('Unsaved changes') : ''}
                    </p>
                </div>
                <Button
                    variant="outline"
                    disabled={!undo.length}
                    onClick={revert}
                >
                    <Undo2 />
                    {t('Undo')}
                </Button>
                <Button variant="outline" onClick={() => file.current?.click()}>
                    <Upload />
                    {t('Import')}
                </Button>
                <input
                    hidden
                    ref={file}
                    type="file"
                    accept=".json,application/json"
                    onChange={(e) => {
                        void importFile(e.target.files?.[0])
                        e.target.value = ''
                    }}
                />
                <Button
                    variant="outline"
                    disabled={!valid}
                    onClick={exportFile}
                >
                    <Download />
                    {t('Export')}
                </Button>
                <Button disabled={!valid || !library} onClick={save}>
                    <Save />
                    {t('Save locally')}
                </Button>
            </header>
            <main>
                <section className="curve-sheet">
                    <div className="grid grid-cols-2 gap-4">
                        <label>
                            {t('Curve name')}
                            <Input
                                className="mt-1"
                                maxLength={64}
                                value={p.name}
                                onChange={(e) =>
                                    change({ ...p, name: e.target.value })
                                }
                            />
                        </label>
                        <label>
                            {t('Library')}
                            <select
                                value=""
                                onChange={(e) => {
                                    const id = e.target.value
                                    const base = presets[Number(id) - 1]
                                    if (base)
                                        void open(fromPreset(base, base[lang]))
                                    else {
                                        const doc = list.profiles.find(
                                            (d) => 'user:' + d.name === id
                                        )
                                        if (doc) void open(doc)
                                    }
                                }}
                            >
                                <option value="" disabled>
                                    {t('Load curve…')}
                                </option>
                                <optgroup label={t('My curves')}>
                                    {list.profiles.map((a) => (
                                        <option
                                            key={a.name}
                                            value={'user:' + a.name}
                                        >
                                            {a.name}
                                        </option>
                                    ))}
                                </optgroup>
                                <optgroup label={t('Factory profiles')}>
                                    {presets.map((a) => (
                                        <option key={a.id} value={a.id}>
                                            {a[lang]}
                                        </option>
                                    ))}
                                </optgroup>
                            </select>
                        </label>
                    </div>
                    <div className="flex flex-wrap items-center gap-2">
                        <span className="mr-auto text-sm font-medium">
                            {preset[lang]}
                        </span>
                        <Button
                            size="sm"
                            variant="outline"
                            disabled={
                                dirty || !vehicle || !stored || demo.enabled
                            }
                            onClick={bind}
                        >
                            {t(linked ? 'Unlink vehicle' : 'Assign to vehicle')}
                        </Button>
                        <Button
                            size="sm"
                            variant="ghost"
                            title={t('Delete')}
                            aria-label={t('Delete')}
                            disabled={dirty || !knownName}
                            onClick={async () => {
                                if (
                                    knownName &&
                                    (await ask(
                                        t(
                                            'Delete this curve and its vehicle links?'
                                        ),
                                        { kind: 'warning' }
                                    ))
                                )
                                    publish(remove(list, knownName))
                            }}
                        >
                            <Trash2 />
                        </Button>
                    </div>
                    {!library && (
                        <p role="alert">
                            {t(
                                'Cannot save the local library. Export your work.'
                            )}
                        </p>
                    )}
                    {list.bindings[link] && (
                        <p>
                            {t('Assigned to this vehicle') +
                                ' · ' +
                                list.bindings[link]}
                        </p>
                    )}
                    <p>
                        {t(
                            'Assignments load a preview only. Activation always requires confirmation.'
                        )}
                    </p>
                    <div className="curve-paper">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <h3>{t('Grip force')}</h3>
                            <div className="flex gap-1">
                                {(['away', 'back'] as const).map((d) => (
                                    <Button
                                        size="sm"
                                        variant={
                                            direction === d
                                                ? 'default'
                                                : 'ghost'
                                        }
                                        key={d}
                                        aria-pressed={direction === d}
                                        onClick={() => choose(d)}
                                    >
                                        {t(
                                            d === 'away'
                                                ? 'Away from driver'
                                                : 'Towards driver'
                                        )}
                                    </Button>
                                ))}
                            </div>
                        </div>
                        <Graph
                            profile={p}
                            points={result.points}
                            guard={guard}
                            direction={direction}
                            selected={i}
                            select={select}
                            change={change}
                            cursor={x}
                            seek={(v) => {
                                play(false)
                                seek(v)
                            }}
                            compare={overlay}
                            both={both}
                        />
                        <div className="flex items-center justify-between gap-3">
                            <label className="flex items-center gap-2">
                                <input
                                    type="checkbox"
                                    checked={both}
                                    onChange={(e) =>
                                        linkDirections(e.target.checked)
                                    }
                                />
                                {t('Edit both directions')}
                            </label>
                            <select
                                aria-label={t('Compare')}
                                className="max-w-[48%]"
                                value={compare}
                                onChange={(e) => reference(e.target.value)}
                            >
                                <option value="">{t('No comparison')}</option>
                                <option value="base">
                                    {t('Compare')} · S{p.base}
                                </option>
                                {presets
                                    .filter((a) => a.id !== p.base)
                                    .map((a) => (
                                        <option
                                            value={'factory:' + a.id}
                                            key={a.id}
                                        >
                                            {t('Compare')} · {a[lang]}
                                        </option>
                                    ))}
                                {list.profiles.map((a) => (
                                    <option
                                        value={'user:' + a.name}
                                        key={a.name}
                                    >
                                        {t('Compare')} · {a.name}
                                    </option>
                                ))}
                            </select>
                        </div>
                        <p>
                            {t(
                                'Drag a point or select an angle on the chart. The amber band protects the resting position.'
                            )}
                        </p>
                    </div>
                    {warning && (
                        <p className="font-medium text-warning">
                            {t(
                                'New detent in the power range. Check the release simulation before activation.'
                            )}
                        </p>
                    )}
                    <p>
                        {t(
                            'Points show the base curve. Solid lines include strength, spring, friction and detents. The red area protects emergency braking.'
                        )}
                    </p>
                    {result.error && (
                        <p role="alert" className="curve-alert">
                            {t(result.error)}
                        </p>
                    )}
                    <div className="flex items-center gap-2">
                        <h3 className="mr-auto">
                            {t('Point')} {i + 1} / {p.points.length}
                        </h3>
                        <Button
                            size="sm"
                            variant="outline"
                            disabled={p.points.length >= 80}
                            onClick={addPoint}
                        >
                            <Plus />
                            {t('Insert point')}
                        </Button>
                        <Button
                            size="sm"
                            variant="outline"
                            disabled={fixed || !i || i === p.points.length - 1}
                            onClick={() => {
                                change({
                                    ...p,
                                    points: p.points.filter((_, j) => j !== i)
                                })
                                select(i - 1)
                            }}
                        >
                            {t('Remove point')}
                        </Button>
                    </div>
                    <div className="grid grid-cols-3 gap-3">
                        <Field
                            label={t('Angle') + ' (°)'}
                            value={point.x}
                            min={(p.points[i - 1]?.x ?? -end) + 1}
                            max={(p.points[i + 1]?.x ?? end) - 1}
                            disabled={fixed || !i || i === p.points.length - 1}
                            set={(v) => shift('x', v)}
                        />
                        <Field
                            label={t('Away from driver') + ' (N)'}
                            value={point.away}
                            min={-600}
                            max={600}
                            disabled={fixed}
                            set={(v) => shift('away', v)}
                        />
                        <Field
                            label={t('Towards driver') + ' (N)'}
                            value={point.back}
                            min={-600}
                            max={600}
                            disabled={fixed}
                            set={(v) => shift('back', v)}
                        />
                    </div>
                    <div className="flex items-center justify-between gap-2">
                        <h3>
                            {t('Detents')} · {p.detents.length}/8
                        </h3>
                        <Button
                            variant="outline"
                            size="sm"
                            disabled={p.detents.length >= 8}
                            onClick={() =>
                                change({
                                    ...p,
                                    detents: [
                                        ...p.detents,
                                        {
                                            x: clamp(
                                                Math.round(x * 100),
                                                -4044,
                                                4044
                                            ),
                                            width: 800,
                                            force: 100
                                        }
                                    ]
                                })
                            }
                        >
                            <Plus />
                            {t('Add detent')}
                        </Button>
                    </div>
                    {p.detents.map((d, index) => (
                        <div className="detent" key={index}>
                            <Field
                                label={t('Centre') + ' (°)'}
                                value={d.x}
                                min={-end + d.width / 2}
                                max={end - d.width / 2}
                                set={(v) => detent(index, 'x', v)}
                            />
                            <Field
                                label={t('Width') + ' (°)'}
                                value={d.width}
                                min={100}
                                max={3000}
                                set={(v) => detent(index, 'width', v)}
                            />
                            <Field
                                label={t('Resistance') + ' (N)'}
                                value={d.force}
                                min={1}
                                max={400}
                                set={(v) => detent(index, 'force', v)}
                            />
                            <Button
                                size="icon"
                                variant="ghost"
                                aria-label={t('Remove detent')}
                                onClick={() =>
                                    change({
                                        ...p,
                                        detents: p.detents.filter(
                                            (_, j) => index !== j
                                        )
                                    })
                                }
                            >
                                <Trash2 />
                            </Button>
                        </div>
                    ))}
                </section>
                <aside>
                    <Simulator
                        profile={p}
                        points={result.points}
                        side={side}
                        x={x}
                        seek={seek}
                        valid={valid}
                        running={running}
                        play={play}
                    />
                    <div className="grid gap-3">
                        {(
                            [
                                ['strength', 'Force scale', 25, 100],
                                ['damping', 'Extra damping', 0, 100],
                                ['spring', 'Return spring', 0, 10],
                                ['friction', 'Friction', 0, 120]
                            ] as const
                        ).map(([key, title, min, max]) => (
                            <label key={key}>
                                <span className="flex justify-between">
                                    <span>{t(title)}</span>
                                    <b>
                                        {key === 'spring'
                                            ? numeric(p[key]) + ' N/°'
                                            : key === 'friction'
                                              ? numeric(p[key]) + ' N'
                                              : p[key] + '%'}
                                    </b>
                                </span>
                                <input
                                    aria-label={t(title)}
                                    type="range"
                                    min={min}
                                    max={max}
                                    value={p[key]}
                                    onChange={(e) =>
                                        change({ ...p, [key]: +e.target.value })
                                    }
                                />
                            </label>
                        ))}
                    </div>
                    <Device
                        warning={warning}
                        profile={p}
                        wire={result.wire}
                        side={side}
                        twin={twin}
                        valid={valid}
                    />
                </aside>
            </main>
        </div>
    )
}
