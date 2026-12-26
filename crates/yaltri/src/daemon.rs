//! The long-lived tray process. Owns settings, the tray icon, global hotkeys
//! and the tool windows; every request arrives as a `Command`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Result;
use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui_kit::{AnyWindowHandle, App, BorrowAppContext, Entity, Global, QuitMode, WeakEntity};
use yaltri_apps::AppsProvider;
use yaltri_calc::CalcProvider;
use yaltri_color::{ColorHistory, Rgb};
use yaltri_core::paths::Paths;
use yaltri_core::{Command, History, MediaAction, SearchProvider, Settings, ToolId};
use yaltri_files::{FileIndexer, FilesProvider, Scope};
use yaltri_platform::CommandSender;
use yaltri_platform::hotkeys::{HotkeyError, Hotkeys};
use yaltri_platform::session::Session;
use yaltri_platform::tray::{self, Tray};

use crate::color_editor::ColorEditor;
use crate::update::{self, UpdateState};
use crate::{launcher, picker, settings_view};

pub struct Daemon {
    pub paths: Paths,
    pub session: Session,
    pub settings: Settings,
    /// Problem loading settings at startup, shown in the settings window.
    pub settings_warning: Option<String>,
    pub hotkey_errors: Vec<HotkeyError>,
    pub providers: Arc<Vec<Box<dyn SearchProvider>>>,
    pub history: Arc<Mutex<History>>,
    pub launcher_window: Option<AnyWindowHandle>,
    /// The settings window and its view (the window's root is a wrapper).
    pub settings_window: Option<(
        AnyWindowHandle,
        WeakEntity<crate::settings_view::SettingsView>,
    )>,
    /// One overlay per display while picking a color.
    pub picker_windows: Vec<AnyWindowHandle>,
    pub colors: ColorHistory,
    pub color_editor: Option<Entity<ColorEditor>>,
    pub color_editor_window: Option<AnyWindowHandle>,
    pub tx: CommandSender,
    tray: Option<Tray>,
    /// Last battery levels read, one per device that is on.
    pub battery: Vec<yaltri_platform::battery::Reading>,
    /// A tray icon per device in `battery`.
    battery_icons: Vec<(yaltri_platform::battery::DeviceKind, tray::BatteryIcon)>,
    /// True while `battery::refresh` reads the devices.
    pub battery_busy: bool,
    /// The devices have been read since the tool was switched on; until
    /// then an empty list means "still looking", not "none".
    pub battery_checked: bool,
    /// The card listing the levels, while it is up.
    pub battery_window: Option<AnyWindowHandle>,
    /// The card waits for a reading before it opens.
    pub battery_opening: bool,
    /// App theme the tray menu icons were drawn for.
    tray_apps_light: bool,
    hotkeys: Option<Hotkeys>,
    /// True while a shortcut is being recorded in settings.
    hotkeys_suspended: bool,
    /// Collapses a held media key's auto-repeat into one action.
    pub media_debounce: crate::media::Debounce,
    /// Where the updater stands (`update`).
    pub update: UpdateState,
    /// Version the user updated from this session (`None`: no update since
    /// the notes were last seen). Settings → About lists notes since then.
    pub whats_new_from: Option<String>,
    /// The tray shows "What's new" until it is clicked.
    pub whats_new_pending: bool,
    /// GNOME desktops: our shortcuts live there as custom shortcuts (see
    /// `gnome_keys`), plus the specs last applied. `None` elsewhere.
    #[cfg(target_os = "linux")]
    gnome: Option<(yaltri_platform::gnome_keys::GnomeKeys, Option<Vec<String>>)>,
    /// Other Wayland desktops: shortcuts through the desktop portal
    /// (`portal_keys`), plus the bindings last sent. `None` elsewhere.
    #[cfg(target_os = "linux")]
    portal: Option<(
        yaltri_platform::portal_keys::PortalKeys,
        Option<Vec<yaltri_platform::portal_keys::PortalBinding>>,
    )>,
    files: Option<(Scope, FileIndexer)>,
    apps: Option<Arc<AppsProvider>>,
}

impl Global for Daemon {}

/// One registered global shortcut. `id` is stable and unique even across
/// Media's several shortcuts (own play-pause/next/previous and captured
/// media keys); `tool` attributes errors; `command` is what a press runs.
struct HotkeyBinding {
    id: String,
    tool: ToolId,
    command: Command,
    spec: String,
}

