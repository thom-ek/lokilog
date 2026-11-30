//! macOS application menu. Labels come from the frontend so the menu follows the UI language.
//! Windows has no app menu bar here; the UI offers the same actions via buttons and Ctrl shortcuts.

use serde::Deserialize;
use tauri::menu::{AboutMetadataBuilder, Menu, MenuItemBuilder, PredefinedMenuItem, SubmenuBuilder};
use tauri::{AppHandle, Runtime};

/// Menu item ids forwarded to the frontend as `menu` events.
pub const SETTINGS: &str = "settings";
pub const CONNECTIONS: &str = "connections";
pub const NEW_CONNECTION: &str = "new-connection";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MenuLabels {
    pub about: String,
    pub settings: String,
    pub connections: String,
    pub services: String,
    pub hide: String,
    pub hide_others: String,
    pub show_all: String,
    pub quit: String,
    pub file: String,
    pub new_connection: String,
    pub edit: String,
    pub undo: String,
    pub redo: String,
    pub cut: String,
    pub copy: String,
    pub paste: String,
    pub select_all: String,
    pub view: String,
    pub fullscreen: String,
    pub window: String,
    pub minimize: String,
    pub zoom: String,
    pub close: String,
    pub bring_all_to_front: String,
}

impl Default for MenuLabels {
    /// English labels, used until the frontend sends translated ones.
    fn default() -> Self {
        let s = |v: &str| v.to_string();
        Self {
            about: s("About LokiLog"),
            settings: s("Settings…"),
            connections: s("Connections…"),
            services: s("Services"),
            hide: s("Hide LokiLog"),
            hide_others: s("Hide Others"),
            show_all: s("Show All"),
            quit: s("Quit LokiLog"),
            file: s("File"),
            new_connection: s("New Connection…"),
            edit: s("Edit"),
            undo: s("Undo"),
            redo: s("Redo"),
            cut: s("Cut"),
            copy: s("Copy"),
            paste: s("Paste"),
            select_all: s("Select All"),
            view: s("View"),
            fullscreen: s("Enter Full Screen"),
            window: s("Window"),
            minimize: s("Minimize"),
            zoom: s("Zoom"),
            close: s("Close Window"),
            bring_all_to_front: s("Bring All to Front"),
        }
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // the app menu is macOS-only
pub fn build<R: Runtime>(app: &AppHandle<R>, l: &MenuLabels) -> tauri::Result<Menu<R>> {
    let settings = MenuItemBuilder::with_id(SETTINGS, &l.settings).accelerator("CmdOrCtrl+,").build(app)?;
    let connections = MenuItemBuilder::with_id(CONNECTIONS, &l.connections).accelerator("CmdOrCtrl+K").build(app)?;
    let new_connection =
        MenuItemBuilder::with_id(NEW_CONNECTION, &l.new_connection).accelerator("CmdOrCtrl+N").build(app)?;

    // Without an explicit icon the About panel falls back to `NSApp.applicationIconImage`,
    // which is the generic app icon when running unbundled (`tauri dev`).
    let about = AboutMetadataBuilder::new()
        .name(Some(&app.package_info().name))
        .version(Some(app.package_info().version.to_string()))
        .copyright(app.config().bundle.copyright.as_deref())
        .icon(Some(tauri::include_image!("icons/icon.png")))
        .build();

    let app_menu = SubmenuBuilder::new(app, "LokiLog")
        .about_with_text(&l.about, Some(about))
        .separator()
        .item(&settings)
        .item(&connections)
        .separator()
        .services_with_text(&l.services)
        .separator()
        .hide_with_text(&l.hide)
        .hide_others_with_text(&l.hide_others)
        .show_all_with_text(&l.show_all)
        .separator()
        .quit_with_text(&l.quit)
        .build()?;
    let file = SubmenuBuilder::new(app, &l.file)
        .item(&new_connection)
        .separator()
        .item(&PredefinedMenuItem::close_window(app, Some(&l.close))?)
        .build()?;
    // The Edit menu is what makes ⌘C/⌘V/⌘A work in the WebView on macOS.
    let edit = SubmenuBuilder::new(app, &l.edit)
        .undo_with_text(&l.undo)
        .redo_with_text(&l.redo)
        .separator()
        .cut_with_text(&l.cut)
        .copy_with_text(&l.copy)
        .paste_with_text(&l.paste)
        .select_all_with_text(&l.select_all)
        .build()?;
    let view = SubmenuBuilder::new(app, &l.view).fullscreen_with_text(&l.fullscreen).build()?;
    let window = SubmenuBuilder::new(app, &l.window)
        .minimize_with_text(&l.minimize)
        .maximize_with_text(&l.zoom)
        .separator()
        .bring_all_to_front_with_text(&l.bring_all_to_front)
        .build()?;

    Menu::with_items(app, &[&app_menu, &file, &edit, &view, &window])
}
