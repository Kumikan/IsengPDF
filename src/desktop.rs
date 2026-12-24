use anyhow::{ensure, Result};
use std::{path::Path, ptr::null};
use windows_sys::Win32::{
    Foundation::GlobalFree,
    Graphics::Gdi::*,
    Storage::Xps::*,
    System::Registry::*,
    UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::GetActiveWindow, Shell::ShellExecuteW},
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn register() -> Result<()> {
    let exe = std::env::current_exe()?;
    let exe = exe
        .to_str()
        .ok_or_else(|| anyhow::anyhow!("Lokasi tidak valid"))?;
    let cmd = format!("\"{exe}\" \"%1\"");
    let icon = format!("\"{exe}\",0");
    for (path, name, value) in [
        (
            r"Software\Classes\IsengPDF.Document",
            "",
            "Dokumen Iseng PDF",
        ),
        (
            r"Software\Classes\IsengPDF.Document\DefaultIcon",
            "",
            icon.as_str(),
        ),
        (
            r"Software\Classes\IsengPDF.Document\shell\open\command",
            "",
            cmd.as_str(),
        ),
        (
            r"Software\IsengPDF\Capabilities",
            "ApplicationName",
            "Iseng PDF",
        ),
        (
            r"Software\IsengPDF\Capabilities",
            "ApplicationDescription",
            "Baca dan olah PDF secara lokal",
        ),
        (
            r"Software\IsengPDF\Capabilities\FileAssociations",
            ".pdf",
            "IsengPDF.Document",
        ),
        (
            r"Software\RegisteredApplications",
            "Iseng PDF",
            r"Software\IsengPDF\Capabilities",
        ),
    ] {
        let data = wide(value);
        ensure!(
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    wide(path).as_ptr(),
                    wide(name).as_ptr(),
                    REG_SZ,
                    data.as_ptr().cast(),
                    (data.len() * 2) as u32,
                )
            } == 0,
            "Registrasi gagal"
        );
    }
    let launched = unsafe {
        ShellExecuteW(
            GetActiveWindow(),
            null(),
            wide("ms-settings:defaultapps?registeredAppUser=Iseng%20PDF").as_ptr(),
            null(),
            null(),
            1,
        )
    };
    ensure!(launched as isize > 32, "Pengaturan gagal dibuka");
    Ok(())
}

struct Printer(PRINTDLGW);
impl Drop for Printer {
    fn drop(&mut self) {
        unsafe {
            if !self.0.hDC.is_null() {
                DeleteDC(self.0.hDC);
            }
            for h in [self.0.hDevMode, self.0.hDevNames] {
                if !h.is_null() {
                    GlobalFree(h);
                }
            }
        }
    }
}
pub fn print(path: &Path, current: u16) -> Result<()> {
    let doc = crate::pdf::dpi::bind_pdfium()?.load_pdf_from_file(path, None)?;
    let count = doc.pages().len();
    ensure!(count > 0, "PDF kosong");
    unsafe {
        let mut printer = Printer(PRINTDLGW {
            lStructSize: std::mem::size_of::<PRINTDLGW>() as u32,
            hwndOwner: GetActiveWindow(),
            Flags: PD_RETURNDC | PD_NOSELECTION | PD_USEDEVMODECOPIESANDCOLLATE,
            nFromPage: current,
            nToPage: current,
            nMinPage: 1,
            nMaxPage: count,
            nCopies: 1,
            ..Default::default()
        });
        let dlg = &mut printer.0;
        if PrintDlgW(dlg) == 0 {
            ensure!(CommDlgExtendedError() == 0, "Dialog gagal");
            return Ok(());
        }
        let dc = dlg.hDC;
        let range = if dlg.Flags & PD_PAGENUMS != 0 {
            dlg.nFromPage..=dlg.nToPage
        } else {
            1..=count
        };
        let name = wide("Iseng PDF");
        let info = DOCINFOW {
            cbSize: std::mem::size_of::<DOCINFOW>() as i32,
            lpszDocName: name.as_ptr(),
            ..Default::default()
        };
        ensure!(StartDocW(dc, &info) > 0, "Pencetakan gagal");
        let result = (|| -> Result<()> {
            let (w, h) = (
                GetDeviceCaps(dc, HORZRES as i32),
                GetDeviceCaps(dc, VERTRES as i32),
            );
            ensure!(w > 0 && h > 0, "Ukuran tidak valid");
            for n in range {
                let page = doc.pages().get(n - 1)?;
                let bitmap = page.render_with_config(
                    &pdfium_render::prelude::PdfRenderConfig::new()
                        .set_target_width(w.min(2480))
                        .set_maximum_height(h.min(3508)),
                )?;
                let mut pix = bitmap.as_image().to_rgba8();
                for p in pix.pixels_mut() {
                    p.0.swap(0, 2);
                }
                let (a, b) = (pix.width() as i32, pix.height() as i32);
                let scale = (w as f32 / a as f32).min(h as f32 / b as f32);
                let (x, y) = ((a as f32 * scale) as i32, (b as f32 * scale) as i32);
                let mut bi = BITMAPINFO::default();
                bi.bmiHeader = BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: a,
                    biHeight: -b,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                };
                ensure!(StartPage(dc) > 0, "Halaman gagal");
                SetStretchBltMode(dc, HALFTONE);
                ensure!(
                    StretchDIBits(
                        dc,
                        (w - x) / 2,
                        (h - y) / 2,
                        x,
                        y,
                        0,
                        0,
                        a,
                        b,
                        pix.as_ptr().cast(),
                        &bi,
                        DIB_RGB_COLORS,
                        SRCCOPY
                    ) > 0,
                    "Gambar gagal"
                );
                ensure!(EndPage(dc) > 0, "Halaman gagal");
            }
            ensure!(EndDoc(dc) > 0, "Pencetakan gagal");
            Ok(())
        })();
        if result.is_err() {
            AbortDoc(dc);
        }
        result
    }
}