const HOTKEY_RETRY: Duration = Duration::from_secs(20);
/// How often the tray checks the taskbar theme (no event for it).
const THEME_POLL: Duration = Duration::from_secs(5);
/// First automatic update check after start, then the interval between.
const UPDATE_FIRST_CHECK: Duration = Duration::from_secs(60);
const UPDATE_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

pub fn run(paths: Paths, session: Session, initial: Option<Command>) -> Result<()> {
    let first_run = !paths.settings_file().exists();
    let loaded = Settings::load(&paths.settings_file())?;
    if first_run {
        first_run_setup(&loaded.settings, &paths);
    }
    let (tx, mut rx) = mpsc::unbounded::<Command>();

    // Bind the IPC socket before the UI so a racing second instance sees us.
    yaltri_platform::ipc::serve(tx.clone())?;

    gpui_kit::application()
        .with_assets(crate::assets::YaltriAssets)
        // Tray app: GPUI's default on Windows/Linux quits when the last
        // window closes. Only `Command::Quit` may end the process.
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            crate::i18n::set_language(&loaded.settings.general.language);
            crate::theme::set_choice(crate::theme::ThemeChoice::from_key(
                &loaded.settings.general.theme,
            ));
            sync_theme(cx);

            let history = History::load(&paths.history_file());
            let colors = ColorHistory::load(&paths.colors_file());
            #[cfg(target_os = "linux")]
            let gnome = yaltri_platform::gnome_keys::available().then(|| {
                (
                    yaltri_platform::gnome_keys::GnomeKeys::load(paths.gnome_shortcuts_file()),
                    None,
                )
            });
            let mut daemon = Daemon {
                paths,
                session,
                settings: loaded.settings,
                settings_warning: loaded.recovered_from.map(|e| e.to_string()),
                hotkey_errors: Vec::new(),
                providers: Arc::new(Vec::new()),
                history: Arc::new(Mutex::new(history)),
                launcher_window: None,
                settings_window: None,
                picker_windows: Vec::new(),
                colors,
                color_editor: None,
                color_editor_window: None,
                tx: tx.clone(),
                tray: None,
                battery: Vec::new(),
                battery_icons: Vec::new(),
                battery_busy: false,
                battery_checked: false,
                battery_window: None,
                battery_opening: false,
                tray_apps_light: yaltri_platform::icon::apps_use_light_theme(),
                hotkeys: None,
                hotkeys_suspended: false,
                media_debounce: crate::media::Debounce::default(),
                update: UpdateState::Idle,
                whats_new_from: None,
                whats_new_pending: false,
                #[cfg(target_os = "linux")]
                gnome,
                #[cfg(target_os = "linux")]
                portal: None,
                files: None,
                apps: None,
            };
            daemon.check_whats_new();
            daemon.start_platform_services(cx);
            daemon.rebuild_search();
            cx.set_global(daemon);

            if let Some(cmd) = initial {
                handle(cmd, cx);
            }

            // A shortcut held by another program (e.g. PowerToys) becomes
            // ours as soon as that program lets it go.
            cx.spawn(async move |cx| {
                loop {
                    cx.background_executor().timer(HOTKEY_RETRY).await;
                    cx.update(|cx| {
                        cx.update_global::<Daemon, _>(|d, cx| d.retry_failed_hotkeys(cx))
                    });
                }
            })
            .detach();

            cx.spawn(async move |cx| {
                loop {
                    cx.background_executor().timer(THEME_POLL).await;
                    cx.update(|cx| cx.global_mut::<Daemon>().refresh_tray_theme());
                }
            })
            .detach();

            cx.spawn(async move |cx| {
                loop {
                    cx.update(crate::battery::refresh);
                    cx.background_executor().timer(crate::battery::POLL).await;
                }
            })
            .detach();

            cx.background_executor()
                .spawn(async { update::remove_old_downloads() })
                .detach();
            cx.spawn(async move |cx| {
                cx.background_executor().timer(UPDATE_FIRST_CHECK).await;
                loop {
                    cx.update(|cx| {
                        if cx.global::<Daemon>().settings.general.check_updates {
                            check_update(cx);
                        }
                    });
                    cx.background_executor().timer(UPDATE_INTERVAL).await;
                }
            })
            .detach();

            cx.spawn(async move |cx| {
                while let Some(cmd) = rx.next().await {
                    cx.update(|cx| handle(cmd, cx));
                }
            })
            .detach();
        });
    Ok(())
}

