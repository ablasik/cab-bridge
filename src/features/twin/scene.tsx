// JSX in this module describes Three objects, not DOM elements.
/* oxlint-disable react/no-unknown-property */
import { memo, useLayoutEffect, useRef, useMemo } from 'react'
import { Canvas, useLoader, useThree } from '@react-three/fiber'
import type { GLTF } from 'three/examples/jsm/loaders/GLTFLoader.js'
import * as T from 'three'
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js'
import { Html } from '@react-three/drei/web/Html.js'
import { OrbitControls } from '@react-three/drei/core/OrbitControls.js'
import { Environment } from '@react-three/drei/core/Environment.js'
import { Lightformer } from '@react-three/drei/core/Lightformer.js'
import { EffectComposer, N8AO, Bloom } from '@react-three/postprocessing'
import type { ComponentRef } from 'react'
import { Assembly, type Part } from './assembly'
import { unwrap } from './surfaces'
import model from '../../assets/desk/desk.glb.gz?url'
import type { Dashboard } from '@/lib/twin'

export type View =
    | 'Drive lever'
    | 'Train brake'
    | 'Buttons'
    | 'Perspective'
    | 'Front view'
    | 'Overhead'
    | 'LCD'
export type Frame = {
    labels?: string[]
    showLabels?: boolean
    selected?: number
    onOrbit?: () => void
    pick?: (part: number) => void
    dark?: boolean

    angles: number[]
    dashboard: Dashboard
    pressed: number[]
    demoInput?: (id: number) => void
    turns: number[]
    push: number
}
// useLoader shares the parsed geometries across mounts. Some webviews already
// decode gzip, so only unpack when the gzip signature is present.
class DeskLoader extends T.Loader<GLTF> {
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
        if (!response.ok) throw Error('CAD ' + response.status)
        const data = await response.arrayBuffer()
        const bytes = new Uint8Array(data)
        const glb =
            bytes[0] === 31 && bytes[1] === 139
                ? await new Response(
                      new Blob([data])
                          .stream()
                          .pipeThrough(new DecompressionStream('gzip'))
                  ).arrayBuffer()
                : data
        const model = await new GLTFLoader().parseAsync(glb, '')
        model.scene.traverse((n) => {
            if (n instanceof T.Mesh && n.material.name.startsWith('PETG'))
                unwrap(n.geometry)
        })
        return model
    }
}
type Props = {
    frame: Frame
    screen: HTMLCanvasElement
    screenKey: string
    shot: { view: View }
    label: string
}
type Glass = {
    pivots: Record<string, [number, number, number]>
    lcd: [number, number, number]
    width: number
    height: number
}

function Camera({
    shot,
    lcd,
    onOrbit
}: {
    shot: Props['shot']
    lcd: Glass['lcd']
    onOrbit?: () => void
}) {
    const { camera, size, invalidate } = useThree()
    const ref = useRef<ComponentRef<typeof OrbitControls>>(null)
    useLayoutEffect(() => {
        const controls = ref.current!
        const start = camera.position.clone(),
            origin = controls.target.clone()
        const target = new T.Vector3(125.6, 21, 10)
        const factor = Math.max(1, (1.32 * size.height) / size.width)
        const offset = new T.Vector3(0.59, 0.82, 1).setLength(
            948 * Math.max(1, (1.37 * size.height) / size.width)
        )
        if (shot.view === 'Front view')
            offset.set(0, 0.35, 1).setLength(740 * factor)
        if (shot.view === 'Overhead')
            offset.set(0, 1, 0.001).setLength(735 * factor)
        if (shot.view === 'LCD') {
            target.set(lcd[0], lcd[2], -lcd[1])
            offset.set(0, 0.545, 0.839).setLength(156 * factor)
        }
        if (shot.view === 'Drive lever' || shot.view === 'Train brake') {
            const left = shot.view === 'Drive lever'
            target.set(left ? 0 : 251.2, 76, 15)
            offset
                .set(left ? -0.74 : 0.74, 0.54, 1)
                .setLength(396 * Math.max(1, (1.16 * size.height) / size.width))
        }
        if (shot.view === 'Buttons') {
            target.set(125.6, 36, 2)
            offset
                .set(0, 1, 0.24)
                .setLength(563 * Math.max(1, (1.47 * size.height) / size.width))
        }
        const end = target.clone().add(offset)
        const animate =
            start.length() > 45 &&
            !matchMedia('(prefers-reduced-motion: reduce)').matches
        const begin = performance.now()
        let id = 0
        function move(now: number) {
            const f = animate
                ? 1 - Math.pow(1 - Math.min(1, (now - begin) / 370), 4)
                : 1
            camera.position.lerpVectors(start, end, f)
            controls.target.lerpVectors(origin, target, f)
            controls.update()
            invalidate()
            if (f < 1) id = requestAnimationFrame(move)
        }
        const cancel = () => cancelAnimationFrame(id)
        controls.addEventListener('start', cancel)
        move(begin)
        return () => {
            cancel()
            controls.removeEventListener('start', cancel)
        }
    }, [camera, size, shot, lcd, invalidate])
    return (
        <OrbitControls
            ref={ref}
            onStart={onOrbit}
            enablePan={false}
            minDistance={90}
            maxDistance={1800}
            maxPolarAngle={Math.PI * 0.49}
            enableDamping={false}
        />
    )
}

