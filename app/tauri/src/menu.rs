//! The native menu bar: the bar the UI worded, built with Tauri's menu API on the main thread.

#![expect(clippy::needless_pass_by_value, reason = "Tauri passes state and inputs by value")]

mod accelerator;

use std::sync::{Arc, mpsc};
use std::sync::{Mutex, PoisonError};

use commander_core::{CommandError, MenuId, NativeItem, NativeMenu, NativeMenuBar, Refusal, SystemItem};
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, LogicalPosition, Manager, State, Wry};

use crate::menu::accelerator::accelerator;

/// The bar and the built menu, as last applied.
type Applied = Option<(NativeMenuBar, Menu<Wry>)>;

/// The last bar built and the built menu, kept by Tauri as state.
#[derive(Default)]
pub(crate) struct MenuState {
    built: Mutex<Applied>,
    /// The same, set on the main thread by each applied bar and read there by `restore_check`; never held while
    /// waiting for the main thread, so a menu event can never wait for `set_menu`.
    last: Arc<Mutex<Applied>>,
}

/// An item as the shell builds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Planned {
    /// A command: a `MenuItem` with the UI's id.
    Item { id: String, title: String, enabled: bool, accelerator: Option<String> },
    /// A toggle: a `CheckMenuItem` with the UI's id.
    Check { id: String, title: String, enabled: bool, checked: bool, accelerator: Option<String> },
    /// The system's own `PredefinedMenuItem`.
    System(SystemItem),
    /// A separator.
    Separator,
    /// A submenu.
    Submenu { title: String, items: Vec<Planned> },
}

/// A menu of the bar as the shell builds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlannedMenu {
    pub(crate) title: String,
    pub(crate) items: Vec<Planned>,
}

/// The bar as the shell builds it, and the positions of the menus macOS is told are its window and help menus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BarPlan {
    pub(crate) menus: Vec<PlannedMenu>,
    pub(crate) window: Option<usize>,
    pub(crate) help: Option<usize>,
}

/// What the shell builds, decided without Tauri (so the tests run off the main thread): per menu its title and
/// items, a command as `Planned::Item { id, title, enabled, accelerator }` or `Planned::Check { …, checked }`, a
/// system item as `Planned::System(SystemItem)`, `Planned::Separator`, `Planned::Submenu { title, items }`; and
/// which menu is the window menu (`MenuId::Window`) and which the help menu (`MenuId::Help`).
pub(crate) fn plan_bar(bar: &NativeMenuBar) -> BarPlan {
    let position = |id: MenuId| bar.menus.iter().position(|menu| menu.id == id);
    BarPlan {
        menus: bar
            .menus
            .iter()
            .map(|menu| PlannedMenu { title: menu.title.clone(), items: plan_items(&menu.items) })
            .collect(),
        window: position(MenuId::Window),
        help: position(MenuId::Help),
    }
}

fn plan_items(items: &[NativeItem]) -> Vec<Planned> {
    items.iter().map(plan_item).collect()
}

fn plan_item(item: &NativeItem) -> Planned {
    match item {
        NativeItem::Command { id, title, chord, enabled, checked } => {
            let (id, title, enabled) = (id.clone(), title.clone(), *enabled);
            let accelerator = chord.as_ref().and_then(accelerator);
            match checked {
                Some(checked) => Planned::Check { id, title, enabled, checked: *checked, accelerator },
                None => Planned::Item { id, title, enabled, accelerator },
            }
        }
        NativeItem::Submenu { title, items } => Planned::Submenu { title: title.clone(), items: plan_items(items) },
        NativeItem::Separator => Planned::Separator,
        NativeItem::System { item } => Planned::System(*item),
    }
}

