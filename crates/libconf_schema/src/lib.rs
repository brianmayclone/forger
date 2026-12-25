//! Settings. anyOS has a service for them, here they are in one file:
//! `.forger/settings.json` in the folder of the user. Only what was changed
//! is in there.

use anyos_std::json::Value;
use file::{load, store};

mod file;

#[derive(Clone, Copy)]
pub enum RegistryScope {
    User,
    System,
}

#[derive(Clone, Copy)]
pub enum ConfValueRef<'a> {
    String(&'a str),
    Int(i64),
    Bool(bool),
}

pub struct DefaultEntry<'a> {
    pub path: &'a str,
    pub value: ConfValueRef<'a>,
}

/// Old settings of anyOS never get here.
pub struct MigrationStep<'a> {
    pub path: &'a str,
}

pub struct RegistryManifest<'a> {
    pub namespace: &'a str,
    pub scope: RegistryScope,
    pub version: u32,
    pub directories: &'a [&'a str],
    pub defaults: &'a [DefaultEntry<'a>],
    pub migrations: &'a [MigrationStep<'a>],
}

pub const fn manifest(
    namespace: &'static str,
    scope: RegistryScope,
    version: u32,
    directories: &'static [&'static str],
    defaults: &'static [DefaultEntry<'static>],
    migrations: &'static [MigrationStep<'static>],
) -> RegistryManifest<'static> {
    RegistryManifest { namespace, scope, version, directories, defaults, migrations }
}

pub const fn default_string(path: &'static str, value: &'static str) -> DefaultEntry<'static> {
    DefaultEntry { path, value: ConfValueRef::String(value) }
}

pub const fn default_int(path: &'static str, value: i64) -> DefaultEntry<'static> {
    DefaultEntry { path, value: ConfValueRef::Int(value) }
}

pub const fn default_bool(path: &'static str, value: bool) -> DefaultEntry<'static> {
    DefaultEntry { path, value: ConfValueRef::Bool(value) }
}

pub struct ServiceSchema<'a> {
    manifest: &'a RegistryManifest<'a>,
}

impl<'a> ServiceSchema<'a> {
    pub const fn new(_client: &'a str, manifest: &'a RegistryManifest<'a>) -> Self {
        Self { manifest }
    }

    pub fn register(&self) -> std::io::Result<()> {
        Ok(())
    }

    fn default(&self, path: &str) -> Option<ConfValueRef<'a>> {
        self.manifest.defaults.iter().find(|d| d.path == path).map(|d| d.value)
    }

    pub fn read_string(&self, path: &str) -> Option<String> {
        load()[path].as_str().map(String::from).or(match self.default(path)? {
            ConfValueRef::String(v) => Some(v.into()),
            _ => None,
        })
    }

    pub fn read_i64(&self, path: &str) -> Option<i64> {
        load()[path].as_i64().or(match self.default(path)? {
            ConfValueRef::Int(v) => Some(v),
            _ => None,
        })
    }

    pub fn read_bool(&self, path: &str) -> Option<bool> {
        load()[path].as_bool().or(match self.default(path)? {
            ConfValueRef::Bool(v) => Some(v),
            _ => None,
        })
    }

    fn write(&self, path: &str, value: Value) -> std::io::Result<()> {
        let mut all = load();
        all.set(path, value);
        store(&all)
    }

    pub fn write_string(&self, path: &str, value: &str) -> std::io::Result<()> {
        self.write(path, value.into())
    }

    pub fn write_i64(&self, path: &str, value: i64) -> std::io::Result<()> {
        self.write(path, value.into())
    }

    pub fn write_bool(&self, path: &str, value: bool) -> std::io::Result<()> {
        self.write(path, value.into())
    }
}
