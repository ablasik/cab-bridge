import type { useController } from './use-controller'
import { DESK_LAYOUT, deskProblem, versionProblem } from '@/lib/controller'

// Share one snapshot with the 3D model and calibration controls. useController
// already tolerates missed polls. Ignore samples from an older revision.
export function controllerProblem(
    connected: boolean,
    { config, state, failed }: ReturnType<typeof useController>
) {
    if (!connected) return null
    if (failed) return 'unreachable'
    if (
        config?.layout === DESK_LAYOUT &&
        state &&
        state.revision === config.revision
    ) {
        const problem = deskProblem(state)
        if (problem) return problem
    }
    return config && versionProblem(config.version)
}
