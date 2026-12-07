use dioxus_vdom::internal::HotReloadTemplateWithLocation;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use subsecond_types::JumpTable;

/// A message the hot reloading server sends to the client
#[non_exhaustive]
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum DevserverMsg {
    /// Attempt a hotreload
    /// This includes all the templates/literals/assets/binary patches that have changed in one shot
    HotReload(HotReloadMsg),

    /// Starting a hotpatch
    HotPatchStart,

    /// The devserver is starting a full rebuild.
    FullReloadStart,

    /// The full reload failed.
    FullReloadFailed,

    /// The app should reload completely if it can
    FullReloadCommand,

    /// The program is shutting down completely - maybe toss up a splash screen or something?
    Shutdown,

    /// A build failed (a hot patch or a full rebuild); the running code is unchanged. Sent
    /// after `FullReloadFailed`, with the compiler's errors for an in-app error display.
    BuildFailed(BuildFailure),

    /// A message this version does not know, sent by a newer devserver. Clients ignore it.
    #[serde(untagged)]
    Unknown(UnknownMsg),
}

/// The content of [`DevserverMsg::Unknown`]: nothing is kept. It serializes as `null`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct UnknownMsg;

impl Serialize for UnknownMsg {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_unit()
    }
}

impl<'de> Deserialize<'de> for UnknownMsg {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        serde::de::IgnoredAny::deserialize(deserializer).map(|_| UnknownMsg)
    }
}

/// Why a build failed.
#[derive(Debug, Default, Serialize, Deserialize, Clone, PartialEq)]
pub struct BuildFailure {
    /// The builder's error.
    pub message: String,
    /// The compiler's errors of the failed build, in the order it reported them.
    #[serde(default)]
    pub diagnostics: Vec<BuildDiagnostic>,
}

/// One compiler error.
#[derive(Debug, Default, Serialize, Deserialize, Clone, PartialEq)]
pub struct BuildDiagnostic {
    /// The message without the source excerpt.
    pub message: String,
    /// The compiler's rendered text with the source excerpt.
    #[serde(default)]
    pub rendered: Option<String>,
    /// The primary span's file as the compiler printed it (relative to the directory it ran in).
    #[serde(default)]
    pub file: Option<String>,
    /// The primary span's 1-based start line.
    #[serde(default)]
    pub line: u32,
    /// The primary span's 1-based start column.
    #[serde(default)]
    pub column: u32,
}

/// A message the client sends from the frontend to the devserver
///
/// This is used to communicate with the devserver
#[non_exhaustive]
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum ClientMsg {
    Log {
        level: String,
        messages: Vec<String>,
    },

    /// The app cannot apply the code it is running any more (for example, a hot patch
    /// changed the layout of a type it holds in state) and asks for a full rebuild and
    /// relaunch. The app saves whatever state it wants to keep before sending this.
    RequestFullRebuild { reason: String },
}

#[derive(Debug, Default, Serialize, Deserialize, Clone, PartialEq)]
pub struct HotReloadMsg {
    pub templates: Vec<HotReloadTemplateWithLocation>,
    pub assets: Vec<PathBuf>,
    pub ms_elapsed: u64,
    pub jump_table: Option<JumpTable>,
    pub for_build_id: Option<u64>,
    pub for_pid: Option<u32>,

    /// How the lines of each changed source file moved between the running code and this
    /// patch, for runtimes that key state by source location.
    #[serde(default)]
    pub line_maps: Vec<LineMap>,
}

/// Line movement in one source file between two builds.
#[derive(Debug, Default, Serialize, Deserialize, Clone, PartialEq)]
pub struct LineMap {
    /// Path relative to the workspace root, `/`-separated.
    pub file: String,

    /// Changed regions in order, 1-based: `[old_start, old_len, new_start, new_len]`. Lines
    /// outside them are unchanged.
    pub hunks: Vec<[u32; 4]>,
}

impl HotReloadMsg {
    pub fn is_empty(&self) -> bool {
        self.templates.is_empty() && self.assets.is_empty() && self.jump_table.is_none()
    }
}
