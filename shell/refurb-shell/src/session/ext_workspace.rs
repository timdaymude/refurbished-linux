//! The compositor's workspaces, through the ext-workspace protocol.
//!
//! Window management belongs to labwc, so the shell keeps no desktop model of
//! its own: it asks the compositor which workspaces exist, which one is active,
//! and asks it to switch. The protocol XML in `protocols/` is labwc 0.8.3's own
//! copy — the interfaces are `ext_workspace_*`, not the older `zext_*` ones —
//! because the shell must bind exactly what the running compositor advertises.
//!
//! The protocol reports whether a workspace is active, urgent or hidden. It
//! does **not** report whether a workspace holds windows, so the bar's
//! occupied/empty distinction cannot come from here: `Session::refresh_workspaces`
//! derives it from the windows the shell already tracks, and its limits are
//! documented there.

use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};

use super::Session;

/// Generated from `protocols/ext-workspace-v1.xml`, the copy labwc 0.8.3
/// ships, so the interface names are the ones the running compositor sends.
#[allow(non_camel_case_types, non_upper_case_globals, dead_code, unused_imports)]
pub mod protocol {
    use wayland_client;
    use wayland_client::protocol::*;

    pub mod __interfaces {
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocols/ext-workspace-v1.xml");
    }
    use self::__interfaces::*;

    wayland_scanner::generate_client_code!("protocols/ext-workspace-v1.xml");
}

pub use protocol::{ext_workspace_group_handle_v1, ext_workspace_handle_v1, ext_workspace_manager_v1};

/// One workspace as the compositor describes it.
struct Entry {
    proxy: ext_workspace_handle_v1::ExtWorkspaceHandleV1,
    /// First coordinate of the compositor's grid, when it reports one. labwc
    /// does, and it is what keeps the boxes in the order the desktop's own
    /// shortcuts step through them rather than in protocol arrival order.
    order: Option<u32>,
    name: String,
    active: bool,
    removed: bool,
}

/// Everything the shell knows about the compositor's workspaces.
#[derive(Default)]
pub struct Workspaces {
    manager: Option<ext_workspace_manager_v1::ExtWorkspaceManagerV1>,
    /// Kept so its child workspace handles stay alive; the manager also sends
    /// workspaces directly, and both paths are deduplicated by object id.
    #[allow(dead_code)]
    group: Option<ext_workspace_group_handle_v1::ExtWorkspaceGroupHandleV1>,
    entries: Vec<Entry>,
    /// Counts every event that can change what the bar draws. The session
    /// repaints when the number it last saw differs, so one switch that sends
    /// four state events costs one frame, not four.
    pub revision: u64,
}

impl Workspaces {
    pub fn bind(
        globals: &wayland_client::globals::GlobalList,
        qh: &QueueHandle<Session>,
    ) -> Self {
        let manager = globals
            .bind::<ext_workspace_manager_v1::ExtWorkspaceManagerV1, _, _>(qh, 1..=1, ())
            .ok();
        Self {
            manager,
            ..Self::default()
        }
    }

    /// Workspaces in the compositor's own order, ignoring removed ones.
    fn ordered(&self) -> Vec<&Entry> {
        let mut list: Vec<&Entry> = self.entries.iter().filter(|e| !e.removed).collect();
        // `sort_by_key` is stable, so workspaces without coordinates keep the
        // order the compositor created them in.
        list.sort_by_key(|e| e.order.unwrap_or(u32::MAX));
        list
    }

    pub fn count(&self) -> usize {
        self.ordered().len()
    }

    /// Index of the active workspace, or 0 when the compositor has none.
    pub fn active(&self) -> usize {
        self.ordered()
            .iter()
            .position(|e| e.active)
            .unwrap_or(0)
    }

    /// Ask the compositor to show this workspace. The state event that follows
    /// is what moves the highlight: the bar never guesses.
    pub fn activate(&self, index: usize) -> bool {
        let list = self.ordered();
        let Some(entry) = list.get(index) else {
            return false;
        };
        entry.proxy.activate();
        if let Some(manager) = &self.manager {
            manager.commit();
        }
        true
    }