/// Pops `menu`'s items up in the main window at the logical point (`x`, `y`): built on the main thread as the bar's
/// items are, shown with `popup_menu_at`; waits for the build, not for a choice. `menu.id` and `menu.title` are not
/// shown. A failure is `internal`.
#[tauri::command(async)]
pub(crate) fn popup_menu(app: AppHandle, menu: NativeMenu, x: f64, y: f64) -> Result<(), Refusal> {
    let internal = || CommandError::Internal.refusal();
    let window = app.get_webview_window("main").ok_or_else(internal)?.as_ref().window();
    let (sender, receiver) = mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let built = build_popup(&handle, &menu);
        let _ = sender.send(built.as_ref().map(|_| ()).map_err(ToString::to_string));
        // Showing a menu on macOS returns once the user has chosen or dismissed it; the choice is an event.
        if let Ok(popup) = built {
            let _ = window.popup_menu_at(&popup, LogicalPosition::new(x, y));
        }
    })
    .map_err(|_| internal())?;
    receiver.recv().map_err(|_| internal())?.map_err(|_| internal())
}

/// The popup's items built, the way the bar's are.
fn build_popup(app: &AppHandle, menu: &NativeMenu) -> tauri::Result<Menu<Wry>> {
    let popup = Menu::new(app)?;
    for item in plan_items(&menu.items) {
        popup.append(item_of(app, &item)?.as_ref())?;
    }
    Ok(popup)
}

/// Whether two bars differ only in their items' `enabled` and `checked`.
pub(crate) fn same_shape(old: &NativeMenuBar, new: &NativeMenuBar) -> bool {
    old.menus.len() == new.menus.len()
        && old
            .menus
            .iter()
            .zip(&new.menus)
            .all(|(old, new)| old.id == new.id && old.title == new.title && same_items(&old.items, &new.items))
}

fn same_items(old: &[NativeItem], new: &[NativeItem]) -> bool {
    old.len() == new.len() && old.iter().zip(new).all(|(old, new)| same_item(old, new))
}

fn same_item(old: &NativeItem, new: &NativeItem) -> bool {
    match (old, new) {
        (
            NativeItem::Command { id, title, chord, checked, .. },
            NativeItem::Command { id: new_id, title: new_title, chord: new_chord, checked: new_checked, .. },
        ) => id == new_id && title == new_title && chord == new_chord && checked.is_some() == new_checked.is_some(),
        (NativeItem::Submenu { title, items }, NativeItem::Submenu { title: new_title, items: new_items }) => {
            title == new_title && same_items(items, new_items)
        }
        (NativeItem::Separator, NativeItem::Separator) => true,
        (NativeItem::System { item }, NativeItem::System { item: new_item }) => item == new_item,
        _ => false,
    }
}

/// Sets the app's menu bar: on the main thread (`run_on_main_thread`, the command waits for its result) either
/// builds the plan (`Menu`, `Submenu`, `MenuItem::with_id`, `CheckMenuItem::with_id`, the `PredefinedMenuItem` of
/// each `SystemItem` with the system's own title, separators), sets it with `AppHandle::set_menu` and marks Window
/// and Help with `set_as_windows_menu_for_nsapp` and `set_as_help_menu_for_nsapp`; or, for a bar of the same shape,
/// only calls `set_enabled` and `set_checked` on the items that changed. A failure is `internal`.
#[tauri::command(async)]
pub(crate) fn set_menu(app: AppHandle, state: State<'_, MenuState>, menu: NativeMenuBar) -> Result<(), Refusal> {
    let internal = |_| CommandError::Internal.refusal();
    // Held until the main thread is done, so two bars are never set at once; a failure leaves nothing kept, and the
    // next bar is built whole.
    let mut built = state.built.lock().unwrap_or_else(PoisonError::into_inner);
    let previous = built.take();
    let (sender, receiver) = mpsc::channel();
    let handle = app.clone();
    let last = Arc::clone(&state.last);
    app.run_on_main_thread(move || {
        let applied = apply(&handle, previous, menu);
        if let Ok((bar, menu)) = &applied {
            *last.lock().unwrap_or_else(PoisonError::into_inner) = Some((bar.clone(), menu.clone()));
        }
        let _ = sender.send(applied);
    })
    .map_err(internal)?;
    let applied = receiver.recv().map_err(|_| CommandError::Internal.refusal())?.map_err(internal)?;
    *built = Some(applied);
    Ok(())
}

