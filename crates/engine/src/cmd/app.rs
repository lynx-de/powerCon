use serde_json::{Value, json};

use crate::{CommandSpec, changelog};

pub const VERSION: CommandSpec = CommandSpec {
    id: "app.version",
    label: "Show the version",
    params: "",
    run: |_, _| Ok(Value::from(env!("CARGO_PKG_VERSION"))),
};

pub const RELEASE_NOTES: CommandSpec = CommandSpec {
    id: "app.releaseNotes",
    label: "Show what each version brought",
    params: "",
    run: |_, _| Ok(json!(changelog::versions())),
};

pub const CHECK_UPDATE: CommandSpec =
    CommandSpec { id: "app.checkUpdate", label: "Look for a newer version", params: "", run: |s, _| s.update.check() };

pub const INSTALL_UPDATE: CommandSpec = CommandSpec {
    id: "app.installUpdate",
    label: "Install the newer version (only the window's AppImage)",
    params: "",
    run: |s, _| s.update.install(),
};

pub const UPDATE_STATUS: CommandSpec = CommandSpec {
    id: "app.updateStatus",
    label: "Show how far the update is",
    params: "",
    run: |s, _| Ok(s.update.status()),
};
