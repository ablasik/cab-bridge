import { inline } from './markdown'

/** A paragraph of the documents with its bold words, code and links. */
export function Text({
    children,
    chapter
}: {
    children: string
    chapter?: string
}) {
    return inline(children, chapter).map((part, i) =>
        typeof part === 'string' ? (
            part
        ) : part.kind === 'link' ? (
            <a key={i} href={part.href}>
                {part.text}
            </a>
        ) : part.kind === 'code' ? (
            <code key={i}>{part.text}</code>
        ) : (
            <strong key={i}>{part.text}</strong>
        )
    )
}