/// What the bar says the check of the command `id` is: `None` for an id the bar does not hold and for a command that
/// is not a check.
pub(crate) fn checked_in(bar: &NativeMenuBar, id: &str) -> Option<bool> {
    bar.menus.iter().find_map(|menu| checked_among(&menu.items, id))
}

fn checked_among(items: &[NativeItem], id: &str) -> Option<bool> {
    items.iter().find_map(|item| match item {
        NativeItem::Command { id: item_id, checked, .. } if item_id == id => *checked,
        NativeItem::Submenu { items, .. } => checked_among(items, id),
        _ => None,
    })
}

/// After a choice: the menu library has flipped a check item itself, and only the core says what the check is, so the
/// chosen item is set back to the last bar's. Runs on the main thread, in the order the bars are applied: the last
/// bar always wins. A choice the core acts on arrives as a bar of its own.
pub(crate) fn restore_check(app: &AppHandle, id: String) {
    let last = Arc::clone(&app.state::<MenuState>().last);
    let _ = app.run_on_main_thread(move || {
        let applied = last.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let Some((bar, menu)) = applied else {
            return;
        };
        let Some(checked) = checked_in(&bar, &id) else {
            return;
        };
        let Ok(items) = menu.items() else {
            return;
        };
        for item in find_all(&items, &id).unwrap_or_default() {
            if let Some(check) = item.as_check_menuitem() {
                let _ = check.set_checked(checked);
            }
        }
    });
}

/// On the main thread: the bar updated in place when only its states changed, else built and set anew.
fn apply(
    app: &AppHandle,
    previous: Option<(NativeMenuBar, Menu<Wry>)>,
    bar: NativeMenuBar,
) -> tauri::Result<(NativeMenuBar, Menu<Wry>)> {
    if let Some((old, menu)) = previous
        && same_shape(&old, &bar)
    {
        update(&menu, &old, &bar)?;
        return Ok((bar, menu));
    }
    let menu = build(app, &plan_bar(&bar))?;
    Ok((bar, menu))
}

/// Builds the plan, sets it as the app's menu and marks the window and help menus.
pub(crate) fn build(app: &AppHandle, plan: &BarPlan) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    let mut submenus = Vec::with_capacity(plan.menus.len());
    for planned in &plan.menus {
        let submenu = submenu(app, &planned.title, &planned.items)?;
        menu.append(&submenu)?;
        submenus.push(submenu);
    }
    app.set_menu(menu.clone())?;
    if let Some(window) = plan.window.and_then(|index| submenus.get(index)) {
        window.set_as_windows_menu_for_nsapp()?;
    }
    if let Some(help) = plan.help.and_then(|index| submenus.get(index)) {
        help.set_as_help_menu_for_nsapp()?;
    }
    Ok(menu)
}

fn submenu(app: &AppHandle, title: &str, items: &[Planned]) -> tauri::Result<Submenu<Wry>> {
    let submenu = Submenu::new(app, title, true)?;
    for item in items {
        append(app, &submenu, item)?;
    }
    Ok(submenu)
}

fn append(app: &AppHandle, submenu: &Submenu<Wry>, item: &Planned) -> tauri::Result<()> {
    submenu.append(item_of(app, item)?.as_ref())
}

fn item_of(app: &AppHandle, item: &Planned) -> tauri::Result<Box<dyn IsMenuItem<Wry>>> {
    Ok(match item {
        Planned::Item { id, title, enabled, accelerator } => {
            Box::new(MenuItem::with_id(app, id.as_str(), title, *enabled, accelerator.as_deref())?)
        }
        Planned::Check { id, title, enabled, checked, accelerator } => {
            Box::new(CheckMenuItem::with_id(app, id.as_str(), title, *enabled, *checked, accelerator.as_deref())?)
        }
        Planned::System(system) => Box::new(predefined(app, *system)?),
        Planned::Separator => Box::new(PredefinedMenuItem::separator(app)?),
        Planned::Submenu { title, items } => Box::new(submenu(app, title, items)?),
    })
}

