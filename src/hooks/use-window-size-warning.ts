import { useEffect, useRef } from 'react'
import { toast } from 'sonner'
import { t } from '@/lib/i18n'

const MIN_WIDTH = 1024
const MIN_HEIGHT = 600

export function useWindowSizeWarning() {
    const shownRef = useRef(false)

    useEffect(() => {
        const check = () => {
            if (
                !shownRef.current &&
                (window.innerWidth < MIN_WIDTH ||
                    window.innerHeight < MIN_HEIGHT)
            ) {
                shownRef.current = true
                toast.warning(
                    t('Window is smaller than {size}. Some UI may not fit.', {
                        size: `${MIN_WIDTH}×${MIN_HEIGHT}`
                    }),
                    { duration: 5000 }
                )
            }
            if (
                window.innerWidth >= MIN_WIDTH &&
                window.innerHeight >= MIN_HEIGHT
            ) {
                shownRef.current = false
            }
        }

        check()
        window.addEventListener('resize', check)
        return () => window.removeEventListener('resize', check)
    }, [])
}
