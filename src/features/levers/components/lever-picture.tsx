import { PICTURES } from '@/assets/desk'
import { frameAt } from '@/lib/readout'
import { cn } from '@/lib/utils'

/** The lever of the desk in the position of the real one. All frames stay loaded, so it does not flicker. */
export function LeverPicture({
    raw,
    twoEnds
}: {
    raw: number
    twoEnds: boolean
}) {
    const frames = twoEnds ? PICTURES.brake : PICTURES.drive
    const shown = frameAt(raw, frames.length)

    return (
        <div aria-hidden className="absolute inset-0 [container-type:size]">
            <div className="absolute inset-0 m-auto size-[min(96cqw,96cqh,40rem)] [mask-image:radial-gradient(ellipse_50%_50%_at_50%_50%,black_78%,transparent)]">
                {frames.map((src, i) => (
                    <img
                        key={src}
                        src={src}
                        alt=""
                        draggable={false}
                        className={cn(
                            'absolute inset-0 size-full object-contain',
                            i !== shown && 'invisible',
                            raw < 0 && 'opacity-60 grayscale'
                        )}
                    />
                ))}
            </div>
        </div>
    )
}
