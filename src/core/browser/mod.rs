pub const NEW_TAB_ADDRESS: &str = "elite://newtab";
pub const SETTINGS_ADDRESS: &str = "elite://settings";
pub const HISTORY_ADDRESS: &str = "elite://history";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadInfo {
    pub id: u64,
    pub name: String,
    pub path: String,
    pub url: String,
    pub received: u64,
    pub total: Option<u64>,
    // 0 = in progress, 1 = interrupted, 2 = completed
    pub state: u8,
}

fn localized_html(template: &str) -> String {
    template
        .replace("__THEME_CSS__", include_str!("../../ui/theme.css"))
        .replace("__THEME_COLOR__", &crate::state::theme_color())
        .replace("__THEME__", crate::state::preferences().theme.code())
        .replace("__I18N__", include_str!("../../ui/i18n.js"))
        .replace("__SITE_ICONS__", include_str!("../../ui/site_icons.js"))
        .replace("__TAB_RENDERER__", include_str!("../../ui/tab_renderer.js"))
        .replace("__LANG__", crate::state::preferences().language.code())
        .replace("__TAB_MODE__", crate::state::preferences().tab_mode.code())
}

#[derive(Debug)]
pub enum UserEvent {
    PageLoadFinished(usize),
    SetTheme(crate::state::Theme),
    SetThemeColor(String),
    SetHomeBackground(String),
    SetSaveHistory(bool),
    OpenHistoryPage,
    ClearHistory(usize),
    DeleteHistory {
        tab_id: usize,
        url: String,
        visited: u64,
    },
    OpenHistory(usize),
    PageDiscardEligibility(usize, bool),
    InternalTabInteracted(usize),
    #[cfg(feature = "benchmark")]
    BenchmarkMark(String, std::time::Instant),
    PageFullscreen {
        tab_id: usize,
        enabled: bool,
    },
    FullscreenActivity,
    FullscreenControl(String),
    FullscreenState {
        tab_id: usize,
        json: String,
    },
    SetFocusTunnel(bool),
    SetGestureNavigation(bool),
    ToggleFocusTunnel,
    NavigationOptionsReady {
        tab_id: usize,
    },
    ResourceDetails(bool),
    ResourceUpdate(crate::resources::Sample),
    ToggleDownloads,
    DownloadUpdated(DownloadInfo),
    CancelDownload(u64),
    ShowDownloadFolder(u64),
    ClearFinishedDownloads,
    DownloadsPanelReady,
    ShortcutsChanged(String),
    AddTabShortcut(usize),
    SetShowAdd(bool),
    SetCloseAllShortcut(bool),
    SetToolbarCustomization(bool),
    ToolbarLayout {
        top: u32,
        gap: u32,
        save: bool,
    },
    SetSearchWidth(u32),
    CloseAllTabs,
    ConfirmCloseAllTabs(bool),
    SetLanguage(crate::state::Language),
    SetTabMode(crate::state::TabMode),
    TabPanelMove(i32, i32),
    TabPanelResize(String, i32, i32),
    TabPanelCollapse,
    TabPanelToggle,
    TabPanelContext(Option<u32>),
    ToggleSettingsPanel,
    CloseSettingsPanel,
    ToolbarReady,
    ClearBrowsingData {
        tab_id: usize,
    },
    BrowsingDataCleared {
        tab_id: usize,
        success: bool,
        all: bool,
    },
    Navigate(String),
    Back,
    Forward,
    Reload,
    NewTab(String),
    NewBackgroundTab(String),
    CloseTab(usize),
    ToggleKeepAwake(usize),
    SwitchTab(usize),
    SwitchRelative(i8),
    SwitchLastTab,
    FocusAddress,
    MinimizeWindow,
    ToggleMaximizeWindow,
    CloseWindow,
    DragWindow,
    PageReady {
        tab_id: usize,
    },
    MemoryUpdate {
        tab_id: usize,
        bytes: u64,
        limit: Option<u64>,
    },
    ProcessMemoryUpdate {
        tab_id: usize,
        bytes: u64,
    },
    AddressChanged {
        tab_id: usize,
        address: String,
    },
    NavigationStarted {
        tab_id: usize,
        address: String,
    },
    IconChanged {
        tab_id: usize,
        icon: String,
    },
    TitleChanged {
        tab_id: usize,
        title: String,
    },
}

mod downloads;
mod layout;
mod memory;
mod page;
mod panels;
mod toolbar;

pub use downloads::*;
pub use layout::*;
pub use memory::*;
pub use page::*;
pub use panels::*;
pub use toolbar::*;
