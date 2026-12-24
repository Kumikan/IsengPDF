use anyhow::{bail, Context, Result};
use std::path::Path;
use windows::core::{BSTR, GUID, HRESULT, PCWSTR, VARIANT};
use windows::Win32::System::Com::{
    CLSIDFromProgID, CoCreateInstance, CoInitializeEx, CoUninitialize, IDispatch,
    CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, DISPATCH_METHOD, DISPATCH_PROPERTYGET,
    DISPATCH_PROPERTYPUT, DISPPARAMS,
};
use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
use windows::Win32::System::Variant::VariantClear;

#[derive(Debug, Clone, Copy, Default)]
pub struct OfficeAvailability {
    pub word: bool,
    pub excel: bool,
    pub powerpoint: bool,
}

impl OfficeAvailability {
    pub fn any(&self) -> bool {
        self.word || self.excel || self.powerpoint
    }
}

pub fn detect_installed_office() -> OfficeAvailability {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let avail = OfficeAvailability {
            word: check_progid("Word.Application"),
            excel: check_progid("Excel.Application"),
            powerpoint: check_progid("PowerPoint.Application"),
        };
        if hr.is_ok() {
            CoUninitialize();
        }
        avail
    }
}

unsafe fn check_progid(prog_id: &str) -> bool {
    let wide: Vec<u16> = prog_id.encode_utf16().chain(std::iter::once(0)).collect();
    CLSIDFromProgID(PCWSTR(wide.as_ptr())).is_ok()
}

pub fn convert_office_to_pdf(input_path: &Path, output_pdf: &Path) -> Result<()> {
    let ext = input_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let abs_in = std::fs::canonicalize(input_path)
        .with_context(|| format!("Path input tidak valid: {}", input_path.display()))?;
    let clean_in = abs_in
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string();

    let out_parent = output_pdf.parent().unwrap_or_else(|| Path::new("."));
    let work = tempfile::tempdir_in(out_parent)?;
    let abs_out_dir = std::fs::canonicalize(work.path())?;
    let clean_out = abs_out_dir
        .join("office.pdf")
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string();

    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if hr.is_err() && hr != HRESULT(0x00000001) {
            bail!("Gagal inisialisasi COM STA: {:?}", hr);
        }

        let res = match ext.as_str() {
            "doc" | "docx" | "rtf" => convert_word(&clean_in, &clean_out),
            "xls" | "xlsx" | "xlsm" => convert_excel(&clean_in, &clean_out),
            "ppt" | "pptx" => convert_powerpoint(&clean_in, &clean_out),
            _ => bail!("Ekstensi Office tidak didukung: .{}", ext),
        };

        CoUninitialize();
        res?;
    }
    let mut doc = lopdf::Document::load(work.path().join("office.pdf"))?;
    doc.trailer.remove(b"Info");
    if let Ok(root) = doc.catalog_mut() {
        root.remove(b"Metadata");
    }
    doc.prune_objects();
    crate::pdf::edit::save(doc, output_pdf, &std::sync::atomic::AtomicBool::new(false))
}

unsafe fn create_dispatch(prog_id: &str) -> Result<IDispatch> {
    let wide: Vec<u16> = prog_id.encode_utf16().chain(std::iter::once(0)).collect();
    let clsid = CLSIDFromProgID(PCWSTR(wide.as_ptr()))
        .with_context(|| format!("{} tidak terinstal di sistem ini.", prog_id))?;
    let disp: IDispatch = CoCreateInstance(&clsid, None, CLSCTX_LOCAL_SERVER)
        .with_context(|| format!("Gagal menjalankan proses COM {}", prog_id))?;
    Ok(disp)
}

unsafe fn get_dispid(disp: &IDispatch, name: &str) -> Result<i32> {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut dispid = 0i32;
    disp.GetIDsOfNames(
        &GUID::zeroed(),
        &PCWSTR(wide.as_ptr()),
        1,
        0x0409,
        &mut dispid,
    )?;
    Ok(dispid)
}

unsafe fn set_prop_i4(disp: &IDispatch, name: &str, val: i32) -> Result<()> {
    let dispid = get_dispid(disp, name)?;
    let mut arg = VARIANT::from(val);

    let mut named_arg = DISPID_PROPERTYPUT;
    let params = DISPPARAMS {
        rgvarg: &mut arg,
        rgdispidNamedArgs: &mut named_arg,
        cArgs: 1,
        cNamedArgs: 1,
    };
    disp.Invoke(
        dispid,
        &GUID::zeroed(),
        0x0409,
        DISPATCH_PROPERTYPUT,
        &params,
        None,
        None,
        None,
    )?;
    Ok(())
}

