import {
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue
} from '@/components/ui/select'

export function Choose<T extends string>({
    label,
    value,
    options,
    onChange
}: {
    label: string
    value: T
    options: Record<T, string>
    onChange: (value: T) => void
}) {
    return (
        <Select value={value} onValueChange={(v) => onChange(v as T)}>
            <SelectTrigger aria-label={label} className="w-44">
                <SelectValue />
            </SelectTrigger>
            <SelectContent>
                {(Object.keys(options) as T[]).map((key) => (
                    <SelectItem key={key} value={key}>
                        {options[key]}
                    </SelectItem>
                ))}
            </SelectContent>
        </Select>
    )
}
