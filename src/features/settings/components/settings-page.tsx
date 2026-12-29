import { useDemo } from '@/features/twin/demo'
import { toast } from 'sonner'
import { Row } from '@/components/stage'
import { Button } from '@/components/ui/button'
import { Switch } from '@/components/ui/switch'
import {
    AboutDialog,
    APP_VERSION
} from '@/features/layout/components/about-dialog'
import { useBridgeStore } from '@/hooks/use-bridge-store'
import { useProfileDraft } from '@/hooks/use-profile-draft'
import { setTheme, useTheme, type Theme } from '@/hooks/use-theme'
import { tMessage, useLanguage, useT, type Language } from '@/lib/i18n'
import { Choose } from './choose'
import { ConnectionRow } from './connection-row'
import { ControllerRow } from './controller-row'

export function SettingsPage() {
    const t = useT()
    const demo = useDemo()
    const theme = useTheme()
    const language = useLanguage()
    const { leave } = useProfileDraft()
    const {
        changeLanguage,
        bridgeMode,
        setBridgeMode,
        setPage,
        commDrawerOpen,
        setCommDrawerOpen
    } = useBridgeStore()

    const report = (error: unknown) => toast.error(tMessage(String(error)))

    return (
        <div className="workspace">
            <div className="work-list">
                <h2 className="mb-3.5 text-[26px] leading-tight font-semibold">
                    {t('Settings')}
                </h2>
                <Row title={t('Appearance')}>
                    <Choose<Theme>
                        label={t('Appearance')}
                        value={theme}
                        onChange={setTheme}
                        options={{
                            light: t('Light theme'),
                            dark: t('Dark theme'),
                            system: t('Same as the system')
                        }}
                    />
                </Row>
                <Row
                    title={t('Language')}
                    hint={t('Also changes the screen of the desk.')}
                >
                    <Choose<Language>
                        label={t('Language')}
                        value={language}
                        onChange={async (next) => {
                            if (await leave())
                                changeLanguage(next).catch(report)
                        }}
                        options={{ pl: 'Polski', en: 'English' }}
                    />
                </Row>

                <Row
                    title={t('Send to SimRail')}
                    hint={t(
                        'Needs External input in the control options of the game.'
                    )}
                >
                    <Switch
                        aria-label={t('Send to SimRail')}
                        checked={bridgeMode === 'Mqtt'}
                        onCheckedChange={(on) =>
                            setBridgeMode(on ? 'Mqtt' : 'Disabled').catch(
                                report
                            )
                        }
                    />
                </Row>
                <Row
                    title={t('Profile editor')}
                    hint={t(
                        'Add vehicles, import and share them, and change every detail.'
                    )}
                >
                    <Button
                        variant="outline"
                        onClick={async () => {
                            if (await leave()) setPage('editor')
                        }}
                    >
                        {t('Open')}
                    </Button>
                </Row>
                <Row
                    title={t('Log')}
                    hint={t(
                        'The data from the desk, for when something does not work.'
                    )}
                >
                    <Button
                        variant="outline"
                        onClick={() => setCommDrawerOpen(!commDrawerOpen)}
                    >
                        {t(commDrawerOpen ? 'Close' : 'Open')}
                    </Button>
                </Row>
                <Row title="DragonBridge" hint={`v${APP_VERSION}`}>
                    <AboutDialog>
                        <Button variant="outline">{t('About')}</Button>
                    </AboutDialog>
                </Row>
                <details>
                    <summary className="cursor-pointer py-3 text-sm font-medium text-muted-foreground hover:text-foreground">
                        {t('Advanced settings')}
                    </summary>
                    <Row
                        title={t('Local demo')}
                        hint={t(
                            demo.available
                                ? 'Explore the digital twin with simulated inputs.'
                                : 'Disconnect the desk and SimRail and save any profile changes first.'
                        )}
                    >
                        <Button
                            variant="outline"
                            disabled={!demo.available}
                            onClick={demo.start}
                        >
                            {t('Start demo')}
                        </Button>
                    </Row>
                </details>
            </div>
            <aside className="inspector connection-pane">
                <h2>{t('Connection')}</h2>
                <ConnectionRow />
                <ControllerRow />
            </aside>
        </div>
    )
}