impl Daemon {
    /// Tray + hotkeys. Both must be created on the main thread (Windows).
    fn start_platform_services(&mut self, cx: &mut App) {
        // Lets the dock, app grid and System Monitor find our icon.
        #[cfg(target_os = "linux")]
        match yaltri_platform::autostart::install_app_entry(include_str!(
            "../../../assets/brand/app-icon.svg"
        )) {
            // Installed again after `yaltri uninstall` kept the settings: that
            // removed the startup entry too, so first-run setup will not run.
            Ok(true)
                if self.settings.general.start_with_system
                    && !yaltri_platform::autostart::is_enabled() =>
            {
                if let Err(e) = yaltri_platform::autostart::set_enabled(true) {
                    tracing::warn!("enabling autostart failed: {e:#}");
                }
            }
            Ok(_) => {}
            Err(e) => tracing::warn!("installing the application entry failed: {e:#}"),
        }
        match Tray::spawn(self.tx.clone(), self.tray_menu()) {
            Ok(t) => self.tray = Some(t),
            Err(e) => tracing::error!("tray unavailable: {e:#}"),
        }
        if self.uses_gnome_shortcuts() {
            tracing::info!("shortcuts go through GNOME custom shortcuts");
        } else if self.session == Session::WaylandLayerShell {
            #[cfg(target_os = "linux")]
            {
                tracing::info!("shortcuts go through the desktop's global shortcuts portal");
                self.portal = Some((
                    yaltri_platform::portal_keys::PortalKeys::start(self.tx.clone()),
                    None,
                ));
            }
        } else if self.session.supports_global_hotkeys() {
            match Hotkeys::new(self.tx.clone()) {
                Ok(h) => self.hotkeys = Some(h),
                Err(e) => tracing::error!("{e:#}"),
            }
        } else {
            tracing::info!(
                "no global hotkey support in this session; bind `yaltri toggle <tool>` in the desktop settings"
            );
        }
        self.apply_hotkeys(cx);
    }

    /// Search · Color picker · Settings, separator, Quit.
    fn tray_menu(&self) -> Vec<Option<tray::MenuEntry>> {
        use crate::i18n::t;
        let entry = |label: &str, command: Command, icon: &str, shortcut: Option<String>| {
            Some(tray::MenuEntry {
                label: label.to_owned(),
                command,
                icon_svg: crate::assets::svg(&format!("icons/{icon}.svg")),
                shortcut,
            })
        };
        let mut items: Vec<Option<tray::MenuEntry>> = Vec::new();
        let ready = match &self.update {
            UpdateState::Ready { release, .. } => Some(release.version.as_str()),
            _ => None,
        };
        let head = menu_head(ready.is_some(), self.whats_new_pending);
        for command in &head {
            let (label, icon) = match command {
                Command::Update => (
                    crate::i18n::tf("tray.update", &[("version", ready.unwrap_or_default())]),
                    "download",
                ),
                _ => (
                    crate::i18n::tf("tray.whats_new", &[("version", update::VERSION)]),
                    "scroll-text",
                ),
            };
            items.push(entry(&label, *command, icon, None));
        }
        if !head.is_empty() {
            items.push(None);
        }
        items.extend(
            ToolId::ALL
                .into_iter()
                .filter(|t| self.settings.is_enabled(*t) && is_implemented(*t))
                .map(|tool| {
                    let icon = match tool {
                        ToolId::Launcher => "search",
                        ToolId::Picker => "pipette",
                        // Has its own tray icons.
                        ToolId::Battery => return None,
                        // No window to toggle from the tray; runs through shortcuts.
                        ToolId::Media => return None,
                    };
                    let spec = self.settings.hotkey(tool);
                    let shortcut = (!spec.is_empty()
                        && (self.session.supports_global_hotkeys()
                            || self.uses_gnome_shortcuts()
                            || self.uses_portal_shortcuts()))
                    .then(|| yaltri_platform::keys::display_parts(spec).join("+"));
                    entry(
                        crate::settings_view::tool_name(tool),
                        Command::Toggle(tool),
                        icon,
                        shortcut,
                    )
                }),
        );
        items.push(entry(
            t("tray.settings"),
            Command::Settings,
            "settings",
            None,
        ));
        items.push(None);
        items.push(entry(t("tray.quit"), Command::Quit, "power", None));
        items
    }

