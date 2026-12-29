import { useEffect } from 'react'
import { shortcuts } from '@/lib/navigation'
import { useBridgeStore } from './use-bridge-store'
import { useProfileDraft } from './use-profile-draft'

export function useKeyboardShortcuts() {
    const { page, setPage, commDrawerOpen, setCommDrawerOpen } =
        useBridgeStore()
    const { save } = useProfileDraft()

    useEffect(() => {
        const handler = (e: KeyboardEvent) => {
            if (page === 'haptics') return
            const mod = e.ctrlKey || e.metaKey
            // Keep established keyboard bindings independent of the navigation layout.
            const target = mod && shortcuts[Number(e.key) - 1]
            if (target) {
                e.preventDefault()
                setPage(target)
                return
            }

            // Ctrl+J — Toggle CommDrawer
            if (mod && e.key === 'j') {
                e.preventDefault()
                setCommDrawerOpen(!commDrawerOpen)
                return
            }

            // Ctrl+S: save the profile
            if (mod && e.key === 's') {
                e.preventDefault()
                if (page === 'editor')
                    window.dispatchEvent(new CustomEvent('editor:save'))
                else save()
                return
            }

            // Ctrl+N — New profile (profile editor only)
            if (mod && e.key === 'n') {
                e.preventDefault()
                if (page === 'editor') {
                    window.dispatchEvent(new CustomEvent('editor:new'))
                }
                return
            }

            // Escape — Close CommDrawer
            if (e.key === 'Escape' && commDrawerOpen) {
                setCommDrawerOpen(false)
                return
            }
        }

        window.addEventListener('keydown', handler)
        return () => window.removeEventListener('keydown', handler)
    }, [page, setPage, commDrawerOpen, setCommDrawerOpen, save])
}
