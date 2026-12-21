mod app;

use crate::CommandSpec;

/// Every command, in menu order.
pub fn commands() -> &'static [CommandSpec] {
    &[app::VERSION]
}