    /// Follows taskbar/app theme changes in the tray icon and menu.
    fn refresh_tray_theme(&mut self) {
        let apps_light = yaltri_platform::icon::apps_use_light_theme();
        let menu = (apps_light != self.tray_apps_light).then(|| self.tray_menu());
        self.tray_apps_light = apps_light;
        for (_, icon) in &mut self.battery_icons {
            if let Err(e) = icon.refresh_theme() {
                tracing::warn!("updating battery icon failed: {e:#}");
            }
        }
        if let Some(tray) = self.tray.as_mut() {
            if let Err(e) = tray.refresh_theme() {
                tracing::warn!("updating tray icon failed: {e:#}");
            }
            if let Some(menu) = menu
                && let Err(e) = tray.set_menu(menu)
            {
                tracing::warn!("updating tray menu failed: {e:#}");
            }
        }
    }

    /// Shows `readings` in the tray: each device's icon updated and shown,
    /// the others hidden. The icons are made once, all of them in a fixed
    /// order, and never dropped (see `tray::BatteryIcon`). Main thread only
    /// (Windows tray).
    pub fn set_battery(&mut self, readings: Vec<yaltri_platform::battery::Reading>) {
        use yaltri_platform::battery::DeviceKind;
        if self.battery_icons.is_empty() && !readings.is_empty() {
            for kind in DeviceKind::ALL {
                match tray::BatteryIcon::spawn(
                    self.tx.clone(),
                    kind,
                    crate::battery::placeholder(kind),
                ) {
                    Ok(icon) => self.battery_icons.push((kind, icon)),
                    Err(e) => tracing::warn!("adding battery icon failed: {e:#}"),
                }
            }
        }
        for (kind, icon) in &mut self.battery_icons {
            let result = match readings.iter().find(|r| r.kind == *kind) {
                Some(r) => icon
                    .set(crate::battery::badge(r))
                    .and_then(|()| icon.set_visible(true)),
                None => icon.set_visible(false),
            };
            if let Err(e) = result {
                tracing::warn!("updating battery icon failed: {e:#}");
            }
        }
        self.battery = readings;
    }

    /// Releases every global hotkey (while a shortcut is being recorded, so
    /// the keys reach the recorder) or restores them from settings.
    pub fn set_hotkeys_suspended(&mut self, suspended: bool, cx: &mut App) {
        self.hotkeys_suspended = suspended;
        if suspended {
            if let Some(hotkeys) = self.hotkeys.as_mut() {
                hotkeys.apply(&[]);
            }
            #[cfg(target_os = "linux")]
            self.apply_portal_shortcuts(&[]);
        } else {
            self.apply_hotkeys(cx);
        }
    }

    /// Other Wayland desktops: shortcuts go through the desktop portal.
    fn uses_portal_shortcuts(&self) -> bool {
        #[cfg(target_os = "linux")]
        return self.portal.is_some();
        #[cfg(not(target_os = "linux"))]
        false
    }

    /// GNOME: shortcuts are GNOME custom shortcuts, not our own grabs.
    fn uses_gnome_shortcuts(&self) -> bool {
        #[cfg(target_os = "linux")]
        return self.gnome.is_some();
        #[cfg(not(target_os = "linux"))]
        false
    }

    fn apply_hotkeys(&mut self, cx: &mut App) {
        let bindings = self.hotkey_bindings();
        #[cfg(target_os = "linux")]
        if let Some(errors) = self.apply_gnome_shortcuts(&bindings, cx) {
            self.set_hotkey_errors(errors);
            return;
        }
        #[cfg(target_os = "linux")]
        if self.apply_portal_shortcuts(&bindings) {
            return;
        }
        let Some(hotkeys) = self.hotkeys.as_mut() else {
            return;
        };
        let pairs: Vec<(ToolId, Command, String)> = bindings
            .iter()
            .map(|b| (b.tool, b.command, b.spec.clone()))
            .collect();
        let errors = hotkeys.apply(&pairs);
        self.set_hotkey_errors(errors);
    }

