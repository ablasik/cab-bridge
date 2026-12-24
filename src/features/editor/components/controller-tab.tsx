import { Label } from '@/components/ui/label'
import {
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue
} from '@/components/ui/select'
import type { ProfileEditorState } from '../hooks/use-profile-editor'
import { MAX_AXES, MAX_BUTTONS } from '@/types/controller'
import { useT } from '@/lib/i18n'

export function ControllerTab({ editor }: { editor: ProfileEditorState }) {
    const t = useT()
    if (!editor.draft) return null
    const d = editor.draft

    return (
        <div className="grid max-w-lg gap-4">
            <div className="grid gap-1.5">
                <Label className="text-xs">{t('Serial Baud Rate')}</Label>
                <Select
                    value="115200"
                    onValueChange={() => {
                        /* baud is fixed at 115200 for now */
                    }}
                >
                    <SelectTrigger className="h-8 w-40 text-xs">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        <SelectItem value="115200" className="text-xs">
                            115200
                        </SelectItem>
                    </SelectContent>
                </Select>
            </div>

            <div className="grid gap-1.5">
                <Label className="text-xs">{t('Analog Axes')}</Label>
                <span className="text-sm tabular-nums">
                    {d.axes.length}/{MAX_AXES}
                </span>
                <span className="font-caption text-muted-foreground">
                    {t('GPIO26-28. Add or remove axes in the Axes tab.')}
                </span>
            </div>

            <div className="grid gap-1.5">
                <Label className="text-xs">{t('Digital Buttons')}</Label>
                <span className="text-sm tabular-nums">
                    {d.buttons.length}/{MAX_BUTTONS}
                </span>
                <span className="font-caption text-muted-foreground">
                    {t('GPIO2-19. Add or remove buttons in the Buttons tab.')}
                </span>
            </div>

            <div className="grid gap-1.5">
                <Label className="text-xs">{t('LEDs')}</Label>
                <span className="text-sm tabular-nums">{d.leds.length}/16</span>
                <span className="font-caption text-muted-foreground">
                    {t('Managed in LEDs tab.')}
                </span>
            </div>

            <div className="grid gap-1.5">
                <Label className="text-xs">{t('Update Rate')}</Label>
                <span className="text-sm text-muted-foreground">125 Hz</span>
            </div>
        </div>
    )
}
