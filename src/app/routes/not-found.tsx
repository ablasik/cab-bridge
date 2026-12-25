import { Button } from '@/components/ui/button'
import {
    ErrorView,
    ErrorHeader,
    ErrorActions
} from '@/features/errors/error-base'
import { useNavigate } from 'react-router'
import { useT } from '@/lib/i18n'

export default function NotFoundErrorPage() {
    const t = useT()
    const navigate = useNavigate()
    return (
        <ErrorView>
            <ErrorHeader>{t('Page not found')}</ErrorHeader>
            <ErrorActions>
                <Button size="lg" onClick={() => navigate('/')}>
                    {t('Go home')}
                </Button>
            </ErrorActions>
        </ErrorView>
    )
}

// Necessary for react router to lazy load.
export const Component = NotFoundErrorPage