function Display({
    glass,
    screen,
    screenKey,
    frame
}: {
    glass: Glass
    screen: Props['screen']
    screenKey: string
    frame: Frame
}) {
    const texture = useRef<T.CanvasTexture>(null)
    const invalidate = useThree((s) => s.invalidate)
    useLayoutEffect(() => {
        if (texture.current) texture.current.needsUpdate = true
        invalidate()
    }, [screenKey, invalidate])
    return (
        <mesh
            onClick={(e) => {
                if (e.delta < 4) {
                    e.stopPropagation()
                    frame.pick?.(-4)
                }
            }}
            position={glass.lcd}
            rotation-x={T.MathUtils.degToRad(57)}
        >
            <planeGeometry args={[glass.width, glass.height]} />
            <meshBasicMaterial>
                <canvasTexture
                    ref={texture}
                    attach="map"
                    args={[screen]}
                    colorSpace={T.SRGBColorSpace}
                    anisotropy={4}
                />
            </meshBasicMaterial>
        </mesh>
    )
}

function Desk({ frame, screen, screenKey, shot }: Props) {
    const { scene, nodes } = useLoader(DeskLoader, model)
    const glass = scene.userData as Glass
    const parts = useMemo(
        () =>
            Object.values(nodes).filter(
                (node): node is Part => node instanceof T.Mesh
            ),
        [nodes]
    )
    return (
        <>
            <Studio dark={frame.dark} />
            <KeyLight
                pose={JSON.stringify([
                    frame.angles,
                    frame.pressed,
                    frame.turns,
                    frame.push
                ])}
            />
            <Camera onOrbit={frame.onOrbit} shot={shot} lcd={glass.lcd} />
            <group rotation-x={-Math.PI / 2}>
                <Assembly parts={parts} pivots={glass.pivots} frame={frame} />
                {frame.showLabels &&
                    frame.labels?.map((label, i) => {
                        const point: [number, number, number] =
                            i === 0 || i === 1
                                ? [
                                      i ? 251 : 0,
                                      -16 -
                                          114 *
                                              Math.sin(
                                                  T.MathUtils.degToRad(
                                                      frame.angles[i]
                                                  )
                                              ),
                                      114 *
                                          Math.cos(
                                              T.MathUtils.degToRad(
                                                  frame.angles[i]
                                              )
                                          )
                                  ]
                                : i === 2
                                  ? [126, -40, 35]
                                  : glass.lcd
                        return (
                            <Html
                                key={label}
                                center
                                position={point}
                                zIndexRange={[4, 1]}
                            >
                                <button
                                    type="button"
                                    className={
                                        'model-label ' +
                                        (i === 2 ? 'below' : '')
                                    }
                                    onPointerDown={(e) => e.stopPropagation()}
                                    onClick={() => frame.pick?.(-1 - i)}
                                >
                                    {label}
                                </button>
                            </Html>
                        )
                    })}
                <Display
                    screenKey={screenKey}
                    frame={frame}
                    glass={glass}
                    screen={screen}
                />
            </group>
        </>
    )
}

