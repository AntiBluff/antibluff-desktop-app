//! The AntiBluff main window: construction, live-state polling, view persistence,
//! and the top-level page layout.
//!
//! Per-area code lives in sibling modules: [`navigation`] (sidebar), [`footer`]
//! (activity card), [`theme`], [`tab`], and [`stamp`] (poll-loop change
//! detection). Page bodies live in `home`, `inventory`, and `shield`; the
//! shared atom library is [`ui`].

mod activity;
mod button;
mod chrome;
mod colors;
mod finding_window;
mod footer;
mod home;
mod init;
mod init_inputs;
pub(crate) mod inventory;
mod navigation;
mod poll;
mod prompts;
mod render;
mod settings;
mod shield;
mod skills;
mod stamp;
mod startup;
mod tab;
mod theme;
pub(crate) mod ui;
mod usage;

pub use tab::ActiveTab;
pub use theme::{apply_antibluff_theme, init_appearance_from_ui};

use std::collections::{BTreeMap, HashSet};
use std::time::Instant;

use antibluff_ipc::DiscoveredKind;
use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::{Entity, Subscription, UniformListScrollHandle};

use crate::state::SharedAppState;
use activity::Period;
use home::HomeViewCache;
use inventory::{InventoryPageCache, InventorySort, InventoryStatusFilter};
use shield::ShieldViewCache;
use stamp::LiveUiStamp;

/// The main window's shell: holds the shared state handle, the open tab, and
/// every filter, input, and pane width the pages paint from.
pub struct AntiBluffMainWindow {
    pub(crate) state: SharedAppState,
    live_stamp: LiveUiStamp,
    pub(crate) stamp_seq: u64,
    pub(crate) inventory_scroll_handle: UniformListScrollHandle,
    pub(crate) inventory_cache: Option<InventoryPageCache>,
    pub(crate) home_cache: Option<HomeViewCache>,
    pub(crate) shield_cache: Option<ShieldViewCache>,
    pub(crate) footer: footer::FooterPresence,
    pub(crate) active_tab: ActiveTab,
    /// Inventory source. Always one ecosystem; the list opens on npm.
    pub(crate) discovery_filter: DiscoveredKind,
    pub(crate) inventory_status: InventoryStatusFilter,
    /// Name order for the inventory table. Ascending until the header is toggled.
    pub(crate) inventory_sort: InventorySort,
    /// `None` is every folder. A path is one project directory; `src:` is a
    /// source label such as `Global npm`.
    pub(crate) inventory_location: Option<String>,
    pub(crate) inventory_page: usize,
    pub(crate) attention_page: usize,
    pub(crate) folder_page: usize,
    /// Section open on the Settings page.
    pub(crate) settings_section: shield::SettingsSection,
    pub(crate) chart_period: Period,
    pub(crate) hovered_bucket: Option<usize>,
    /// Filtered-list index of the inventory row under the pointer.
    pub(crate) inventory_hovered: Option<usize>,
    /// Inventory row expanded to show a package's findings. Keyed by scan spec.
    pub(crate) expanded_inventory: Option<String>,
    // Input states
    /// The watched-folders "Add folder" text field.
    pub(crate) add_folder_input: Entity<InputState>,
    pub(crate) audit_time_input: Entity<InputState>,
    pub(crate) location_query_input: Entity<InputState>,
    // Stage-4 model settings (Settings page)
    pub(crate) jev_url_input: Entity<InputState>,
    pub(crate) jev_key_input: Entity<InputState>,
    pub(crate) jev_model_input: Entity<InputState>,
    pub(crate) jev_temp_input: Entity<InputState>,
    pub(crate) jev_price_in_input: Entity<InputState>,
    pub(crate) jev_price_out_input: Entity<InputState>,
    pub(crate) llm_url_input: Entity<InputState>,
    pub(crate) llm_key_input: Entity<InputState>,
    pub(crate) llm_model_input: Entity<InputState>,
    pub(crate) llm_temp_input: Entity<InputState>,
    pub(crate) llm_price_in_input: Entity<InputState>,
    pub(crate) llm_price_out_input: Entity<InputState>,
    // The Prompt manager's field catalog, built once from the engine's own
    // prompt texts (see `views::prompts::catalog`). The default texts are
    // large, so renders read this instead of rebuilding it.
    pub(crate) prompt_fields: Vec<prompts::PromptField>,
    // The Prompt manager's textareas, keyed by stable field keys. Seeded from
    // the persisted overrides; absent means the engine's calibrated default.
    pub(crate) prompt_inputs: BTreeMap<String, Entity<TextareaState>>,
    /// The Jev question set as drafted: title, the stable key its wording
    /// textareas are filed under, and whether it is sent. Order is the
    /// request order. Seeded from the config's arrangement.
    pub(crate) prompt_questions: Vec<prompts::PromptQuestionSlot>,
    /// One-line title editors for open questions, keyed by the slot's stable
    /// key (created on demand, kept for the session).
    pub(crate) prompt_title_inputs: BTreeMap<String, Entity<InputState>>,
    /// Which Prompt-manager groups, fields, and questions are expanded
    /// (`g:llm`, `f:llm:system`, `q:<storage>`, …). Session state: the pane
    /// opens collapsed and only what the user opens is shown.
    pub(crate) prompt_open: HashSet<String>,