unsafe fn get_prop_dispatch(disp: &IDispatch, name: &str) -> Result<IDispatch> {
    let dispid = get_dispid(disp, name)?;
    let params = DISPPARAMS::default();
    let mut result = VARIANT::default();
    disp.Invoke(
        dispid,
        &GUID::zeroed(),
        0x0409,
        DISPATCH_PROPERTYGET,
        &params,
        Some(&mut result),
        None,
        None,
    )?;
    let sub = IDispatch::try_from(&result)
        .with_context(|| format!("Properti {} tidak mengembalikan IDispatch", name));
    let _ = VariantClear(&mut result);
    sub
}

unsafe fn quit_app(app: &IDispatch) {
    if let Ok(quit_id) = get_dispid(app, "Quit") {
        let params = DISPPARAMS::default();
        let _ = app.Invoke(
            quit_id,
            &GUID::zeroed(),
            0x0409,
            DISPATCH_METHOD,
            &params,
            None,
            None,
            None,
        );
    }
}

unsafe fn convert_word(in_path: &str, out_path: &str) -> Result<()> {
    let app = create_dispatch("Word.Application")?;
    let _ = set_prop_i4(&app, "Visible", 0);
    let _ = set_prop_i4(&app, "DisplayAlerts", 0);

    let docs = get_prop_dispatch(&app, "Documents")?;
    let open_id = get_dispid(&docs, "Open")?;

    let mut args = [
        VARIANT::from(BSTR::from("")),
        VARIANT::from(false),
        VARIANT::from(true),
        VARIANT::from(false),
        VARIANT::from(BSTR::from(in_path)),
    ];
    let params = DISPPARAMS {
        rgvarg: args.as_mut_ptr(),
        cArgs: args.len() as u32,
        ..Default::default()
    };

    let mut doc_var = VARIANT::default();
    let open_res = docs.Invoke(
        open_id,
        &GUID::zeroed(),
        0x0409,
        DISPATCH_METHOD,
        &params,
        Some(&mut doc_var),
        None,
        None,
    );
    for a in &mut args {
        let _ = VariantClear(a);
    }

    if let Err(e) = open_res {
        quit_app(&app);
        bail!("Gagal membuka dokumen Word (terkunci/berpassword): {:?}", e);
    }

    let doc = match IDispatch::try_from(&doc_var) {
        Ok(d) => d,
        Err(_) => {
            let _ = VariantClear(&mut doc_var);
            quit_app(&app);
            bail!("Dokumen Word kosong atau gagal dimuat");
        }
    };

    let export_id = get_dispid(&doc, "ExportAsFixedFormat")?;
    let mut exp_args = [VARIANT::from(17i32), VARIANT::from(BSTR::from(out_path))];
    let exp_params = DISPPARAMS {
        rgvarg: exp_args.as_mut_ptr(),
        cArgs: 2,
        ..Default::default()
    };
    let exp_res = doc.Invoke(
        export_id,
        &GUID::zeroed(),
        0x0409,
        DISPATCH_METHOD,
        &exp_params,
        None,
        None,
        None,
    );
    for a in &mut exp_args {
        let _ = VariantClear(a);
    }

    if let Ok(close_id) = get_dispid(&doc, "Close") {
        let mut c_args = [VARIANT::from(0i32)];
        let c_params = DISPPARAMS {
            rgvarg: c_args.as_mut_ptr(),
            cArgs: 1,
            ..Default::default()
        };
        let _ = doc.Invoke(
            close_id,
            &GUID::zeroed(),
            0x0409,
            DISPATCH_METHOD,
            &c_params,
            None,
            None,
            None,
        );
    }
    let _ = VariantClear(&mut doc_var);
    quit_app(&app);

    exp_res.context("Gagal mengekspor dokumen Word ke PDF")
}

