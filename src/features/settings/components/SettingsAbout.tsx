import type { ReactNode } from "react";
import { ExternalLink, Github, Globe, MessageSquare, RotateCcw } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import appLogo from "../../../../src-tauri/icons/128x128@2x.png";
import type { ReleaseChannel } from "../../../shared/lib/releaseBuild";
import BetaUpdatesSetting from "./BetaUpdatesSetting";
import { IdleUpdateSetting } from "./ForkSettings";
import { FORK_FEEDBACK_URL, FORK_MAINTAINER_URL, FORK_REPO_URL, ORIGINAL_AUTHOR_URL } from "../../../shared/config/fork";

interface SettingsAboutProps {
    t: (key: string) => string;
    appVersion: string;
    releaseChannel: ReleaseChannel;
    portable: boolean;
    updateButton: ReactNode;
    onResetSettings: () => void;
}

const SettingsAbout = ({ t, appVersion, releaseChannel, portable, updateButton, onResetSettings }: SettingsAboutProps) => (
    <section className="settings-about" aria-label={t("settings_about")}>
        <header className="settings-about-header">
            <div className="settings-about-identity">
                <img className="settings-about-icon" src={appLogo} alt="TieZ Logo" />
                <div>
                    <h2>TieZ</h2>
                    <p className="settings-about-slogan">{t("slogan")}</p>
                </div>
            </div>
            <p className="settings-about-description">{t("about_description")}</p>
        </header>

        <div className="settings-about-version">
            <div className="settings-about-version-info">
                <span className="settings-about-caption">{t("about_version")}</span>
                <div className="settings-about-version-number">
                    <strong>{appVersion ? `v${appVersion}` : t("loading")}</strong>
                    {releaseChannel === "beta" && <span className="settings-version-badge beta">Beta</span>}
                    {portable && <span className="settings-version-badge portable">Portable</span>}
                </div>
            </div>
            {updateButton}
        </div>

        {!portable && <IdleUpdateSetting t={t} />}
        <BetaUpdatesSetting t={t} releaseChannel={releaseChannel} portable={portable} />

        <section className="settings-about-resources" aria-labelledby="settings-about-links-title">
            <h3 id="settings-about-links-title">{t("about_links")}</h3>
            <div className="settings-about-links">
                <button type="button" className="settings-about-link" onClick={() => void openUrl(FORK_REPO_URL)}>
                    <Globe size={18} aria-hidden="true" />
                    <span className="settings-about-link-text">
                        <strong>{t("fork_repository")}</strong>
                        <span>yequ172672/tiez-clipboard-yequfork</span>
                    </span>
                    <ExternalLink size={14} className="settings-about-link-end" aria-hidden="true" />
                </button>
                <button type="button" className="settings-about-link" onClick={() => void openUrl(ORIGINAL_AUTHOR_URL)}>
                    <Github size={18} aria-hidden="true" />
                    <span className="settings-about-link-text">
                        <strong>{t("original_author")}</strong>
                        <span>jimuzhe</span>
                    </span>
                    <ExternalLink size={14} className="settings-about-link-end" aria-hidden="true" />
                </button>
                <button type="button" className="settings-about-link" onClick={() => void openUrl(FORK_MAINTAINER_URL)}>
                    <Github size={18} aria-hidden="true" />
                    <span className="settings-about-link-text">
                        <strong>{t("fork_maintainer")}</strong>
                        <span>github.com/yequ172672</span>
                    </span>
                    <ExternalLink size={14} className="settings-about-link-end" aria-hidden="true" />
                </button>
                <button type="button" className="settings-about-link" onClick={() => void openUrl(FORK_FEEDBACK_URL)}>
                    <MessageSquare size={18} aria-hidden="true" />
                    <span className="settings-about-link-text">
                        <strong>{t("feedback")}</strong>
                        <span>GitHub Issues</span>
                    </span>
                    <ExternalLink size={14} className="settings-about-link-end" aria-hidden="true" />
                </button>
            </div>
        </section>

        <div className="settings-about-reset">
            <div>
                <h3>{t("reset_defaults")}</h3>
                <p>{t("about_reset_desc")}</p>
            </div>
            <button type="button" className="settings-action-button" onClick={onResetSettings}>
                <RotateCcw size={14} aria-hidden="true" />
                <span>{t("reset_defaults")}</span>
            </button>
        </div>
    </section>
);

export default SettingsAbout;
