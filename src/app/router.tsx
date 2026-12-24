import { createBrowserRouter, RouterProvider } from 'react-router'
import AppErrorPage from '@/features/errors/app-error'

const router = createBrowserRouter([
    {
        path: '/',
        lazy: () => import('@/app/routes/layout'),
        ErrorBoundary: AppErrorPage
    },
    { path: '*', lazy: () => import('@/app/routes/not-found') }
])

export default function AppRouter() {
    return <RouterProvider router={router} />
}