    // Cached text values from InputState
    pub(crate) add_folder_val: String,
    pub(crate) audit_time_val: String,
    // Mirrors of the model settings inputs
    pub(crate) jev_url_val: String,
    pub(crate) jev_key_val: String,
    pub(crate) jev_model_val: String,
    /// The Jev endpoint's protocol as the form holds it: "systemone" or
    /// "openai". Set by the preset buttons or the protocol toggle, saved with
    /// the rest of the form.
    pub(crate) jev_protocol_val: String,
    /// The Jev chat protocol's sampling temperature as the form holds it.
    pub(crate) jev_temp_val: String,
    pub(crate) jev_price_in_val: String,
    pub(crate) jev_price_out_val: String,
    pub(crate) llm_url_val: String,
    pub(crate) llm_key_val: String,
    pub(crate) llm_model_val: String,
    pub(crate) llm_temp_val: String,
    pub(crate) llm_price_in_val: String,
    pub(crate) llm_price_out_val: String,
    /// Narrows the location rail. Not persisted; it only hides folder rows.
    pub(crate) location_query: String,

    /// Pane widths as the user left them. Read through [`Self::pane_width`],
    /// which also holds them to the window's current size.
    sidebar_w: f32,
    inventory_rail_w: f32,
    settings_rail_w: f32,
    /// A pane was dragged and its width is not on disk yet.
    panes_dirty: bool,
    /// Window width at the last render.
    viewport_w: f32,
    /// When the opening logo is done and can leave the tree. Set by the first render.
    splash_until: Option<Instant>,
    /// Whether this window instance should play the opening splash animation
    /// (true on initial app launch, false when reopening a closed window).
    show_splash: bool,

    _subscriptions: Vec<Subscription>,
}

/// What a paged list knows about itself: the window on screen and where it
/// sits in the whole filtered list.
pub(crate) struct PagerFacts {
    /// Stable id prefix for the pager's buttons, unique per list.
    pub(crate) id_base: &'static str,
    /// Zero-based index of the page on screen.
    pub(crate) page: usize,
    /// How many pages the list splits into.
    pub(crate) page_count: usize,
    /// Index of the first on-screen row (0-based), for the `N–M` counter.
    pub(crate) range_start: usize,
    /// Index past the last on-screen row, for the `N–M` counter.
    pub(crate) range_end: usize,
    /// Rows in the whole filtered list.
    pub(crate) total: usize,
}
