import { useState, type ComponentProps } from 'react'
import { Input } from './input'

/** A number field that keeps what is typed until it is a number: a lone "-" must not turn into 0. */
export function NumberInput({
    value,
    onChange,
    ...props
}: ComponentProps<typeof Input>) {
    const [text, setText] = useState<string | null>(null)
    return (
        <Input
            {...props}
            type="number"
            value={text ?? value}
            onChange={(e) => {
                setText(e.target.value)
                if (e.target.value !== '') onChange?.(e)
            }}
            onBlur={() => setText(null)}
        />
    )
}
