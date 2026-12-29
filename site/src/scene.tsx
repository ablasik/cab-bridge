// JSX in this module describes Three objects, not DOM elements.
// Three objects are changed in place, that is how the scene moves.
/* oxlint-disable react/no-unknown-property, react/immutability */
import { Canvas, useLoader, useThree } from '@react-three/fiber'
import { Lightformer } from '@react-three/drei/core/Lightformer.js'
import { Environment } from '@react-three/drei/core/Environment.js'
import { OrbitControls } from '@react-three/drei/core/OrbitControls.js'
import type { ComponentRef } from 'react'
import { Suspense, useEffect, useMemo, useRef } from 'react'
import * as T from 'three'
import type { GLTF } from 'three/examples/jsm/loaders/GLTFLoader.js'
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js'

type Way = [number, number, number]
export type Show = {
    standing: Set<string>
    coming: Map<string, Way>
}
type Props = {
    /** `copies`: how many equal pieces a node holds, such as six feet. */
    show: (nodes: string[], copies: Map<string, number>) => Show
    /** Changes when the parts have to come in again. */
    turn: string
    view?: Way
    through?: RegExp
    /** Frame all parts, not only the new ones. */
    whole?: boolean
    onPick?: (node: string | null) => void
    label: string
}

// GitHub Pages serves the file as it is, some servers unpack it on the way.
class PackedLoader extends T.Loader<GLTF> {
    override load(
        url: string,
        done: (model: GLTF) => void,
        _progress?: (e: ProgressEvent) => void,
        failed?: (e: unknown) => void
    ) {
        this.read(url).then(done, failed)
    }
    private async read(url: string) {
        const response = await fetch(url)
        if (!response.ok) throw Error(`3D model: ${response.status}`)
        const data = await response.arrayBuffer()
        const [a, b] = new Uint8Array(data, 0, 2)
        const glb =
            a === 31 && b === 139
                ? await new Response(
                      new Blob([data])
                          .stream()
                          .pipeThrough(new DecompressionStream('gzip'))
                  ).arrayBuffer()
                : data
        return new GLTFLoader().parseAsync(glb, '')
    }
}

const NEW = new T.Color('#ffb52e')
const DURATION = 900
/** The model has z up, the scene y. */
const turned = ([x, y, z]: Way) => new T.Vector3(x, z, -y)

