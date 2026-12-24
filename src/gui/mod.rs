pub mod convert;
pub mod dpi;
pub mod edit;
pub mod extract;
pub mod images;
pub mod merge;
pub mod reader;
pub mod settings;
pub mod split;

use crate::pdf::extract::inspect_pdf_page_count;
use crate::state::{ActiveTab, AppState, FileEntry};
use crate::utils::files::{is_office_file, is_pdf_file};
use std::path::PathBuf;

pub fn build_pdf_entry(path: PathBuf) -> FileEntry {
    match inspect_pdf_page_count(&path) {
        Ok(pages) => FileEntry {
            path,
            page_count: Some(pages),
            page_range_input: String::new(),
            is_office: false,
            error_msg: None,
        },
        Err(e) => FileEntry {
            path,
            page_count: None,
            page_range_input: String::new(),
            is_office: false,
            error_msg: Some(e.to_string()),
        },
    }
}

pub fn build_mixed_entry(path: PathBuf) -> Option<FileEntry> {
    if is_pdf_file(&path) {
        Some(build_pdf_entry(path))
    } else if is_office_file(&path) {
        Some(FileEntry {
            path,
            page_count: None,
            page_range_input: String::new(),
            is_office: true,
            error_msg: None,
        })
    } else {
        None
    }
}

pub fn handle_dropped_files(state: &mut AppState, paths: Vec<PathBuf>) {
    match state.active_tab {
        ActiveTab::Edit => state.editor.add(paths),
        ActiveTab::Extract => {
            for p in paths.into_iter().filter(|p| is_pdf_file(p)) {
                state.page_files.push(build_pdf_entry(p));
            }
        }
        ActiveTab::Merge => {
            for p in paths {
                if let Some(entry) = build_mixed_entry(p) {
                    state.merge_files.push(entry);
                }
            }
        }
        ActiveTab::Split => {
            if let Some(p) = paths.into_iter().find(|p| is_pdf_file(p)) {
                state.split_index = state.page_files.len();
                state.page_files.push(build_pdf_entry(p));
            }
        }
        ActiveTab::OfficeToPdf => {
            for p in paths.into_iter().filter(|p| is_office_file(p)) {
                state.office_files.push(FileEntry {
                    path: p,
                    page_count: None,
                    page_range_input: String::new(),
                    is_office: true,
                    error_msg: None,
                });
            }
        }
        ActiveTab::DpiOptimize => {
            for p in paths.into_iter().filter(|p| is_pdf_file(p)) {
                state.dpi_files.push(build_pdf_entry(p));
            }
        }
        ActiveTab::Reader => {
            if let Some(path) = paths.into_iter().find(|p| is_pdf_file(p)) {
                state.reader.open(path);
            }
        }
        ActiveTab::Images => state.images.add_dropped(paths),
        ActiveTab::Settings => {}
    }
}
