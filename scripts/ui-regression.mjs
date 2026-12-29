// Exercise production assets with local Tauri fixtures. No USB, Wi-Fi or MQTT calls.
import assert from 'node:assert/strict'
import { readFileSync, existsSync } from 'node:fs'
import { chromium } from 'playwright'
import { preview } from 'vite'
const profiles = ['impuls2-desk', 'impuls2', 'eu07-desk'].map((name) => ({
    screenControls: [],
    ...JSON.parse(readFileSync('profiles/' + name + '.json', 'utf8'))
}))
async function session(browser, url, online, panel = false) {
    const page = await browser.newPage({
        viewport: online
            ? { width: 1376, height: 828 }
            : { width: 1024, height: 600 },
        reducedMotion: 'reduce'
    })
    const errors = []
    page.on('pageerror', (e) => errors.push(e.message))
    page.on('console', (m) => {
        if (m.type() === 'error') errors.push(m.text().slice(0, 300))
    })
    page.setDefaultTimeout(15000)
    await page.addInitScript(
        ({ profiles, online, panel }) => {
            localStorage.setItem('theme', online ? 'light' : 'dark')
            localStorage.setItem('language', 'en')
            localStorage.setItem('first-run-done', '1')
            const handlers = new Map()
            let i = 0,
                active = profiles[panel ? 1 : 0]
            window.rev = 7
            window.overlay = 0
            window.trial = 0
            window.confirmCurve = false
            window.feel = 1
            const axes = panel
                ? [8192, 0, -1]
                : [8192, 0, -1, -1, -1, -1, -1, -1, 0]
            window.calls = []
            window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
                unregisterListener() {}
            }
            window.__TAURI_INTERNALS__ = {
                metadata: {
                    currentWindow: { label: 'main' },
                    currentWebview: { label: 'main' }
                },
                transformCallback(fn) {
                    handlers.set(++i, fn)
                    return i
                },
                unregisterCallback(id) {
                    handlers.delete(id)
                },
                async invoke(c, a) {
                    if (c === 'plugin:event|listen') {
                        const send = (payload) =>
                            handlers.get(a.handler)?.({ payload })
                        if (online && a.event === 'controller-state-updated')
                            setInterval(
                                () =>
                                    send({
                                        state: {
                                            axes,
                                            buttons: window.buttonMask ?? '0',
                                            timestamp: Date.now()
                                        },
                                        rawAxes: axes,
                                        driveHeld: false
                                    }),
                                90
                            )
                        if (online && a.event === 'simulator-state-updated')
                            setInterval(
                                () =>
                                    send({
                                        state: {
                                            timestamp: Date.now(),
                                            gauges: {},
                                            lamps: {}
                                        }
                                    }),
                                120
                            )
                        return a.handler
                    }
                    if (c.startsWith('plugin:dialog'))
                        return window.confirmCurve ? 'Yes' : 'No'
                    if (c === 'set_curve') {
                        const { mode, lever } = a.request
                        window.overlay = mode === 'stop' ? 0 : 1 << lever
                        window.trial = mode === 'trial' ? 1 << lever : 0
                    }
                    if (c === 'export_curve') window.exported = a.json
                    if (c !== 'controller_state') window.calls.push([c, a])
                    if (c === 'set_active_profile')
                        active = profiles.find((p) => p.name === a.name)
                    return {
                        list_profiles: profiles,
                        get_active_profile: active,
                        set_active_profile: active,
                        get_last_profile: active.name,
                        load_profile: profiles.find((p) => p.name === a?.name),
                        validate_profile: {
                            isValid: true,
                            errors: [],
                            warnings: []
                        },
                        list_serial_ports: online ? ['USB'] : [],
                        get_last_serial: null,
                        serial_status: {
                            connected: online,
                            port: online ? 'USB' : null
                        },
                        mqtt_status: online,
                        get_bridge_mode: 'mqtt',
                        controller_config: {
                            board: 'Pico 2 W',
                            version: '3.3.0',
                            revision: window.rev,
                            layout: panel ? 0 : 1,
                            levers: (panel ? [1] : [6, 10]).map(
                                (source, i) => ({
                                    source,
                                    points:
                                        !i &&
                                        (window.feel === 4 || window.feel === 7)
                                            ? 5
                                            : 7,
                                    low: 0,
                                    neutral: 8192,
                                    high: 16383,
                                    zone: 4,
                                    emergency: 0,
                                    brake: i,
                                    feel: i ? 10 : window.feel,
                                    strength: 100,
                                    damping: 0
                                })
                            )
                        },
                        controller_state: {
                            revision: window.rev,
                            customMask: window.overlay,
                            trialMask: window.trial,
                            playing: false,
                            lampSupply: true,
                            powerBoard: true,
                            portMv: 20000,
                            lampVolts: true,
                            weakFive: false,
                            lights: '8000000000000000',
                            levers: axes.slice(0, 2).map((raw, i) => ({
                                raw,
                                value: i ? 0 : 8192,
                                status: !i && window.feel === 7 ? 4 : 1,
                                temperature: 35,
                                motor: 3,
                                fault: 0
                            }))
                        }
                    }[c]
                }
            }
        },
        { profiles, online, panel }
    )
    await page.goto(url)
    const click = (name, root = page) =>
        root.getByRole('button', { name, exact: true }).first().click()
    const key = (n) => page.keyboard.press('Control+' + n)
    const check = async () => {
        assert.deepEqual(errors, [])
        assert.equal(
            await page.evaluate(
                () =>
                    document.body.scrollWidth <= innerWidth &&
                    document.body.scrollHeight <= innerHeight
            ),
            true
        )
    }
    await page.locator('.part-dock').waitFor()
    assert.equal(await page.locator('nav').getByText(/demo/i).count(), 0)
    const calls = () => page.evaluate(() => window.calls)
    if (panel) {
        await key(3)
        await page
            .locator('.product-stage')
            .getByText(profiles[1].buttons[0].name, { exact: true })
            .waitFor()
        await page.locator('.button-inspector input').first().waitFor()
        await key(4)
        await page.getByText(/This vehicle has no functions/).waitFor()
        await key(2)
        await page.locator('.tab-strip').waitFor()
        assert.equal(
            await page.locator('.tab-strip').getByText('Haptics').count(),
            0
        )
        await check()
        await page.close()
        console.log('Three-axis panel and empty LCD profile passed')
        return
    }
    if (online) {
        await click('Drive lever', page.locator('.cad-stage'))
        await click('Haptics', page.locator('aside'))
        await click('Edit force curve')
        const paper = page.locator('.force-chart')
        await paper.waitFor()
        const curveName = page.getByLabel('Curve name', { exact: true })
        await curveName.fill('Studio S1')
        await click('Add detent')
        await page.locator('.detent').waitFor()
        await click('Insert point')
        await page.getByLabel('Edit both directions').uncheck()
        const dot = paper.locator('circle[data-point][r="7"]')
        const rect = await dot.boundingBox()
        await page.mouse.move(rect.x + rect.width / 2, rect.y + rect.height / 2)
        await page.mouse.down()
        await page.mouse.move(
            rect.x + rect.width / 2,
            rect.y + rect.height / 2 + 6,
            { steps: 4 }
        )
        await page.mouse.up()
        await click('Save locally')
        await click('Assign to vehicle')
        await click('Export')
        const doc = await page.evaluate(() => JSON.parse(window.exported))
        assert.equal(doc.name, 'Studio S1')
        assert.equal(doc.detents.length, 1)
        assert.ok(doc.points.some((p) => p.away < p.back))
        await page
            .getByLabel('Compare', { exact: true })
            .selectOption('factory:6')
        await page.getByLabel('Simulation angle').press('ArrowRight')
        await click('Release lever')
        await page.locator('.simulation canvas').first().waitFor()
        await click('Test 5 s · 25%')
        assert.equal(
            (await calls()).filter(([k]) => k === 'set_curve').length,
            0
        )
        await page.evaluate(() => (window.confirmCurve = true))
        await click('Test 5 s · 25%')
        await page.getByText('Test active · max 5 s').waitFor()
        await page.keyboard.press('Escape')
        await page.getByText('Factory tuning active').waitFor()
        await click('Apply for session')
        await page.getByText('Custom curve active on this lever').waitFor()
        await page.keyboard.press('Space')
        await page.getByText('Factory tuning active').waitFor()
        const requests = (await calls())
            .filter(([k]) => k === 'set_curve')
            .map(([, args]) => args.request)
        assert.deepEqual(
            requests.map((r) => r.mode),
            ['trial', 'stop', 'apply', 'stop']
        )
        assert.ok(requests[0].points.length > 34)
        await click('Back')
        await click('Haptics', page.locator('aside'))
        await click('Edit force curve')
        assert.equal(await curveName.inputValue(), 'Studio S1')
        await page.locator('input[type=file]').setInputFiles({
            name: 'invalid.json',
            mimeType: 'application/json',
            buffer: Buffer.from('{}')
        })
        await page.getByText('Invalid curve file').first().waitFor()
        assert.equal(await curveName.inputValue(), 'Studio S1')
        await page.locator('input[type=file]').setInputFiles({
            name: 'curve.json',
            mimeType: 'application/json',
            buffer: Buffer.from(JSON.stringify({ ...doc, name: 'Copy' }))
        })
        await page.waitForFunction(
            () => document.querySelector('.curve-sheet input')?.value === 'Copy'
        )
        await click('Back')
        await page.evaluate(() => (window.confirmCurve = false))
        await click('Haptics', page.locator('aside'))
        await page.getByRole('slider').first().press('ArrowLeft')
        await page.evaluate(() => window.rev++)
        await page.getByText('Keep my draft', { exact: true }).waitFor()
        assert.ok(
            await page
                .getByRole('button', { name: 'Apply to desk' })
                .isDisabled()
        )
        assert.equal(await page.getByRole('slider').first().inputValue(), '99')
        await click('Keep my draft')
        await click('Apply to desk')
        await click('Calibration')
        await page.getByText('Range', { exact: true }).first().waitFor()
        const neutral = page.getByRole('button', { name: /^Neutral/ })
        assert.equal(await neutral.count(), 0)
        await page.getByText(/calculates neutral/).waitFor()
        await click('Haptics', page.locator('aside'))
        await page.evaluate(() => {
            window.feel = 7
            window.rev++
        })
        await page.getByText(/Neutral is missing/).waitFor()
        await page
            .getByRole('button', { name: 'Calibration', exact: true })
            .last()
            .click()
        await neutral.waitFor()
        await page.getByText(/Both stops are stored/).waitFor()
        assert.ok(await neutral.isEnabled())
        // A missing neutral still allows switching back to a centred curve.
        await click('Haptics', page.locator('aside'))
        await page.locator('aside select').selectOption('1')
        assert.ok(
            await page
                .getByRole('button', { name: 'Apply to desk' })
                .isEnabled()
        )
        await click('Undo')
        await page.evaluate(() => {
            window.feel = 4
            window.rev++
        })
        await click('Calibration')
        await page.getByText(/Cruise control is off/).waitFor()
        assert.equal(await neutral.count(), 0)
        await page.getByRole('button', { name: /^Maximum/ }).waitFor()
        await key(3)
        await page.locator('.button-inspector').waitFor()
        await click('2D')
        await page.locator('.product-stage img').first().waitFor()
        const plate = page.locator('.product-stage')
        for (const [bit, name] of [
            [38, 'Cab on or off'],
            [37, 'Pantographs up or down'],
            [36, 'Main switch']
        ]) {
            await page.evaluate((n) => {
                window.buttonMask = (1n << BigInt(n)).toString(16)
            }, bit)
            await page
                .locator('.button-inspector')
                .getByRole('heading', { name, exact: true })
                .waitFor()
            assert.equal(
                await plate
                    .getByRole('button', { name, exact: true })
                    .getAttribute('aria-pressed'),
                'true'
            )
        }
        await page.evaluate(() => {
            window.buttonMask = '0'
        })
        await key(4)
        await page
            .locator('.control-row')
            .first()
            .getByRole('button')
            .last()
            .click()
        const rowLabel = () =>
            page.locator('.control-row').first().locator('strong').innerText()
        assert.equal(await rowLabel(), profiles[0].screenControls[1].label)
        await click('Undo')
        assert.equal(await rowLabel(), profiles[0].screenControls[0].label)
        await click('Vehicles')
        await page.locator('.vehicle-row').last().click()
        await click('Profile editor')
        await page
            .getByRole('heading', { name: profiles[2].name, exact: true })
            .waitFor()
        // Exercise the smallest supported window. Every control must fit
        // inside its column, including the native numeric stepper.
        await page.setViewportSize({ width: 1024, height: 600 })
        const sections = page.getByRole('navigation', {
            name: 'Profile sections'
        })
        await clickSection('LEDs')
        async function clickSection(name) {
            await sections
                .getByRole('button', { name: new RegExp('^' + name) })
                .click()
        }
        const rows = page.locator('.led-grid')
        await rows.nth(1).waitFor()
        const measurements = await rows.evaluateAll((nodes) =>
            nodes.map((row) =>
                Array.from(row.children, (child) => {
                    const box = child.getBoundingClientRect()
                    return {
                        left: box.left,
                        right: box.right,
                        height: box.height
                    }
                })
            )
        )
        for (const row of measurements.slice(1)) {
            assert.ok(row[0].right - row[0].left >= 56)
            assert.ok(row[4].right - row[4].left >= 130)
            for (const [i, cell] of row.entries()) {
                assert.ok(
                    Math.abs(cell.left - measurements[0][i].left) < 1,
                    'Column and header are misaligned'
                )
                if (i > 0)
                    assert.ok(
                        cell.left - row[i - 1].right >= 7,
                        'LED controls overlap'
                    )
                assert.equal(cell.height, row[0].height)
            }
        }
        const form = page.locator('.profile-form')
        await form.evaluate((el) => (el.scrollTop = el.scrollHeight))
        await clickSection('Screen')
        await form.getByRole('combobox').first().waitFor()
        assert.ok(
            await form.evaluate(
                (el) => el.scrollTop === 0 && el.scrollWidth === el.clientWidth
            )
        )
        assert.ok(
            await form.getByRole('combobox').evaluateAll((nodes) =>
                nodes.every((el) => {
                    const row = el.parentElement
                    return (
                        el.offsetWidth >= 130 &&
                        row.scrollWidth <= row.clientWidth + 1 &&
                        el.offsetHeight ===
                            row.nextElementSibling.querySelector('input')
                                .offsetHeight
                    )
                })
            )
        )
        await check()
        await key(8)
        const assertColumnsAligned = async () => {
            const [a, b] = await page
                .locator('.workspace > :is(.work-list,.inspector)')
                .evaluateAll((panes) =>
                    panes.map((pane) =>
                        parseFloat(getComputedStyle(pane).paddingTop)
                    )
                )
            assert.ok(a >= 20 && a === b)
        }
        await page.locator('.service-workspace').waitFor()
        await assertColumnsAligned()
        const serviceRow = page.locator('.service-workspace .jump').first()
        await serviceRow.hover()
        const insets = await serviceRow.evaluate((row) => {
            const bounds = row.getBoundingClientRect()
            return [
                row.firstElementChild.getBoundingClientRect().left -
                    bounds.left,
                bounds.right -
                    row.lastElementChild.getBoundingClientRect().right
            ]
        })
        assert.ok(insets.every((px) => px >= 12))
        await click('Test lamps')
        await click('Stop test')
        const commands = (await calls()).filter(([k]) =>
            [
                'test_lamps',
                'set_haptics',
                'set_active_profile',
                'save_profile'
            ].includes(k)
        )
        assert.deepEqual(commands, [
            [
                'set_haptics',
                { lever: 0, feel: 1, strength: 99, damping: 0, revision: 8 }
            ],
            ['test_lamps', { enabled: true }],
            ['test_lamps', { enabled: false }]
        ])
        await key(5)
        await page.locator('summary').click()
        await assertColumnsAligned()
        assert.ok(
            await page.getByRole('button', { name: 'Start demo' }).isDisabled()
        )
    } else {
        await key(5)
        await page.locator('summary').waitFor()
        assert.equal(
            await page.getByText('Start demo', { exact: true }).isVisible(),
            false
        )
        await page.locator('summary').click()
        await click('Start demo')
        await click('Pause demo')
        await click('Levers')
        await page.getByRole('slider').first().press('End')
        await click('Buttons')
        await click('Toggle demo lights')
        await click('Screen')
        await page.getByRole('slider').first().waitFor()
        assert.equal(await page.getByRole('slider').first().inputValue(), '100')
        await click('Exit demo')
        await key(5)
        await page.locator('summary').waitFor()
        assert.equal(
            await page.getByText('Start demo', { exact: true }).isVisible(),
            false
        )
        assert.deepEqual(
            (await calls()).filter(([k]) =>
                [
                    'test_lamps',
                    'set_haptics',
                    'set_lever',
                    'save_profile',
                    'calibrate_lever',
                    'controller_config'
                ].includes(k)
            ),
            []
        )
    }
    await check()
    await page.close()
    console.log(
        online
            ? 'Controller, CAD, profiles, screen order and service passed'
            : 'Offline demo and settings passed'
    )
}
const server = await preview({
    preview: { host: '127.0.0.1', port: 0, open: false, strictPort: false }
})
let browser
try {
    browser = await chromium.launch({
        channel: existsSync(chromium.executablePath()) ? 'chromium' : 'chrome',
        args: ['--enable-unsafe-swiftshader', '--use-angle=swiftshader']
    })
    for (const online of [true, false])
        await session(browser, server.resolvedUrls.local[0], online)
    await session(browser, server.resolvedUrls.local[0], true, true)
} finally {
    await browser?.close()
    await server.close()
}