// Orbit, LCD refresh and lamp emission leave all shadow casters in place.
function KeyLight({ pose }: { pose: string }) {
    const light = useRef<T.DirectionalLight>(null)
    useLayoutEffect(() => {
        light.current!.shadow.needsUpdate = true
    }, [pose])
    return (
        <directionalLight
            position={[-300, 680, 235]}
            intensity={1.05}
            color="#fffaf4"
            ref={light}
            shadow-autoUpdate={false}
            castShadow
            shadow-mapSize={[2048, 2048]}
            shadow-bias={-0.0002}
            shadow-normalBias={0.16}
            shadow-radius={6}
        >
            <orthographicCamera
                attach="shadow-camera"
                args={[-430, 430, 330, -330, 50, 1600]}
            />
        </directionalLight>
    )
}

// Cache the environment capture across serial and demo updates.
const Studio = memo(function Studio({ dark }: { dark?: boolean }) {
    // Radial studio sweep. Keep a contact patch even when the light shines
    // directly into the camera or the viewer rotates around to the rear.
    const falloff = useMemo(() => {
        const n = 512,
            pixels = new Uint8Array(n * n * 4)
        for (let i = 0; i < n * n; i++) {
            const x = (((i % n) - n / 2) / n) * 1400,
                z = ((Math.floor(i / n) - n / 2) / n) * 1400
            const r = (x / 380) ** 2 + (z / 290) ** 2
            const footprint =
                Math.max(Math.abs(x) - 152, 0) ** 2 +
                Math.max(Math.abs(z) - 100, 0) ** 2
            const c = 231 + 24 * Math.exp(-r) - 155 * Math.exp(-footprint / 720)
            pixels.set([c, c, c, 255], i * 4)
        }
        const t = new T.DataTexture(pixels, n, n)
        // Clamp the perimeter texels beyond the contact patch.
        t.repeat.set(8, 8)
        t.offset.set(-3.5, -3.5)
        t.minFilter = t.magFilter = T.LinearFilter
        t.needsUpdate = true
        return t
    }, [])
    useLayoutEffect(() => () => falloff.dispose(), [falloff])
    return (
        <>
            <color attach="background" args={[dark ? '#303b4b' : '#cfd2d6']} />
            <Environment frames={1} resolution={256}>
                <color attach="background" args={['#393f4e']} />
                <Lightformer
                    intensity={1.35}
                    position={[0, 5, -2]}
                    scale={[10, 4, 1]}
                />
                <Lightformer
                    intensity={3.3}
                    color="#f9fafb"
                    position={[-5, 2, 1]}
                    scale={[3, 7, 1]}
                />
                <Lightformer
                    intensity={3.6}
                    position={[5, 3, -2]}
                    scale={[2, 6, 1]}
                />
                <Lightformer
                    intensity={1.65}
                    position={[0, 1, 5]}
                    scale={[7, 1, 1]}
                />
            </Environment>
            <hemisphereLight args={[0xe1ecff, 0xaab3bf, 0.5]} />
            <directionalLight
                position={[400, 300, -450]}
                intensity={0.55}
                color="#cee1ff"
            />
            <mesh position={[125.6, -66, 10]} rotation-x={-Math.PI / 2}>
                <planeGeometry args={[11200, 11200]} />
                <meshBasicMaterial
                    color={dark ? '#394658' : '#f4f7fc'}
                    map={falloff}
                />
            </mesh>
            <mesh
                position={[125.6, -65.9, 10]}
                rotation-x={-Math.PI / 2}
                receiveShadow
            >
                <planeGeometry args={[11200, 11200]} />
                <shadowMaterial
                    transparent
                    opacity={dark ? 0.19 : 0.095}
                    depthWrite={false}
                />
            </mesh>
        </>
    )
})
export default function Scene(props: Props) {
    return (
        <Canvas
            aria-label={props.label}
            shadows="percentage"
            flat
            frameloop="demand"
            gl={{ antialias: false }}
            dpr={[1.25, 1.75]}
            camera={{ fov: 27, near: 3, far: 5000 }}
        >
            <Desk {...props} />
            <EffectComposer multisampling={4}>
                <N8AO
                    halfRes
                    depthAwareUpsampling
                    aoRadius={10}
                    intensity={2.3}
                    distanceFalloff={1.1}
                    quality="medium"
                />
                <Bloom
                    mipmapBlur
                    intensity={0.24}
                    luminanceThreshold={1.12}
                    radius={0.3}
                />
            </EffectComposer>
        </Canvas>
    )
}