/// The system's own item, with the system's own title.
fn predefined(app: &AppHandle, item: SystemItem) -> tauri::Result<PredefinedMenuItem<Wry>> {
    match item {
        SystemItem::About => PredefinedMenuItem::about(app, None, None),
        SystemItem::Services => PredefinedMenuItem::services(app, None),
        SystemItem::Hide => PredefinedMenuItem::hide(app, None),
        SystemItem::HideOthers => PredefinedMenuItem::hide_others(app, None),
        SystemItem::ShowAll => PredefinedMenuItem::show_all(app, None),
        SystemItem::Quit => PredefinedMenuItem::quit(app, None),
        SystemItem::Undo => PredefinedMenuItem::undo(app, None),
        SystemItem::Redo => PredefinedMenuItem::redo(app, None),
        SystemItem::Cut => PredefinedMenuItem::cut(app, None),
        SystemItem::Copy => PredefinedMenuItem::copy(app, None),
        SystemItem::Paste => PredefinedMenuItem::paste(app, None),
        SystemItem::SelectAll => PredefinedMenuItem::select_all(app, None),
        SystemItem::Minimise => PredefinedMenuItem::minimize(app, None),
        // macOS's Zoom: Tauri 2.12.5 names it `maximize`.
        SystemItem::Zoom => PredefinedMenuItem::maximize(app, None),
        SystemItem::BringAllToFront => PredefinedMenuItem::bring_all_to_front(app, None),
        SystemItem::EnterFullScreen => PredefinedMenuItem::fullscreen(app, None),
    }
}

/// Sets `enabled` and `checked` on the command items of `new` that differ from `old` (both of the same shape).
fn update(menu: &Menu<Wry>, old: &NativeMenuBar, new: &NativeMenuBar) -> tauri::Result<()> {
    let items = menu.items()?;
    for (old, new) in old.menus.iter().zip(&new.menus) {
        update_items(&items, &old.items, &new.items)?;
    }
    Ok(())
}

fn update_items(built: &[MenuItemKind<Wry>], old: &[NativeItem], new: &[NativeItem]) -> tauri::Result<()> {
    for (old, new) in old.iter().zip(new) {
        match (old, new) {
            (
                NativeItem::Command { enabled, checked, .. },
                NativeItem::Command { id, enabled: new_enabled, checked: new_checked, .. },
            ) if enabled != new_enabled || checked != new_checked => {
                for item in find_all(built, id)? {
                    set_state(&item, *new_enabled, *new_checked)?;
                }
            }
            (NativeItem::Submenu { items, .. }, NativeItem::Submenu { items: new_items, .. }) => {
                update_items(built, items, new_items)?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn set_state(item: &MenuItemKind<Wry>, enabled: bool, checked: Option<bool>) -> tauri::Result<()> {
    if let Some(item) = item.as_menuitem() {
        item.set_enabled(enabled)?;
    }
    if let Some(item) = item.as_check_menuitem() {
        item.set_enabled(enabled)?;
        if let Some(checked) = checked {
            item.set_checked(checked)?;
        }
    }
    Ok(())
}

/// Every built item of `id` in `items` and the submenus below them: an id names a command, which may sit in two
/// places.
fn find_all(items: &[MenuItemKind<Wry>], id: &str) -> tauri::Result<Vec<MenuItemKind<Wry>>> {
    let mut found = Vec::new();
    for item in items {
        if item.id() == id {
            found.push(item.clone());
        }
        if let Some(submenu) = item.as_submenu() {
            found.extend(find_all(&submenu.items()?, id)?);
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests;
