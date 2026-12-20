// CLI and WASM bindings for Chronos symbolic AI

pub mod wasm;

#[cfg(feature = "native_server")]
pub mod native_server;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli() {
        // CLI tests
    }
}