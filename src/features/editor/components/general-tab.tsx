import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import {
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue
} from '@/components/ui/select'
import type { ProfileEditorState } from '../hooks/use-profile-editor'
import { useT } from '@/lib/i18n'

const LOCOMOTIVE_PRESETS = [
    'EU07 / EP07',
    'EP08',
    'ČD 163',
    'ET22',
    'ET25 Dragon 2',
    'E186 Traxx',
    'BR 285 Traxx',
    'ED250 Pendolino',
    'EN57 / EN71',
    'EN76 / EN96 Elf',
    '36WEd Impuls 2'
]

export function GeneralTab({ editor }: { editor: ProfileEditorState }) {
    const t = useT()
    if (!editor.draft) return null
    const d = editor.draft

    const update = (field: string, value: string) => {
        editor.updateDraft((prev) => ({ ...prev, [field]: value }))
    }

    return (
        <div className="grid max-w-lg gap-4">
            <div className="grid gap-1.5">
                <Label htmlFor="name" className="text-xs">
                    {t('Name')}
                </Label>
                <Input
                    id="name"
                    value={d.name}
                    onChange={(e) => update('name', e.target.value)}
                    placeholder={t('e.g. EU07 Basic')}
                    className="h-8 text-sm"
                />
            </div>

            <div className="grid gap-1.5">
                <Label htmlFor="description" className="text-xs">
                    {t('Description')}
                </Label>
                <Input
                    id="description"
                    value={d.description}
                    onChange={(e) => update('description', e.target.value)}
                    placeholder={t('Brief description')}
                    className="h-8 text-sm"
                />
            </div>

            <div className="grid gap-1.5">
                <Label htmlFor="locomotive" className="text-xs">
                    {t('Locomotive')}
                </Label>
                <div className="flex gap-2">
                    <Input
                        id="locomotive"
                        value={d.locomotive}
                        onChange={(e) => update('locomotive', e.target.value)}
                        placeholder={t('e.g. EU07')}
                        className="h-8 flex-1 text-sm"
                    />
                    <Select
                        value=""
                        onValueChange={(v) => update('locomotive', v)}
                    >
                        <SelectTrigger className="h-8 w-32 text-xs">
                            <SelectValue placeholder={t('Presets')} />
                        </SelectTrigger>
                        <SelectContent>
                            {LOCOMOTIVE_PRESETS.map((p) => (
                                <SelectItem
                                    key={p}
                                    value={p}
                                    className="text-xs"
                                >
                                    {p}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                </div>
            </div>

            <div className="grid gap-1.5">
                <Label htmlFor="simulator" className="text-xs">
                    {t('Simulator')}
                </Label>
                <Select
                    value={d.simulator}
                    onValueChange={(v) => update('simulator', v)}
                >
                    <SelectTrigger className="h-8 w-40 text-xs">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        <SelectItem value="SimRail" className="text-xs">
                            SimRail
                        </SelectItem>
                        <SelectItem value="MaSzyna" className="text-xs">
                            MaSzyna
                        </SelectItem>
                    </SelectContent>
                </Select>
            </div>

            <div className="grid gap-1.5">
                <Label className="text-xs">{t('Version')}</Label>
                <span className="text-sm text-muted-foreground">
                    {d.version}
                </span>
            </div>
        </div>
    )
}
