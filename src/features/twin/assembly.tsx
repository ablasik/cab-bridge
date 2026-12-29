/* oxlint-disable react/no-unknown-property */
import { useEffect, useMemo } from 'react'
import {
    MathUtils,
    type Mesh,
    type BufferGeometry,
    type MeshStandardMaterial
} from 'three'
import { finish } from './surfaces.ts'
import type { Frame } from './scene'

type Vector = [number, number, number]
export type Part = Mesh<BufferGeometry, MeshStandardMaterial>
type Props = { parts: Part[]; pivots: Record<string, Vector>; frame: Frame }
export function Assembly({ parts, pivots, frame }: Props) {
    // Keep cached GLTF materials immutable across views. Only printed
    // surfaces need a local finish. Lamp emission belongs to each instance.
    const finishes = useMemo(() => {
        const grain = finish()
        const copies = new Map<MeshStandardMaterial, MeshStandardMaterial>()
        for (const { material } of parts) {
            if (!material.name.startsWith('PETG') || copies.has(material))
                continue
            const copy = material.clone()
            copy.normalMap = grain
            copy.normalScale.setScalar(
                material.name.startsWith('PETG-CF') ? 0.105 : 0.065
            )
            copies.set(material, copy)
        }
        return { grain, copies }
    }, [parts])
    useEffect(
        () => () => {
            finishes.grain.dispose()
            finishes.copies.forEach((m) => m.dispose())
        },
        [finishes]
    )
    const surface = (m: MeshStandardMaterial) => finishes.copies.get(m) ?? m
    const buttons = frame.pressed
    return (
        <>
            {parts.map(({ name, geometry, material }) => {
                const prefix = name.split('_')[0],
                    id = Number(name.split('_')[1])
                if (prefix === 'drive' || prefix === 'brake') return null
                if (prefix === 'knob') {
                    const lights = name === 'knob_lights'
                    const phase = frame.turns[lights ? 0 : 1]
                    return (
                        <group
                            key={name}
                            position={pivots[name]}
                            rotation-x={MathUtils.degToRad(57)}
                        >
                            <mesh
                                name={name}
                                geometry={geometry}
                                onClick={
                                    frame.demoInput
                                        ? (e) => {
                                              if (e.delta < 4) {
                                                  e.stopPropagation()
                                                  frame.demoInput?.(
                                                      lights ? -1 : -2
                                                  )
                                              }
                                          }
                                        : undefined
                                }
                                rotation-z={(-phase * Math.PI) / 12}
                                position-z={
                                    frame.push & (lights ? 1 : 2) ? -0.65 : 0
                                }
                                castShadow
                                receiveShadow
                                material={material}
                            />
                        </group>
                    )
                }
                const cap = prefix === 'cap',
                    ring = prefix === 'lamp',
                    light = ring ? frame.dashboard.lights[id] : undefined
                const down = cap && buttons.includes(id)
                const offset: Vector = down
                    ? (pivots[name].map((v) => -0.65 * v) as Vector)
                    : [0, 0, 0]
                const legend = name === 'ink' || name === 'red'
                return (
                    <mesh
                        key={name}
                        name={name}
                        geometry={geometry}
                        onClick={
                            (frame.demoInput || frame.pick) && (cap || ring)
                                ? (e) => {
                                      if (e.delta < 4) {
                                          e.stopPropagation()
                                          if (frame.demoInput)
                                              frame.demoInput(id)
                                          else frame.pick?.(id)
                                      }
                                  }
                                : undefined
                        }
                        {...(ring ? {} : { material: surface(material) })}
                        position={offset}
                        castShadow={!legend && !ring}
                        receiveShadow
                    >
                        {ring && (
                            <meshStandardMaterial
                                color={material.color}
                                metalness={material.metalness}
                                roughness={material.roughness}
                                emissive={
                                    frame.selected === id
                                        ? '#ffba33'
                                        : (light ?? 0)
                                }
                                emissiveIntensity={2.2}
                            />
                        )}
                    </mesh>
                )
            })}
            {['drive', 'brake'].map((name, i) => (
                <group
                    key={name}
                    name={name}
                    onClick={(e) => {
                        if (e.delta < 4) {
                            e.stopPropagation()
                            frame.pick?.(-1 - i)
                        }
                    }}
                    position-y={-16}
                    rotation-x={MathUtils.degToRad(frame.angles[i])}
                >
                    {parts
                        .filter((p) => p.name.startsWith(name + '_'))
                        .map((p) => (
                            <mesh
                                key={p.name}
                                name={p.name}
                                geometry={p.geometry}
                                position-y={16}
                                castShadow
                                receiveShadow
                                material={surface(p.material)}
                            />
                        ))}
                </group>
            ))}
        </>
    )
}
