import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import type { DrivingStateConfig } from '@/types/profile'
import type { ProfileEditorState } from '../hooks/use-profile-editor'
import { useT, type TextKey } from '@/lib/i18n'

const FIELDS: {
    key: keyof Omit<DrivingStateConfig, 'energyFlow'>
    label: TextKey
    unit: string
}[] = [
    {
        key: 'pipePressureThreshold',
        label: 'Pipe Pressure Threshold',
        unit: 'bar'
    },
    {
        key: 'cylinderPressureThreshold',
        label: 'Cylinder Pressure Threshold',
        unit: 'bar'
    },
    {
        key: 'edMotorCurrentThreshold',
        label: 'ED Motor Current Threshold',
        unit: 'A'
    },
    {
        key: 'edSpeedThreshold',
        label: 'ED Speed Threshold',
        unit: 'km/h'
    },
    {
        key: 'emergencyBrakeNorm',
        label: 'Emergency Brake Norm',
        unit: ''
    },
    {
        key: 'tractionThrottleNorm',
        label: 'Traction Throttle Norm',
        unit: ''
    },
    {
        key: 'tractionMotorThreshold',
        label: 'Traction Motor Threshold',
        unit: 'A'
    }
]

export function DrivingStateTab({ editor }: { editor: ProfileEditorState }) {
    const t = useT()
    if (!editor.draft) return null
    const ds = editor.draft.drivingState

    const updateField = (
        key: keyof Omit<DrivingStateConfig, 'energyFlow'>,
        value: number
    ) => {
        editor.updateDraft((d) => ({
            ...d,
            drivingState: { ...d.drivingState, [key]: value }
        }))
    }

    return (
        <div className="grid max-w-lg gap-4">
            {FIELDS.map(({ key, label, unit }) => (
                <div key={key} className="grid gap-1.5">
                    <Label htmlFor={key} className="text-xs">
                        {t(label)}
                    </Label>
                    <div className="flex items-center gap-2">
                        <Input
                            id={key}
                            type="number"
                            step="any"
                            value={ds[key]}
                            onChange={(e) =>
                                updateField(key, Number(e.target.value))
                            }
                            className="h-8 w-32 text-sm"
                        />
                        {unit && (
                            <span className="font-caption text-muted-foreground">
                                {unit}
                            </span>
                        )}
                    </div>
                </div>
            ))}
        </div>
    )
}
