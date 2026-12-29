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
                    if (c.startsWith('plugin:dialog')) return false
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
                            version: '3.2.0',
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
                            playing: false,
                            lampSupply: true,
                            powerBoard: true,
                            portMv: 20000,
                            lampVolts: true,
                            weakFive: false,
                            lights: '8000000000000000',
                            levers: axes.slice(0, 2).map((raw, i) => ({
                                raw,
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
        await key(8)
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
