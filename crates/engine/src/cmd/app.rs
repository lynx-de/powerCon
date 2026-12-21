use serde_json::Value;

use crate::CommandSpec;

pub const VERSION: CommandSpec = CommandSpec {
    id: "app.version",
    label: "Show the version",
    params: "",
    run: |_, _| Ok(Value::from(env!("CARGO_PKG_VERSION"))),
};
