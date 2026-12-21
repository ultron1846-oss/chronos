// Symbol table with interned strings for efficient expression representation

use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU32, Ordering};
use bincode::{Encode, Decode};
use serde::{Deserialize, Serialize};

/// Interned symbol identifier - compact u32 for efficient storage
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Encode, Decode)]
pub struct SymbolId(pub u32);

impl SymbolId {
    pub const fn new(id: u32) -> Self {
        SymbolId(id)
    }

    pub fn as_u32(self) -> u32 {
        self.0
    }
}

impl fmt::Display for SymbolId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SymbolId({})", self.0)
    }
}

/// Global symbol counter for unique ID generation
static SYMBOL_COUNTER: AtomicU32 = AtomicU32::new(1);

/// Symbol table for interning strings
#[derive(Debug)]
pub struct SymbolTable {
    /// Map from string to SymbolId
    str_to_id: HashMap<String, SymbolId>,
    /// Map from SymbolId to string (for pretty printing)
    id_to_str: Vec<String>,
    /// Local counter for generating SymbolIds (independent of global counter)
    local_counter: u32,
}

impl Default for SymbolTable {
    fn default() -> Self {
        Self::new()
    }
}

impl SymbolTable {
    pub fn new() -> Self {
        let mut table = Self {
            str_to_id: HashMap::new(),
            id_to_str: vec![String::new()], // Index 0 reserved for invalid
            local_counter: 1,
        };
        // Pre-intern common symbols
        table.intern("x");
        table.intern("y");
        table.intern("z");
        table.intern("t");
        table.intern("n");
        table.intern("i");
        table.intern("j");
        table.intern("k");
        table.intern("pi");
        table.intern("e");
        table.intern("inf");
        table
    }

    /// Intern a string, returning its SymbolId
    pub fn intern(&mut self, s: &str) -> SymbolId {
        // Pest spans for non-atomic rules can include trailing implicit
        // whitespace ("x "); symbol names never carry meaningful edge
        // whitespace, so trim defensively. (Without this, "x " and "x"
        // get different ids and break solving/printing.)
        let s = s.trim();
        if let Some(&id) = self.str_to_id.get(s) {
            return id;
        }
        let id = SymbolId::new(self.local_counter);
        self.local_counter += 1;
        self.str_to_id.insert(s.to_string(), id);
        self.id_to_str.push(s.to_string());
        id
    }

    /// Get the string for a SymbolId
    pub fn get(&self, id: SymbolId) -> Option<&str> {
        self.id_to_str.get(id.0 as usize).map(|s| s.as_str())
    }

    /// Get or intern a string
    pub fn get_or_intern(&mut self, s: &str) -> SymbolId {
        self.intern(s)
    }
}

/// Global symbol table instance
static mut GLOBAL_SYMBOL_TABLE: Option<SymbolTable> = None;

/// Serializes access to the global symbol table. The table is only
/// ever appended to (existing strings are never mutated or removed),
/// so the `&'static str` references handed out by `symbol_str` stay
/// valid after the lock is released. Without this lock, concurrent
/// interning from multiple threads races on the internal Vec and
/// loses pushes, producing out-of-range ids ("<unknown>").
static SYMBOL_TABLE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Initialize the global symbol table (idempotent)
pub fn init_symbol_table() {
    let _guard = SYMBOL_TABLE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        GLOBAL_SYMBOL_TABLE.get_or_insert_with(SymbolTable::new);
    }
}

/// Get the global symbol table (initializes if needed)
pub fn global_symbol_table() -> &'static mut SymbolTable {
    unsafe {
        GLOBAL_SYMBOL_TABLE.get_or_insert_with(SymbolTable::new)
    }
}

/// Intern a string globally
pub fn intern(s: &str) -> SymbolId {
    let _guard = SYMBOL_TABLE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    global_symbol_table().intern(s)
}

/// Get string for a global SymbolId
pub fn symbol_str(id: SymbolId) -> &'static str {
    let _guard = SYMBOL_TABLE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    global_symbol_table().get(id).unwrap_or("<unknown>")
}

/// Predefined common symbols
pub mod prelude {
    use super::{intern, SymbolId};

    pub const X: SymbolId = SymbolId::new(1);
    pub const Y: SymbolId = SymbolId::new(2);
    pub const Z: SymbolId = SymbolId::new(3);
    pub const T: SymbolId = SymbolId::new(4);
    pub const N: SymbolId = SymbolId::new(5);
    pub const I: SymbolId = SymbolId::new(6);
    pub const J: SymbolId = SymbolId::new(7);
    pub const K: SymbolId = SymbolId::new(8);
    pub const PI: SymbolId = SymbolId::new(9);
    pub const E: SymbolId = SymbolId::new(10);
    pub const INF: SymbolId = SymbolId::new(11);

    pub fn init() {
        intern("x");
        intern("y");
        intern("z");
        intern("t");
        intern("n");
        intern("i");
        intern("j");
        intern("k");
        intern("pi");
        intern("e");
        intern("inf");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_symbol_interning() {
        let mut table = SymbolTable::new();
        let id1 = table.intern("hello");
        let id2 = table.intern("hello");
        assert_eq!(id1, id2);
        assert_eq!(table.get(id1), Some("hello"));
    }

    #[test]
    fn test_global_symbols() {
        init_symbol_table();
        let id = intern("test_symbol");
        assert_eq!(symbol_str(id), "test_symbol");
    }
}