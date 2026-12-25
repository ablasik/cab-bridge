import { useCallback, useEffect, useRef, useState } from 'react'
import { listen } from '@tauri-apps/api/event'
import {
    ArrowDownIcon,
    ArrowUpIcon,
    PauseIcon,
    PlayIcon,
    Trash2Icon
} from 'lucide-react'
import { Button } from '@/components/ui/button'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { cn } from '@/lib/utils'
import type { SerialRawPayload } from '@/types/events'
import { useT } from '@/lib/i18n'

interface LogEntry {
    id: number
    direction: 'in' | 'out'
    message: string
    isError: boolean
    time: number
}

function formatTime(ts: number): string {
    const d = new Date(ts)
    const h = d.getHours().toString().padStart(2, '0')
    const m = d.getMinutes().toString().padStart(2, '0')
    const s = d.getSeconds().toString().padStart(2, '0')
    const ms = d.getMilliseconds().toString().padStart(3, '0')
    return `${h}:${m}:${s}.${ms}`
}

type Filter = 'all' | 'rx' | 'tx'

const MAX_ENTRIES = 400
const DEFAULT_HEIGHT_REM = 13
const MIN_HEIGHT_REM = 5

let entryIdCounter = 0

export function CommDrawer() {
    const t = useT()
    const { commDrawerOpen } = useBridgeStore()
    const [entries, setEntries] = useState<LogEntry[]>([])
    const [filter, setFilter] = useState<Filter>('all')
    const [paused, setPaused] = useState(false)
    const pausedRef = useRef(false)
    const [height, setHeight] = useState(DEFAULT_HEIGHT_REM)
    const pausedBuffer = useRef<LogEntry[]>([])
    const scrollRef = useRef<HTMLDivElement>(null)
    const isDragging = useRef(false)
    const startY = useRef(0)
    const startHeight = useRef(0)

    // Keep ref in sync for stable listener callback
    useEffect(() => {
        pausedRef.current = paused
    }, [paused])

    // Subscribe to serial-raw events (stable — no dep on paused)
    useEffect(() => {
        let cancelled = false

        const setup = async () => {
            const unlisten = await listen<SerialRawPayload>(
                'serial-raw',
                (e) => {
                    if (cancelled) return
                    const entry: LogEntry = {
                        id: entryIdCounter++,
                        direction: e.payload.direction as 'in' | 'out',
                        message: e.payload.message,
                        isError:
                            e.payload.message.includes('[PARSE ERR]') ||
                            e.payload.message.includes('[CHECKSUM ERR]'),
                        time: Date.now()
                    }

                    if (pausedRef.current) {
                        pausedBuffer.current.push(entry)
                        if (pausedBuffer.current.length > MAX_ENTRIES)
                            pausedBuffer.current.shift()
                    } else {
                        setEntries((prev) => {
                            const next = [...prev, entry]
                            return next.length > MAX_ENTRIES
                                ? next.slice(-MAX_ENTRIES)
                                : next
                        })
                    }
                }
            )
            if (cancelled) unlisten()
            else return unlisten
        }

        const promise = setup()
        return () => {
            cancelled = true
            promise.then((unlisten) => unlisten?.())
        }
    }, [])

    // Auto-scroll to bottom
    useEffect(() => {
        if (!paused && scrollRef.current) {
            scrollRef.current.scrollTop = scrollRef.current.scrollHeight
        }
    }, [entries, paused])

    const handleResume = useCallback(() => {
        setPaused(false)
        if (pausedBuffer.current.length > 0) {
            setEntries((prev) => {
                const next = [...prev, ...pausedBuffer.current]
                pausedBuffer.current = []
                return next.length > MAX_ENTRIES
                    ? next.slice(-MAX_ENTRIES)
                    : next
            })
        }
    }, [])

    const handleClear = useCallback(() => {
        setEntries([])
        pausedBuffer.current = []
    }, [])

    // Drag-to-resize
    const onDragStart = useCallback(
        (e: React.MouseEvent) => {
            isDragging.current = true
            startY.current = e.clientY
            startHeight.current = height
            document.body.style.cursor = 'row-resize'
            document.body.style.userSelect = 'none'

            const onMove = (ev: MouseEvent) => {
                if (!isDragging.current) return
                const deltaRem = (startY.current - ev.clientY) / 16
                const maxHeight = (window.innerHeight * 0.7) / 16
                const newHeight = Math.max(
                    MIN_HEIGHT_REM,
                    Math.min(maxHeight, startHeight.current + deltaRem)
                )
                setHeight(newHeight)
            }

            const onUp = () => {
                isDragging.current = false
                document.body.style.cursor = ''
                document.body.style.userSelect = ''
                window.removeEventListener('mousemove', onMove)
                window.removeEventListener('mouseup', onUp)
            }

            window.addEventListener('mousemove', onMove)
            window.addEventListener('mouseup', onUp)
        },
        [height]
    )

    const handleDoubleClick = useCallback(() => {
        setHeight(DEFAULT_HEIGHT_REM)
    }, [])

    if (!commDrawerOpen) return null

    const filtered =
        filter === 'all'
            ? entries
            : entries.filter((e) =>
                  filter === 'rx' ? e.direction === 'in' : e.direction === 'out'
              )

    const rxCount = entries.filter((e) => e.direction === 'in').length
    const txCount = entries.filter((e) => e.direction === 'out').length

    return (
        <div
            className="flex shrink-0 flex-col border-t bg-sidebar"
            style={{ height: `${height}rem` }}
        >
            {/* Drag handle */}
            <div
                role="separator"
                aria-orientation="horizontal"
                aria-label={t('Resize serial log panel')}
                aria-valuenow={Math.round(height)}
                aria-valuemin={MIN_HEIGHT_REM}
                tabIndex={0}
                className="flex h-1.5 cursor-row-resize items-center justify-center hover:bg-muted/50 focus-visible:bg-muted/50 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
                onMouseDown={onDragStart}
                onDoubleClick={handleDoubleClick}
                onKeyDown={(e) => {
                    const maxHeight = (window.innerHeight * 0.7) / 16
                    const step = 1
                    switch (e.key) {
                        case 'ArrowUp':
                        case 'ArrowRight':
                            e.preventDefault()
                            setHeight((h) => Math.min(maxHeight, h + step))
                            break
                        case 'ArrowDown':
                        case 'ArrowLeft':
                            e.preventDefault()
                            setHeight((h) => Math.max(MIN_HEIGHT_REM, h - step))
                            break
                        case 'Home':
                            e.preventDefault()
                            setHeight(MIN_HEIGHT_REM)
                            break
                        case 'End':
                            e.preventDefault()
                            setHeight(maxHeight)
                            break
                    }
                }}
            >
                <div className="h-0.5 w-8 rounded-full bg-border" />
            </div>

            {/* Header row */}
            <div className="flex h-7 shrink-0 items-center gap-2 border-b border-border px-3">
                {/* Filter buttons */}
                <div className="flex items-center gap-0.5">
                    {(['all', 'rx', 'tx'] as const).map((f) => (
                        <button
                            key={f}
                            onClick={() => setFilter(f)}
                            className={cn(
                                'rounded px-1.5 py-0.5 font-caption font-medium uppercase transition-colors cursor-pointer focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring',
                                filter === f
                                    ? 'bg-primary/10 text-primary'
                                    : 'text-muted-foreground hover:text-foreground'
                            )}
                        >
                            {f === 'all' ? t('all') : f}
                        </button>
                    ))}
                </div>

                <span className="font-caption text-muted-foreground">
                    RX:{rxCount} TX:{txCount}
                </span>

                <div className="flex-1" />

                {paused && (
                    <span className="font-caption font-medium text-warning">
                        {t('Paused')}
                    </span>
                )}

                <Button
                    variant="ghost"
                    size="icon"
                    className="size-6"
                    onClick={() => (paused ? handleResume() : setPaused(true))}
                    aria-label={t(
                        paused ? 'Resume serial log' : 'Pause serial log'
                    )}
                >
                    {paused ? (
                        <PlayIcon className="size-3" />
                    ) : (
                        <PauseIcon className="size-3" />
                    )}
                </Button>

                <Button
                    variant="ghost"
                    size="icon"
                    className="size-6"
                    onClick={handleClear}
                    aria-label={t('Clear serial log')}
                >
                    <Trash2Icon className="size-3" />
                </Button>
            </div>

            {/* Log body */}
            <div
                ref={scrollRef}
                className="flex-1 overflow-auto px-3 py-1 font-mono text-xs leading-relaxed"
            >
                {filtered.length === 0 ? (
                    <div className="flex h-full items-center justify-center text-muted-foreground">
                        {t('No serial data')}
                    </div>
                ) : (
                    filtered.map((entry) => (
                        <div
                            key={entry.id}
                            className={cn(
                                'flex gap-2',
                                entry.isError && 'text-destructive'
                            )}
                        >
                            <span className="shrink-0 font-data text-muted-foreground">
                                {formatTime(entry.time)}
                            </span>
                            <span className="shrink-0 text-muted-foreground">
                                {entry.direction === 'in' ? (
                                    <ArrowDownIcon className="inline size-3" />
                                ) : (
                                    <ArrowUpIcon className="inline size-3" />
                                )}
                            </span>
                            <span className="break-all">{entry.message}</span>
                        </div>
                    ))
                )}
            </div>
        </div>
    )
}