    /// Every active shortcut: each enabled tool's own shortcut running its
    /// command, plus Media's play-pause/next/previous shortcuts and, when
    /// capture is on, the physical media keys — each with a stable, unique id.
    fn hotkey_bindings(&self) -> Vec<HotkeyBinding> {
        let mut out = Vec::new();
        for tool in ToolId::ALL
            .into_iter()
            .filter(|t| self.settings.is_enabled(*t) && is_implemented(*t))
        {
            if tool == ToolId::Media {
                let m = &self.settings.media;
                let own = [
                    (MediaAction::PlayPause, m.hotkey.as_str()),
                    (MediaAction::Next, m.next_hotkey.as_str()),
                    (MediaAction::Previous, m.prev_hotkey.as_str()),
                ];
                for (action, spec) in own {
                    if !spec.trim().is_empty() {
                        out.push(HotkeyBinding {
                            id: format!("media-{}", action.as_str()),
                            tool,
                            command: Command::Media(action),
                            spec: spec.to_owned(),
                        });
                    }
                }
                if m.capture_media_keys {
                    for action in [
                        MediaAction::PlayPause,
                        MediaAction::Next,
                        MediaAction::Previous,
                    ] {
                        out.push(HotkeyBinding {
                            id: format!("media-capture-{}", action.as_str()),
                            tool,
                            command: Command::Media(action),
                            spec: yaltri_platform::media::spec_for(action).to_owned(),
                        });
                    }
                }
            } else {
                let spec = self.settings.hotkey(tool);
                if !spec.trim().is_empty() {
                    out.push(HotkeyBinding {
                        id: tool.to_string(),
                        tool,
                        command: Command::Toggle(tool),
                        spec: spec.to_owned(),
                    });
                }
            }
        }
        out
    }

