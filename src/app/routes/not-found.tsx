import { Button } from '@/components/ui/button'
import {
    ErrorView,
    ErrorHeader,
    ErrorDescription,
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
            <ErrorDescription>
                Sorry, we couldn&apos;t find the page you&apos;re looking for.
            </ErrorDescription>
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