unsafe fn convert_excel(in_path: &str, out_path: &str) -> Result<()> {
    let app = create_dispatch("Excel.Application")?;
    let _ = set_prop_i4(&app, "Visible", 0);
    let _ = set_prop_i4(&app, "DisplayAlerts", 0);

    let books = get_prop_dispatch(&app, "Workbooks")?;
    let open_id = get_dispid(&books, "Open")?;

    let mut args = [
        VARIANT::from(true),
        VARIANT::from(0i32),
        VARIANT::from(BSTR::from(in_path)),
    ];
    let params = DISPPARAMS {
        rgvarg: args.as_mut_ptr(),
        cArgs: 3,
        ..Default::default()
    };
    let mut wb_var = VARIANT::default();
    let open_res = books.Invoke(
        open_id,
        &GUID::zeroed(),
        0x0409,
        DISPATCH_METHOD,
        &params,
        Some(&mut wb_var),
        None,
        None,
    );
    for a in &mut args {
        let _ = VariantClear(a);
    }

    if let Err(e) = open_res {
        quit_app(&app);
        bail!(
            "Gagal membuka workbook Excel (terkunci/berpassword): {:?}",
            e
        );
    }

    let wb = match IDispatch::try_from(&wb_var) {
        Ok(w) => w,
        Err(_) => {
            let _ = VariantClear(&mut wb_var);
            quit_app(&app);
            bail!("Workbook Excel kosong atau gagal dimuat");
        }
    };

    let export_id = get_dispid(&wb, "ExportAsFixedFormat")?;
    let mut exp_args = [VARIANT::from(BSTR::from(out_path)), VARIANT::from(0i32)];
    let exp_params = DISPPARAMS {
        rgvarg: exp_args.as_mut_ptr(),
        cArgs: 2,
        ..Default::default()
    };
    let exp_res = wb.Invoke(
        export_id,
        &GUID::zeroed(),
        0x0409,
        DISPATCH_METHOD,
        &exp_params,
        None,
        None,
        None,
    );
    for a in &mut exp_args {
        let _ = VariantClear(a);
    }

    if let Ok(close_id) = get_dispid(&wb, "Close") {
        let mut c_args = [VARIANT::from(false)];
        let c_params = DISPPARAMS {
            rgvarg: c_args.as_mut_ptr(),
            cArgs: 1,
            ..Default::default()
        };
        let _ = wb.Invoke(
            close_id,
            &GUID::zeroed(),
            0x0409,
            DISPATCH_METHOD,
            &c_params,
            None,
            None,
            None,
        );
    }
    let _ = VariantClear(&mut wb_var);
    quit_app(&app);

    exp_res.context("Gagal mengekspor Excel ke PDF")
}

unsafe fn convert_powerpoint(in_path: &str, out_path: &str) -> Result<()> {
    let app = create_dispatch("PowerPoint.Application")?;
    let _ = set_prop_i4(&app, "DisplayAlerts", 1);

    let pres_col = get_prop_dispatch(&app, "Presentations")?;
    let open_id = get_dispid(&pres_col, "Open")?;

    let mut args = [
        VARIANT::from(0i32),
        VARIANT::from(0i32),
        VARIANT::from(-1i32),
        VARIANT::from(BSTR::from(in_path)),
    ];
    let params = DISPPARAMS {
        rgvarg: args.as_mut_ptr(),
        cArgs: 4,
        ..Default::default()
    };
    let mut pres_var = VARIANT::default();
    let open_res = pres_col.Invoke(
        open_id,
        &GUID::zeroed(),
        0x0409,
        DISPATCH_METHOD,
        &params,
        Some(&mut pres_var),
        None,
        None,
    );
    for a in &mut args {
        let _ = VariantClear(a);
    }

    if let Err(e) = open_res {
        quit_app(&app);
        bail!("Gagal membuka presentasi PowerPoint: {:?}", e);
    }

    let pres = match IDispatch::try_from(&pres_var) {
        Ok(p) => p,
        Err(_) => {
            let _ = VariantClear(&mut pres_var);
            quit_app(&app);
            bail!("Presentasi PowerPoint kosong atau gagal dimuat");
        }
    };

    let save_id = get_dispid(&pres, "SaveAs")?;
    let mut save_args = [VARIANT::from(32i32), VARIANT::from(BSTR::from(out_path))];
    let save_params = DISPPARAMS {
        rgvarg: save_args.as_mut_ptr(),
        cArgs: 2,
        ..Default::default()
    };
    let save_res = pres.Invoke(
        save_id,
        &GUID::zeroed(),
        0x0409,
        DISPATCH_METHOD,
        &save_params,
        None,
        None,
        None,
    );
    for a in &mut save_args {
        let _ = VariantClear(a);
    }

    if let Ok(close_id) = get_dispid(&pres, "Close") {
        let params = DISPPARAMS::default();
        let _ = pres.Invoke(
            close_id,
            &GUID::zeroed(),
            0x0409,
            DISPATCH_METHOD,
            &params,
            None,
            None,
            None,
        );
    }
    let _ = VariantClear(&mut pres_var);
    quit_app(&app);

    save_res.context("Gagal menyimpan PowerPoint ke PDF")
}