    /// GNOME: frees `bindings` from GNOME's own shortcuts and sets them up as
    /// custom shortcuts running `yaltri <command>`. `None` off GNOME.
    #[cfg(target_os = "linux")]
    fn apply_gnome_shortcuts(
        &mut self,
        bindings: &[HotkeyBinding],
        cx: &mut App,
    ) -> Option<Vec<HotkeyError>> {
        let (gnome, applied) = self.gnome.as_mut()?;
        let specs: Vec<String> = bindings.iter().map(|b| b.spec.clone()).collect();
        if applied.as_ref() == Some(&specs) {
            return Some(self.hotkey_errors.clone());
        }
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "yaltri".into());
        let exe = if exe.contains([' ', '\'', '"']) {
            format!("'{}'", exe.replace('\'', "'\\''"))
        } else {
            exe
        };
        let gnome_bindings: Vec<_> = bindings
            .iter()
            .map(|b| yaltri_platform::gnome_keys::Binding {
                id: b.id.clone(),
                name: format!("Yaltri: {}", crate::settings_view::tool_name(b.tool)),
                spec: b.spec.clone(),
                command: format!("{exe} {}", b.command),
            })
            .collect();
        // Bind now (fast); give the freed keys back after the delay off the UI
        // thread, so toggling a tool on/off does not block on the wait.
        let failed = gnome.apply_bind_only(&gnome_bindings);
        let generation = gnome.giveback_generation();
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(yaltri_platform::gnome_keys::GIVE_BACK_DELAY)
                .await;
            cx.update(|cx| {
                if let Some((gnome, _)) = cx.global_mut::<Daemon>().gnome.as_mut() {
                    gnome.give_back_deferred(generation);
                }
            });
        })
        .detach();
        let errors: Vec<HotkeyError> = bindings
            .iter()
            .filter(|b| failed.contains(&b.id))
            .map(|b| HotkeyError {
                tool: b.tool,
                kind: yaltri_platform::hotkeys::HotkeyErrorKind::InUse,
            })
            .collect();
        // Failures are retried by `retry_failed_hotkeys`.
        *applied = errors.is_empty().then_some(specs);
        Some(errors)
    }

    /// Other Wayland desktops: sends `bindings` to the desktop portal when
    /// they changed (the desktop may ask the user to approve them). `false`
    /// when the portal is not in use.
    #[cfg(target_os = "linux")]
    fn apply_portal_shortcuts(&mut self, bindings: &[HotkeyBinding]) -> bool {
        let suspended = self.hotkeys_suspended;
        let Some((portal, applied)) = self.portal.as_mut() else {
            return false;
        };
        let wanted: Vec<_> = if suspended {
            Vec::new()
        } else {
            bindings
                .iter()
                .map(|b| yaltri_platform::portal_keys::PortalBinding {
                    id: b.id.clone(),
                    description: format!("Yaltri: {}", crate::settings_view::tool_name(b.tool)),
                    spec: b.spec.clone(),
                    command: b.command,
                })
                .collect()
        };
        if applied.as_ref() != Some(&wanted) {
            portal.apply(wanted.clone());
            *applied = Some(wanted);
        }
        true
    }

    fn set_hotkey_errors(&mut self, errors: Vec<HotkeyError>) {
        if errors != self.hotkey_errors {
            for e in &errors {
                tracing::warn!(tool = %e.tool, kind = ?e.kind, "shortcut problem");
            }
            if errors.is_empty() {
                tracing::info!("all shortcuts active");
            }
        }
        self.hotkey_errors = errors;
    }

    fn retry_failed_hotkeys(&mut self, cx: &mut App) {
        if self.hotkeys_suspended || self.hotkey_errors.is_empty() {
            return;
        }
        self.apply_hotkeys(cx);
    }

    /// Startup: compares the last version whose notes were seen with this one.
    fn check_whats_new(&mut self) {
        let last_seen = self.settings.general.last_seen_version.clone();
        match crate::notes::startup(&last_seen, update::VERSION) {
            crate::notes::Startup::Updated { from } => {
                self.whats_new_from = Some(from);
                self.whats_new_pending = true;
            }
            crate::notes::Startup::Same => {}
            crate::notes::Startup::Fresh | crate::notes::Startup::Downgraded => {
                self.settings.general.last_seen_version = update::VERSION.to_owned();
                if let Err(e) = self.settings.save(&self.paths.settings_file()) {
                    tracing::warn!("saving the seen version failed: {e:#}");
                }
            }
        }
    }

    /// The user opened What's new: drop the tray item and remember it.
    fn mark_whats_new_seen(&mut self, cx: &mut App) {
        self.whats_new_pending = false;
        if self.settings.general.last_seen_version != update::VERSION {
            let mut settings = self.settings.clone();
            settings.general.last_seen_version = update::VERSION.to_owned();
            if let Err(e) = self.update_settings(settings, cx) {
                tracing::warn!("saving the seen version failed: {e:#}");
            }
        }
        self.refresh_tray_menu();
    }

    fn refresh_tray_menu(&mut self) {
        let menu = self.tray_menu();
        if let Some(tray) = self.tray.as_mut()
            && let Err(e) = tray.set_menu(menu)
        {
            tracing::warn!("updating tray menu failed: {e:#}");
        }
    }

    /// Persists `settings` and re-applies everything that depends on them.
    pub fn update_settings(&mut self, settings: Settings, cx: &mut App) -> Result<()> {
        settings.save(&self.paths.settings_file())?;
        if settings.games != self.settings.games
            && let Some(apps) = &self.apps
        {
            apps.set_games(settings.games.clone());
        }
        if settings.general.language != self.settings.general.language {
            crate::i18n::set_language(&settings.general.language);
        }
        if settings.general.theme != self.settings.general.theme {
            crate::theme::set_choice(crate::theme::ThemeChoice::from_key(&settings.general.theme));
        }
        let battery_off = !settings.battery.enabled;
        self.settings = settings;
        self.settings_warning = None;
        if battery_off {
            self.battery_checked = false;
            self.set_battery(Vec::new());
        }
        self.apply_hotkeys(cx);
        self.rebuild_search();
        let menu = self.tray_menu();
        if let Some(tray) = self.tray.as_mut() {
            tray.set_menu(menu)?;
        }
        Ok(())
    }
}

impl Daemon {
    /// (Re)creates search sources to match settings. The file indexer is only
    /// restarted when its scope changed; the apps provider is kept once started.
    /// Stops the file indexer off the UI thread. Dropping it waits (up to a
    /// few seconds) for its final snapshot save, which would freeze the
    /// settings window when the Files source is switched off. The snapshot
    /// is written to a temp file and renamed, so a new indexer starting
    /// meanwhile reads either the old or the new file, never a partial one.
    fn stop_file_indexer(&mut self) {
        if let Some((_, indexer)) = self.files.take() {
            // If the thread cannot start, the closure (and the indexer) is
            // dropped right here instead: the old, blocking behaviour.
            let _ = std::thread::Builder::new()
                .name("yaltri-index-stop".into())
                .spawn(move || drop(indexer));
        }
    }

