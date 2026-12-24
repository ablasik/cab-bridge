import type {
    EditorSubTab,
    ProfileEditorState
} from '../hooks/use-profile-editor'
import { AxesTab } from './axes-tab'
import { ButtonsTab } from './buttons-tab'
import { ControllerTab } from './controller-tab'
import { DrivingStateTab } from './driving-state-tab'
import { GaugesTab } from './gauges-tab'
import { GeneralTab } from './general-tab'
import { GroupsTab } from './groups-tab'
import { LedsTab } from './leds-tab'
import { ScreenTab } from './screen-tab'
import { TabErrorBoundary } from './tab-error-boundary'

const SECTIONS: Record<
    EditorSubTab,
    React.ComponentType<{ editor: ProfileEditorState }>
> = {
    general: GeneralTab,
    controller: ControllerTab,
    axes: AxesTab,
    buttons: ButtonsTab,
    groups: GroupsTab,
    leds: LedsTab,
    gauges: GaugesTab,
    screen: ScreenTab,
    drivingState: DrivingStateTab
}

export function EditorForm({ editor }: { editor: ProfileEditorState }) {
    const Section = SECTIONS[editor.activeSubTab]

    return (
        <div className="min-h-0 flex-1 overflow-auto p-4">
            <TabErrorBoundary key={editor.activeSubTab}>
                <Section editor={editor} />
            </TabErrorBoundary>
        </div>
    )
}
