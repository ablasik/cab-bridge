import { z } from 'zod'
import { MAX_AXES, MAX_BUTTONS } from '../../../types/controller.ts'

/** A desk has room for this many lamps. */
export const MAX_LEDS = 24

const axisCalibrationSchema = z.object({
    top: z.number(),
    bottom: z.number(),
    center: z.number(),
    deadzone: z.number(),
    stepThresholds: z.array(z.number()),
    hysteresis: z.number()
})

const axisMappingSchema = z.object({
    index: z
        .number()
        .int()
        .min(0)
        .max(MAX_AXES - 1),
    name: z.string().min(1, 'Axis name required'),
    mqttTopic: z.string(),
    outputMin: z.number().int(),
    outputMax: z.number().int(),
    steps: z.number().int().min(0),
    curve: z.string(),
    inverted: z.boolean(),
    stepLabels: z.array(z.string()),
    stepValues: z.array(z.number()).optional(),
    neutral: z.number().optional(),
    offBelow: z.number().optional(),
    displayType: z.string(),
    manipulatorType: z.string(),
    calibration: axisCalibrationSchema.optional()
})

const buttonMappingSchema = z.object({
    index: z
        .number()
        .int()
        .min(0)
        .max(MAX_BUTTONS - 1),
    name: z.string().min(1, 'Button name required'),
    type: z
        .string()
        .refine(
            (v) =>
                [
                    'momentary',
                    'toggle',
                    'threepositionup',
                    'threepositiondown',
                    'set',
                    'switch'
                ].includes(v.toLowerCase()),
            {
                message:
                    "Expected one of 'Momentary', 'Toggle', 'ThreePositionUp', 'ThreePositionDown', 'Set', 'Switch'"
            }
        ),
    mqttTopic: z.string(),
    valueOff: z.number(),
    valueOn: z.number(),
    also: z.array(z.string()).optional(),
    stateTopic: z.string().optional(),
    offTopic: z.string().optional(),
    rest: z.number().optional()
})

const buttonGroupSchema = z.object({
    label: z.string().min(1, 'Group label required'),
    buttonIndices: z.array(
        z
            .number()
            .int()
            .min(0)
            .max(MAX_BUTTONS - 1)
    )
})

const ledMappingSchema = z.object({
    index: z
        .number()
        .int()
        .min(0)
        .max(MAX_LEDS - 1),
    name: z.string().min(1, 'LED name required'),
    mqttTopic: z.string(),
    threshold: z.number().min(0).max(1),
    color: z.string(),
    button: z
        .number()
        .int()
        .min(0)
        .max(MAX_BUTTONS - 1)
        .optional()
})

const screenControlSchema = z
    .object({
        label: z.string().min(1, 'Function label required').max(16),
        type: z.enum(['toggle', 'momentary', 'choice']),
        mqttTopic: z.string(),
        options: z
            .array(z.object({ label: z.string().max(8), value: z.number() }))
            .min(2),
        confirm: z.boolean(),
        hidden: z.boolean().optional()
    })
    .refine((c) => c.type === 'choice' || c.options.length === 2, {
        message: 'Only a choice can have more than two values'
    })

const gaugeZoneSchema = z.object({
    hi: z.number(),
    severity: z.enum(['normal', 'warning', 'critical'])
})

const dashboardGaugeSchema = z.object({
    name: z.string().min(1, 'Gauge name required'),
    mqttTopic: z.string(),
    unit: z.string(),
    min: z.number(),
    max: z.number(),
    decimals: z.number().int().min(0).max(4),
    tier: z.number().int().min(1).max(3),
    zones: z.array(gaugeZoneSchema)
})

const energyFlowNodeSchema = z.object({
    label: z.string(),
    x: z.number()
})

const drivingStateSchema = z.object({
    pipePressureThreshold: z.number(),
    cylinderPressureThreshold: z.number(),
    edMotorCurrentThreshold: z.number(),
    edSpeedThreshold: z.number(),
    emergencyBrakeNorm: z.number(),
    tractionThrottleNorm: z.number(),
    tractionMotorThreshold: z.number(),
    energyFlow: z.array(energyFlowNodeSchema)
})

export const profileSchema = z
    .object({
        name: z.string().min(1, 'Profile name required'),
        version: z.string(),
        simulator: z.string().min(1, 'Simulator required'),
        description: z.string(),
        locomotive: z.string().min(1, 'Locomotive required'),
        axes: z.array(axisMappingSchema).max(MAX_AXES),
        buttons: z.array(buttonMappingSchema).max(MAX_BUTTONS),
        leds: z.array(ledMappingSchema).max(MAX_LEDS),
        gauges: z.array(dashboardGaugeSchema),
        screenControls: z
            .array(screenControlSchema)
            .refine((all) => all.filter((c) => !c.hidden).length <= 32),
        buttonGroups: z.array(buttonGroupSchema),
        drivingState: drivingStateSchema
    })
    .check((ctx) => {
        // Axis indices must be unique
        const axisIndices = ctx.value.axes.map((a) => a.index)
        if (new Set(axisIndices).size !== axisIndices.length) {
            ctx.issues.push({
                code: 'custom',
                input: ctx.value.axes,
                message: 'Axis indices must be unique',
                path: ['axes']
            })
        }
        // Button indices must be unique
        const buttonIndices = ctx.value.buttons.map((b) => b.index)
        if (new Set(buttonIndices).size !== buttonIndices.length) {
            ctx.issues.push({
                code: 'custom',
                input: ctx.value.buttons,
                message: 'Button indices must be unique',
                path: ['buttons']
            })
        }
        // Must have at least 1 axis or button
        if (ctx.value.axes.length === 0 && ctx.value.buttons.length === 0) {
            ctx.issues.push({
                code: 'custom',
                input: ctx.value,
                message: 'Profile must have at least 1 axis or button'
            })
        }
    })

export type ProfileSchemaInput = z.input<typeof profileSchema>