    fn rebuild_search(&mut self) {
        let files = self.settings.files.clone();
        if files.files_enabled {
            let scope = Scope::from_settings(&files);
            if self.files.as_ref().map(|(s, _)| s) != Some(&scope) {
                self.stop_file_indexer();
                tracing::info!(roots = ?scope.roots, "starting file indexer");
                let indexer = FileIndexer::start(scope.clone(), self.paths.file_index());
                self.files = Some((scope, indexer));
            }
        } else {
            self.stop_file_indexer();
        }
        if files.apps_enabled && self.apps.is_none() {
            self.apps = Some(Arc::new(AppsProvider::start(
                self.paths.data_dir.join("icons"),
                self.settings.games.clone(),
            )));
        }

        let mut providers: Vec<Box<dyn SearchProvider>> = vec![Box::new(CalcProvider::new())];
        if files.apps_enabled
            && let Some(apps) = &self.apps
        {
            providers.push(Box::new(apps.clone()));
        }
        if let Some((_, indexer)) = &self.files {
            providers.push(Box::new(FilesProvider::new(indexer)));
        }
        self.providers = Arc::new(providers);
    }

    /// Games found per launcher (empty while apps are off or still loading).
    pub fn game_counts(&self) -> std::collections::HashMap<yaltri_apps::games::Launcher, usize> {
        self.apps
            .as_ref()
            .map(|a| a.game_counts())
            .unwrap_or_default()
    }

    pub fn index_status(&self) -> Option<yaltri_files::Status> {
        self.files.as_ref().map(|(_, i)| i.status())
    }

    /// Rediscovers apps and rescans indexed files.
    pub fn rescan(&self) {
        if let Some(apps) = &self.apps {
            apps.rescan();
        }
        if let Some((_, indexer)) = &self.files {
            indexer.rescan();
        }
    }

    pub fn record_color(&mut self, color: Rgb) {
        self.colors.push(color);
        if let Err(e) = self.colors.save(&self.paths.colors_file()) {
            tracing::warn!("saving colors failed: {e:#}");
        }
    }

    pub fn forget_color(&mut self, color: Rgb) {
        self.colors.remove(color);
        if let Err(e) = self.colors.save(&self.paths.colors_file()) {
            tracing::warn!("saving colors failed: {e:#}");
        }
        self.save_colors();
    }

    pub fn clear_colors(&mut self) {
        self.colors.clear();
        self.save_colors();
    }

    fn save_colors(&self) {}

    /// Remembers that the user opened `key`, for ranking.
    pub fn record_use(&self, key: &str) {
        let mut history = self.history.lock().unwrap();
        history.record(key);
        if let Err(e) = history.save(&self.paths.history_file()) {
            tracing::warn!("saving history failed: {e:#}");
        }
    }
}

/// First start (no settings file yet): apply defaults that live outside the
/// settings file, then write the file so this runs only once.
fn first_run_setup(settings: &Settings, paths: &Paths) {
    if settings.general.start_with_system
        && let Err(e) = yaltri_platform::autostart::set_enabled(true)
    {
        tracing::warn!("enabling autostart failed: {e:#}");
    }
    if let Err(e) = settings.save(&paths.settings_file()) {
        tracing::warn!("writing default settings failed: {e:#}");
    }
}

/// Tools that have a UI. All of them, for now; new tools start here as false.
pub fn is_implemented(tool: ToolId) -> bool {
    matches!(
        tool,
        ToolId::Launcher | ToolId::Picker | ToolId::Battery | ToolId::Media
    )
}

/// Light/dark from the OS. Re-read before every command (each one opens or
/// closes a window), so a theme change in system settings is picked up.
fn sync_theme(cx: &mut App) {
    crate::theme::sync_components(cx);
}

