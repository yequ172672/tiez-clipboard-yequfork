import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

type Translate = (key: string) => string;

function useForkSettings() {
    const [settings, setSettings] = useState<Record<string, string> | null>(null);
    const [saving, setSaving] = useState(false);
    const [error, setError] = useState(false);
    useEffect(() => {
        let current = true;
        invoke<Record<string, string>>("get_settings").then((result) => {
            if (current) setSettings(result);
        }).catch(() => { if (current) setError(true); });
        return () => { current = false; };
    }, []);
    const save = async (key: string, value: string) => {
        setSaving(true);
        setError(false);
        try {
            await invoke("save_setting", { key, value });
            setSettings((current) => ({ ...current, [key]: value }));
        } catch (err) {
            console.error(err);
            setError(true);
        } finally {
            setSaving(false);
        }
    };
    return { settings, save, disabled: saving || settings === null, error };
}

function Toggle({ label, hint, checked, disabled, change }: {
    label: string; hint: string; checked: boolean; disabled: boolean; change: (checked: boolean) => void;
}) {
    return (
        <div className="setting-item">
            <div className="item-label-group">
                <span className="item-label">{label}</span>
                <span className="hint">{hint}</span>
            </div>
            <label className="switch">
                <input className="cb" type="checkbox" aria-label={label} checked={checked}
                    disabled={disabled} onChange={(event) => change(event.target.checked)} />
                <div className="toggle"><div className="left" /><div className="right" /></div>
            </label>
        </div>
    );
}

export function IdleUpdateSetting({ t }: { t: Translate }) {
    const { settings, save, disabled, error } = useForkSettings();
    return (
        <>
            <Toggle label={t("idle_auto_update")} hint={t("idle_auto_update_hint")}
                checked={settings?.["app.idle_auto_update"] === "true"} disabled={disabled}
                change={(value) => void save("app.idle_auto_update", String(value))} />
            {error && <span className="hint" role="alert">{t("fork_settings_error")}</span>}
        </>
    );
}

const RETENTION_HOURS = [1, 6, 12, 24, 48, 72, 168, 720];

export function ImageRetentionSettings({ t }: { t: Translate }) {
    const { settings, save, disabled, error } = useForkSettings();
    const keepImages = settings?.["app.keep_images"] === "true";
    const hours = settings?.["app.image_retention_hours"] ?? "24";
    return (
        <>
            <Toggle label={t("keep_clipboard_images")} hint={t("keep_clipboard_images_hint")}
                checked={keepImages} disabled={disabled}
                change={(value) => void save("app.keep_images", String(value))} />
            {!keepImages && (
                <label className="setting-item is-child">
                    <div className="item-label-group">
                        <span className="item-label">{t("image_retention_hours")}</span>
                        <span className="hint">{t("image_retention_hours_hint")}</span>
                    </div>
                    <select className="select-input" value={hours} disabled={disabled}
                        onChange={(event) => void save("app.image_retention_hours", event.target.value)}>
                        {RETENTION_HOURS.map((hours) => (
                            <option key={hours} value={hours}>{t("image_retention_hour_count").replace("{hours}", String(hours))}</option>
                        ))}
                    </select>
                </label>
            )}
            {error && <span className="hint" role="alert">{t("fork_settings_error")}</span>}
        </>
    );
}