function Parts({ show, turn, view, through, whole, onPick }: Props) {
    const gltf = useLoader(PackedLoader, './guide.glb.gz')
    const { camera, size, invalidate, controls } = useThree()
    const parts = useMemo(() => {
        const root = gltf.scene.getObjectByName('desk')!
        const found = root.children.map((node) => {
            const meshes: T.Mesh[] = []
            node.traverse((n) => {
                if (n instanceof T.Mesh) meshes.push(n)
            })
            // The loader makes names safe for animations, the original one stands in userData.
            return {
                node,
                meshes,
                name: String(node.userData.name ?? node.name),
                place: node.position.clone(),
                // The model is shared by the pages: a part can still wear the look of the last one.
                plain: meshes.map(
                    (m) =>
                        (m.userData.plain ??=
                            m.material) as T.MeshStandardMaterial
                )
            }
        })
        return found
    }, [gltf])
    const looks = useMemo(() => {
        const made = new Map<string, T.MeshStandardMaterial>()
        return (plain: T.MeshStandardMaterial, kind: 'new' | 'through') => {
            const key = kind + plain.uuid
            if (!made.has(key)) {
                const m = plain.clone()
                if (kind === 'new') {
                    m.emissive = NEW
                    m.emissiveIntensity = 0.32
                } else {
                    m.transparent = true
                    m.opacity = 0.16
                    m.depthWrite = false
                }
                made.set(key, m)
            }
            return made.get(key)!
        }
    }, [])

    useEffect(() => {
        const { standing, coming } = show(
            parts.map((p) => p.name),
            new Map(parts.map((p) => [p.name, Number(p.node.userData.n ?? 1)]))
        )
        const all = new T.Box3()
        const fresh = new T.Box3()
        const moving: { part: (typeof parts)[number]; way: T.Vector3 }[] = []
        for (const p of parts) {
            const way = coming.get(p.name)
            p.node.visible = standing.has(p.name) || !!way
            p.node.position.copy(p.place)
            if (!p.node.visible) continue
            const clear = !way && through?.test(p.name)
            p.meshes.forEach((m, i) => {
                m.material = way
                    ? looks(p.plain[i], 'new')
                    : clear
                      ? looks(p.plain[i], 'through')
                      : p.plain[i]
                m.renderOrder = clear ? 1 : 0
            })
            p.node.updateWorldMatrix(true, true)
            const box = new T.Box3().setFromObject(p.node)
            all.union(box)
            if (way) {
                fresh.union(box)
                // Below the root the axes are those of the model.
                if (way.some(Boolean))
                    moving.push({ part: p, way: new T.Vector3(...way) })
            }
        }
        // Look at the new parts with some of the work round them.
        const focus = fresh.isEmpty() || whole ? all : fresh
        const sphere = focus.getBoundingSphere(new T.Sphere())
        const total = all.getBoundingSphere(new T.Sphere())
        const radius = Math.min(
            Math.max(sphere.radius * 1.35, 62),
            total.radius
        )
        const fov = T.MathUtils.degToRad((camera as T.PerspectiveCamera).fov)
        const narrow = Math.min(1, size.width / size.height)
        const distance = (radius * 1.12) / Math.sin(fov / 2) / narrow
        const end = turned(view ?? [-0.75, -1, 0.8])
            .setLength(distance)
            .add(sphere.center)
        const orbit = controls as ComponentRef<typeof OrbitControls> | null
        const start = camera.position.clone()
        const from = orbit?.target.clone() ?? sphere.center.clone()
        const still =
            matchMedia('(prefers-reduced-motion: reduce)').matches ||
            document.visibilityState === 'hidden'
        const begin = performance.now()
        let id = 0
        const move = (now: number) => {
            const t = still ? 1 : Math.min(1, (now - begin) / DURATION)
            const eased = 1 - (1 - t) ** 3
            for (const { part, way } of moving)
                part.node.position
                    .copy(part.place)
                    .addScaledVector(way, 1 - eased)
            camera.position.lerpVectors(start, end, eased)
            if (orbit) {
                orbit.target.lerpVectors(from, sphere.center, eased)
                orbit.update()
            }
            invalidate()
            if (t < 1) id = requestAnimationFrame(move)
        }
        move(begin)
        return () => cancelAnimationFrame(id)
        // `turn` stands for show, view and through.
        // oxlint-disable-next-line react-hooks/exhaustive-deps
    }, [parts, looks, turn, controls, size.width, size.height])

    return (
        <primitive
            object={gltf.scene}
            onClick={(e: {
                object: T.Object3D
                delta: number
                stopPropagation: () => void
            }) => {
                if (e.delta > 4) return
                e.stopPropagation()
                const hit = parts.find((p) =>
                    p.meshes.includes(e.object as T.Mesh)
                )
                onPick?.(hit?.name ?? null)
            }}
        />
    )
}

export default function Scene(props: Props) {
    const ref = useRef<HTMLDivElement>(null)
    return (
        <div className="scene" ref={ref} role="img" aria-label={props.label}>
            <Suspense
                fallback={<p className="wait">Loading the 3D model, 5.5 MB</p>}
            >
                <Canvas
                    frameloop="demand"
                    dpr={[1, 2]}
                    camera={{
                        fov: 30,
                        near: 5,
                        far: 6000,
                        position: [-600, 700, 900]
                    }}
                    onPointerMissed={() => props.onPick?.(null)}
                >
                    <hemisphereLight args={['#eaf2ff', '#59606e', 0.75]} />
                    <directionalLight
                        position={[-300, 600, 350]}
                        intensity={1.7}
                    />
                    <directionalLight
                        position={[400, 200, -300]}
                        intensity={0.7}
                    />
                    <Environment resolution={64} frames={1}>
                        <Lightformer
                            position={[0, 5, 2]}
                            scale={[8, 4, 1]}
                            intensity={1.6}
                        />
                        <Lightformer
                            position={[-5, 1, 1]}
                            scale={[3, 6, 1]}
                            intensity={0.9}
                        />
                        <Lightformer
                            position={[5, 1, -1]}
                            scale={[3, 6, 1]}
                            intensity={0.7}
                        />
                    </Environment>
                    <OrbitControls makeDefault enableDamping={false} />
                    <Parts {...props} />
                </Canvas>
            </Suspense>
        </div>
    )
}