fn handle(cmd: Command, cx: &mut App) {
    tracing::debug!(%cmd, "command");
    sync_theme(cx);
    match cmd {
        Command::Toggle(ToolId::Launcher) => {
            if cx.global::<Daemon>().settings.launcher.enabled {
                launcher::toggle(cx);
            }
        }
        Command::Toggle(ToolId::Picker) => {
            if cx.global::<Daemon>().settings.picker.enabled {
                picker::toggle(cx);
            }
        }
        Command::Toggle(ToolId::Battery) => {
            if cx.global::<Daemon>().settings.battery.enabled {
                crate::battery::toggle(cx);
            }
        }
        // Media has no window to toggle; a stray toggle is a no-op.
        Command::Toggle(ToolId::Media) => {}
        Command::Media(action) => crate::media::handle(action, cx),
        Command::Settings => settings_view::open(cx),
        Command::WhatsNew => {
            settings_view::open_at(Some(settings_view::Section::About), cx);
            cx.update_global::<Daemon, _>(|daemon, cx| daemon.mark_whats_new_seen(cx));
        }
        Command::Update => match cx.global::<Daemon>().update.clone() {
            UpdateState::Ready { release, file } => match update::install(&file) {
                Ok(()) => {
                    tracing::info!(version = release.version, "installing update, restarting");
                    handle(Command::Quit, cx);
                }
                Err(e) => {
                    tracing::warn!("installing update failed: {e:#}");
                    set_update_state(UpdateState::Failed, cx);
                }
            },
            UpdateState::Available(_) => {
                let _ = open::that_detached(update::RELEASES_URL);
            }
            _ => check_update(cx),
        },
        Command::Quit => {
            tracing::info!("quit requested");
            #[cfg(target_os = "linux")]
            if let Some((gnome, _)) = cx.global_mut::<Daemon>().gnome.as_mut() {
                gnome.restore_all();
            }
            cx.quit();
        }
    }
}

/// Looks for a newer release and, when this copy can install it, downloads
/// it in the background; "Install update" then appears in the tray and
/// Settings. Does nothing while a check or download is running or an update
/// is waiting.
pub fn check_update(cx: &mut App) {
    if matches!(
        cx.global::<Daemon>().update,
        UpdateState::Checking | UpdateState::Downloading(_) | UpdateState::Ready { .. }
    ) {
        return;
    }
    set_update_state(UpdateState::Checking, cx);
    let check = cx.background_executor().spawn(async { update::check() });
    cx.spawn(async move |cx| {
        let next = match check.await {
            Ok(None) => UpdateState::UpToDate,
            Ok(Some(release)) if update::can_install() => UpdateState::Downloading(release),
            Ok(Some(release)) => UpdateState::Available(release),
            Err(e) => {
                tracing::warn!("update check failed: {e:#}");
                UpdateState::Failed
            }
        };
        let to_download = match &next {
            UpdateState::Downloading(release) => Some(release.clone()),
            _ => None,
        };
        cx.update(|cx| set_update_state(next, cx));
        let Some(release) = to_download else { return };
        tracing::info!(version = release.version, "downloading update");
        let job = release.clone();
        let file = cx
            .background_executor()
            .spawn(async move { update::download(&job) })
            .await;
        let next = match file {
            Ok(file) => {
                tracing::info!(version = release.version, file = %file.display(), "update ready");
                UpdateState::Ready { release, file }
            }
            Err(e) => {
                tracing::warn!("downloading update failed: {e:#}");
                UpdateState::Failed
            }
        };
        cx.update(|cx| set_update_state(next, cx));
    })
    .detach();
}

fn set_update_state(state: UpdateState, cx: &mut App) {
    let daemon = cx.global_mut::<Daemon>();
    let tray_changes = matches!(state, UpdateState::Ready { .. })
        != matches!(daemon.update, UpdateState::Ready { .. });
    daemon.update = state;
    if tray_changes {
        let menu = daemon.tray_menu();
        if let Some(tray) = daemon.tray.as_mut()
            && let Err(e) = tray.set_menu(menu)
        {
            tracing::warn!("updating tray menu failed: {e:#}");
        }
    }
}

/// What goes above the tools in the tray menu, in order: Install first,
/// since it is the one that does something.
fn menu_head(update_ready: bool, whats_new: bool) -> Vec<Command> {
    let mut head = Vec::new();
    if update_ready {
        head.push(Command::Update);
    }
    if whats_new {
        head.push(Command::WhatsNew);
    }
    head
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_head_orders_install_first() {
        assert_eq!(
            menu_head(true, true),
            vec![Command::Update, Command::WhatsNew]
        );
        assert_eq!(menu_head(false, true), vec![Command::WhatsNew]);
        assert_eq!(menu_head(true, false), vec![Command::Update]);
        assert!(menu_head(false, false).is_empty());
    }
}
