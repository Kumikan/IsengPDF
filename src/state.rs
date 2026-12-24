use crate::office::com_converter::OfficeAvailability;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Reader,
    Edit,
    Images,
    Extract,
    Merge,
    Split,
    OfficeToPdf,
    DpiOptimize,
    Settings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub dark_mode: bool,
    pub default_output_dir: Option<PathBuf>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            dark_mode: true,
            default_output_dir: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub path: PathBuf,
    pub page_count: Option<u32>,
    pub page_range_input: String,
    pub is_office: bool,
    pub error_msg: Option<String>,
}

impl FileEntry {
    pub fn file_name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| self.path.display().to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitMode {
    EveryPage,
    EveryNPages,
    SingleRange,
    MultipleGroups,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DpiMode {
    RasterizePdfToPdf,
    Target,
    LosslessOptimize,
    ImagesOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RasterFormat {
    Jpeg,
    Png,
}

pub enum WorkerMessage {
    Progress {
        current: usize,
        total: usize,
        detail: String,
    },
    Log(String),
    Finished {
        success: bool,
        summary: String,
    },
}

pub struct JobHandle {
    pub cancel_flag: Arc<AtomicBool>,
}

pub struct AppState {
    pub editor: crate::gui::edit::Editor,
    pub target_kb: u32,
    pub reader: crate::gui::reader::Reader,
    pub preview: Option<crate::gui::reader::Reader>,
    pub images: crate::gui::images::Images,
    pub active_tab: ActiveTab,
    pub settings: AppSettings,
    pub office_avail: OfficeAvailability,
    pub pdfium_available: bool,

    // Extract tab
    pub page_files: Vec<FileEntry>,
    pub page_output_dir: Option<PathBuf>,

    // Merge tab
    pub merge_files: Vec<FileEntry>,
    pub merge_output_file: Option<PathBuf>,

    // Split tab
    pub split_index: usize,
    pub split_mode: SplitMode,
    pub split_every_n: u32,
    pub split_range_input: String,

    // Office to PDF tab
    pub office_files: Vec<FileEntry>,
    pub office_merge_output: bool,
    pub office_output_dir: Option<PathBuf>,

    // DPI & Optimization tab
    pub dpi_files: Vec<FileEntry>,
    pub dpi_mode: DpiMode,
    pub target_dpi: u32,
    pub custom_dpi_input: String,
    pub raster_format: RasterFormat,
    pub jpeg_quality: u8,
    pub grayscale: bool,
    pub dpi_output_dir: Option<PathBuf>,

    // Worker status
    pub is_busy: bool,
    pub progress_fraction: f32,
    pub progress_label: String,
    pub logs: Vec<String>,
    pub last_banner: Option<(bool, String)>,
    pub active_job: Option<JobHandle>,
}
