//! Native macOS menu bar for NYC GCI Editor.

#![cfg(target_os = "macos")]

use muda::{
    accelerator::{Accelerator, Code, Modifiers},
    Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeMenuAction {
    Open,
    Reload,
    Save,
    SaveAs,
    Undo,
    Redo,
    RestoreBackup,
    Quit,
}

pub struct NativeMenu {
    _menu: Menu,
    open: MenuId,
    reload: MenuId,
    save: MenuId,
    save_as: MenuId,
    undo: MenuId,
    redo: MenuId,
    restore_backup: MenuId,
    quit: MenuId,
}

impl NativeMenu {
    pub fn install() -> Result<Self, String> {
        let cmd = Modifiers::META;

        let open = MenuItem::new(
            "Open nyc.gci…",
            true,
            Some(Accelerator::new(cmd, Code::KeyO)),
        );
        let reload = MenuItem::new(
            "Reload from disk",
            true,
            Some(Accelerator::new(cmd, Code::KeyR)),
        );
        let save = MenuItem::new("Save", true, Some(Accelerator::new(cmd, Code::KeyS)));
        let save_as = MenuItem::new(
            "Save As…",
            true,
            Some(Accelerator::new(cmd | Modifiers::SHIFT, Code::KeyS)),
        );
        let undo = MenuItem::new("Undo", true, Some(Accelerator::new(cmd, Code::KeyZ)));
        let redo = MenuItem::new(
            "Redo",
            true,
            Some(Accelerator::new(cmd | Modifiers::SHIFT, Code::KeyZ)),
        );
        let restore_backup = MenuItem::new("Restore backup…", true, None);
        let quit = MenuItem::new("Quit", true, Some(Accelerator::new(cmd, Code::KeyQ)));

        let app_menu = Submenu::new("NYC GCI Editor", true);
        app_menu
            .append_items(&[
                &PredefinedMenuItem::about(None, None),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::services(None),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::hide(None),
                &PredefinedMenuItem::hide_others(None),
                &PredefinedMenuItem::show_all(None),
                &PredefinedMenuItem::separator(),
                &quit,
            ])
            .map_err(|e| e.to_string())?;

        let file_menu = Submenu::new("File", true);
        file_menu
            .append_items(&[
                &open,
                &reload,
                &PredefinedMenuItem::separator(),
                &save,
                &save_as,
            ])
            .map_err(|e| e.to_string())?;

        let edit_menu = Submenu::new("Edit", true);
        edit_menu
            .append_items(&[
                &undo,
                &redo,
                &PredefinedMenuItem::separator(),
                &restore_backup,
            ])
            .map_err(|e| e.to_string())?;

        let window_menu = Submenu::new("Window", true);
        window_menu
            .append_items(&[
                &PredefinedMenuItem::minimize(None),
                &PredefinedMenuItem::maximize(None),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::close_window(None),
            ])
            .map_err(|e| e.to_string())?;

        let menu = Menu::new();
        menu.append_items(&[&app_menu, &file_menu, &edit_menu, &window_menu])
            .map_err(|e| e.to_string())?;

        menu.init_for_nsapp();

        Ok(Self {
            _menu: menu,
            open: open.id().clone(),
            reload: reload.id().clone(),
            save: save.id().clone(),
            save_as: save_as.id().clone(),
            undo: undo.id().clone(),
            redo: redo.id().clone(),
            restore_backup: restore_backup.id().clone(),
            quit: quit.id().clone(),
        })
    }

    pub fn poll(&self) -> Vec<NativeMenuAction> {
        let mut actions = Vec::new();
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            let id = event.id();
            if id == &self.open {
                actions.push(NativeMenuAction::Open);
            } else if id == &self.reload {
                actions.push(NativeMenuAction::Reload);
            } else if id == &self.save {
                actions.push(NativeMenuAction::Save);
            } else if id == &self.save_as {
                actions.push(NativeMenuAction::SaveAs);
            } else if id == &self.undo {
                actions.push(NativeMenuAction::Undo);
            } else if id == &self.redo {
                actions.push(NativeMenuAction::Redo);
            } else if id == &self.restore_backup {
                actions.push(NativeMenuAction::RestoreBackup);
            } else if id == &self.quit {
                actions.push(NativeMenuAction::Quit);
            }
        }
        actions
    }
}