    fn add(&mut self, proxy: ext_workspace_handle_v1::ExtWorkspaceHandleV1) {
        let id = proxy.id().protocol_id();
        if self.entries.iter().any(|e| e.proxy.id().protocol_id() == id) {
            return;
        }
        self.entries.push(Entry {
            proxy,
            order: None,
            name: String::new(),
            active: false,
            removed: false,
        });
        self.revision += 1;
    }

    fn entry_mut(&mut self, id: u32) -> Option<&mut Entry> {
        self.entries
            .iter_mut()
            .find(|e| e.proxy.id().protocol_id() == id)
    }

    fn clear(&mut self) {
        self.manager = None;
        self.group = None;
        self.entries.clear();
        self.revision += 1;
    }
}

impl Dispatch<ext_workspace_manager_v1::ExtWorkspaceManagerV1, ()> for Session {
    fn event(
        session: &mut Self,
        _: &ext_workspace_manager_v1::ExtWorkspaceManagerV1,
        event: ext_workspace_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_workspace_manager_v1::Event::WorkspaceGroup { workspace_group } => {
                session.workspaces.group = Some(workspace_group);
            }
            ext_workspace_manager_v1::Event::Workspace { workspace } => {
                session.workspaces.add(workspace);
            }
            // `done` is the atomic point: every state that belongs to this
            // batch has arrived, so this is where the bar is told to repaint.
            ext_workspace_manager_v1::Event::Done => {
                if session.refresh_workspaces() {
                    session.redraw_bars();
                }
            }
            ext_workspace_manager_v1::Event::Finished => session.workspaces.clear(),
            _ => {}
        }
    }

    wayland_client::event_created_child!(Session, ext_workspace_manager_v1::ExtWorkspaceManagerV1, [
        ext_workspace_manager_v1::EVT_WORKSPACE_GROUP_OPCODE => (ext_workspace_group_handle_v1::ExtWorkspaceGroupHandleV1, ()),
        ext_workspace_manager_v1::EVT_WORKSPACE_OPCODE => (ext_workspace_handle_v1::ExtWorkspaceHandleV1, ()),
    ]);
}

impl Dispatch<ext_workspace_group_handle_v1::ExtWorkspaceGroupHandleV1, ()> for Session {
    fn event(
        session: &mut Self,
        _: &ext_workspace_group_handle_v1::ExtWorkspaceGroupHandleV1,
        event: ext_workspace_group_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_workspace_group_handle_v1::Event::WorkspaceEnter { workspace } = event {
            session.workspaces.add(workspace);
        }
    }

    wayland_client::event_created_child!(Session, ext_workspace_group_handle_v1::ExtWorkspaceGroupHandleV1, [
        ext_workspace_group_handle_v1::EVT_WORKSPACE_ENTER_OPCODE => (ext_workspace_handle_v1::ExtWorkspaceHandleV1, ()),
    ]);
}

impl Dispatch<ext_workspace_handle_v1::ExtWorkspaceHandleV1, ()> for Session {
    fn event(
        session: &mut Self,
        proxy: &ext_workspace_handle_v1::ExtWorkspaceHandleV1,
        event: ext_workspace_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let id = proxy.id().protocol_id();
        let Some(entry) = session.workspaces.entry_mut(id) else {
            return;
        };
        match event {
            ext_workspace_handle_v1::Event::Id { id } => entry.name = id,
            ext_workspace_handle_v1::Event::Name { name } => entry.name = name,
            ext_workspace_handle_v1::Event::Coordinates { coordinates } => {
                entry.order = coordinates.first().map(|value| u32::from(*value))
            }
            ext_workspace_handle_v1::Event::State { state } => {
                entry.active = match state {
                    wayland_client::WEnum::Value(value) => {
                        value.contains(ext_workspace_handle_v1::State::Active)
                    }
                    wayland_client::WEnum::Unknown(_) => false,
                };
            }
            ext_workspace_handle_v1::Event::Removed => entry.removed = true,
            _ => {}
        }
        session.workspaces.revision += 1;
    }
}

/// Silence the unused-import lint when the generated code does not need it.
#[allow(dead_code)]
fn _registry_type(_: &wl_registry::WlRegistry) {}
