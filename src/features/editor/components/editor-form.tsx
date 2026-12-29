import type {
    EditorSubTab,
    ProfileEditorState
} from '../hooks/use-profile-editor'
import { AxesTab } from './axes-tab'
import { ButtonsTab } from './buttons-tab'
import { GaugesTab } from './gauges-tab'
import { GeneralTab } from './general-tab'
import { LedsTab } from './leds-tab'
import { ScreenTab } from './screen-tab'
import { TabErrorBoundary } from './tab-error-boundary'

const SECTIONS: Record<
    EditorSubTab,
    React.ComponentType<{ editor: ProfileEditorState }>
> = {
    general: GeneralTab,
    axes: AxesTab,
    buttons: ButtonsTab,
    leds: LedsTab,
    gauges: GaugesTab,
    screen: ScreenTab
}

export function EditorForm({ editor }: { editor: ProfileEditorState }) {
    const Section = SECTIONS[editor.activeSubTab]

    return (
        <div
            key={editor.selectedName + '/' + editor.activeSubTab}
            className="profile-form min-h-0 flex-1 overflow-auto p-5 xl:p-7"
        >
            <TabErrorBoundary key={editor.activeSubTab}>
                <Section editor={editor} />
            </TabErrorBoundary>
        </div>
    )
}
