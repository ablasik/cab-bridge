export interface AxisMapping {
    index: number
    name: string
    mqttTopic: string
    outputMin: number
    outputMax: number
    steps: number
    inverted: boolean
    stepLabels: string[]
    /** Value of each label when they are not counted up from outputMin. */
    stepValues?: number[]
    /** Drive lever: label number or value at its neutral notch. Everything above it is power. */
    neutral?: number
    /** Cruise control: value at its neutral notch; below it the lever sends outputMin. */
    offBelow?: number
    manipulatorType: string
}

export interface ButtonMapping {
    index: number
    name: string
    type: string
    mqttTopic: string
    valueOff: number
    valueOn: number
    /** More topics that get the same values. */
    also?: string[]
    /** "Switch": what the game reports about this function, above 0.5 is on. */
    stateTopic?: string
    /** "Switch": topic that gets valueOff, when it is another one. */
    offTopic?: string
    /** "Switch": value sent when the button is let go. */
    rest?: number
}

/** What a button can do in the game, without a button. */
export type ButtonFunction = Omit<ButtonMapping, 'index'>

export interface LedMapping {
    index: number
    name: string
    mqttTopic: string
    threshold: number
    color: string
    /** Index of the button with this lamp in it. */
    button?: number
}

export interface ScreenOption {
    label: string
    value: number
}

/** A vehicle function operated from the controller's screen. */
export interface ScreenControl {
    label: string
    type: 'toggle' | 'momentary' | 'choice'
    mqttTopic: string
    options: ScreenOption[]
    confirm: boolean
    /** Kept in the profile, but not shown on the screen. */
    hidden?: boolean
}

export interface GaugeZone {
    hi: number
    severity: string
}

export interface DashboardGauge {
    name: string
    mqttTopic: string
    unit: string
    min: number
    max: number
    decimals: number
    zones: GaugeZone[]
}

export interface ControllerProfile {
    name: string
    /** Language of the names below, "en" or "pl". */
    language: string
    version: string
    description: string
    locomotive: string
    axes: AxisMapping[]
    buttons: ButtonMapping[]
    /** Functions of the vehicle that no button has at the moment. */
    functions?: ButtonFunction[]
    leds: LedMapping[]
    gauges: DashboardGauge[]
    screenControls: ScreenControl[]
    /** Names in other languages, kept by the backend. */
    translations?: Record<string, Record<string, string>>
}

export interface ProfileSummary {
    name: string
    locomotive: string
    description: string
    /** The user's copy of a bundled profile. Updates of the app do not reach it. */
    changed: boolean
}

export interface ValidationResult {
    isValid: boolean
    errors: string[]
    warnings: string[]
}
