#[cfg(any(target_os = "windows", target_os = "macos"))]
mod native {
    use std::time::{Duration, Instant};
    use tauri::{AppHandle, Manager};
    use tauri_plugin_updater::UpdaterExt;

    use crate::database::DbState;
    use crate::infrastructure::repository::settings_repo::SettingsRepository;

    const IDLE_THRESHOLD: Duration = Duration::from_secs(60 * 60);
    const CHECK_INTERVAL: Duration = Duration::from_secs(60 * 60);
    const POLL_INTERVAL: Duration = Duration::from_secs(60);

    #[cfg(target_os = "windows")]
    fn system_idle() -> Option<Duration> {
        use windows::Win32::System::SystemInformation::GetTickCount;
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

        let mut input = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            GetLastInputInfo(&mut input).as_bool().then(|| {
                Duration::from_millis(GetTickCount().wrapping_sub(input.dwTime) as u64)
            })
        }
    }

    #[cfg(target_os = "macos")]
    fn system_idle() -> Option<Duration> {
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGEventSourceSecondsSinceLastEventType(state_id: i32, event_type: u32) -> f64;
        }
        let seconds = unsafe { CGEventSourceSecondsSinceLastEventType(0, u32::MAX) };
        Duration::try_from_secs_f64(seconds).ok()
    }

    fn enabled(app: &AppHandle) -> bool {
        app.state::<DbState>().settings_repo.get("app.idle_auto_update")
            .ok().flatten().as_deref() == Some("true")
    }

    fn is_idle() -> bool {
        system_idle().is_some_and(|idle| idle >= IDLE_THRESHOLD)
    }

    async fn check_and_install(app: &AppHandle) -> Result<(), tauri_plugin_updater::Error> {
        let updater = app.updater_builder()
            .timeout(Duration::from_secs(45))
            .header("Cache-Control", "no-cache")?
            .build()?;
        let Some(update) = updater.check().await? else {
            return Ok(());
        };
        if !enabled(app) || !is_idle() {
            return Ok(());
        }
        let bytes = update.download(|_, _| {}, || {}).await?;
        if enabled(app) && is_idle() {
            update.install(bytes)?;
            #[cfg(target_os = "macos")]
            app.restart();
        }
        Ok(())
    }

    pub fn start(app: AppHandle) {
        if cfg!(feature = "portable") {
            return;
        }
        tauri::async_runtime::spawn(async move {
            let mut last_check: Option<Instant> = None;
            loop {
                tokio::time::sleep(POLL_INTERVAL).await;
                if !enabled(&app) || !is_idle() {
                    last_check = None;
                    continue;
                }
                if last_check.is_some_and(|time| time.elapsed() < CHECK_INTERVAL) {
                    continue;
                }
                last_check = Some(Instant::now());
                if let Err(error) = check_and_install(&app).await {
                    eprintln!("Idle updater: {error}");
                }
            }
        });
    }
}

pub fn start(app: tauri::AppHandle) {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    native::start(app);
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let _ = app;
}
