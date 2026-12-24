use super::extract::{assemble, MergeSource};
use anyhow::{ensure, Result};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Default)]
pub struct Options {
    pub paper: usize,
    pub margin: u32,
    pub numbers: bool,
    pub mark: String,
    pub signature: Option<PathBuf>,
    pub sign_page: usize,
}

pub fn protect(doc: &mut Document, password: &str) -> Result<()> {
    use lopdf::{
        encryption::crypt_filters::{Aes256CryptFilter, CryptFilter},
        EncryptionState, EncryptionVersion, Permissions,
    };
    use std::{collections::BTreeMap, sync::Arc};
    ensure!(
        !password.trim().is_empty() && password.len() <= 127,
        "Kata sandi harus berisi 1–127 byte."
    );
    let key = rand::random::<[u8; 32]>();
    let filter: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
    let state = EncryptionState::try_from(EncryptionVersion::V5 {
        encrypt_metadata: true,
        crypt_filters: BTreeMap::from([(b"StdCF".to_vec(), filter)]),
        file_encryption_key: &key,
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: password,
        user_password: password,
        permissions: Permissions::all(),
    })?;
    doc.version = "2.0".into();
    doc.encrypt(&state)?;
    Ok(())
}

fn signature(doc: &mut Document, path: &Path) -> Result<(ObjectId, f32)> {
    let img = image::open(path)?.thumbnail(1200, 600);
    let (w, h) = (img.width(), img.height());
    ensure!(w > 0 && h > 0, "Gambar kosong.");
    let mask=doc.add_object(Stream::new(dictionary!{"Type"=>"XObject","Subtype"=>"Image","Width"=>w,"Height"=>h,"ColorSpace"=>"DeviceGray","BitsPerComponent"=>8},img.to_rgba8().pixels().map(|p|p[3]).collect()));
    let id=doc.add_object(Stream::new(dictionary!{"Type"=>"XObject","Subtype"=>"Image","Width"=>w,"Height"=>h,"ColorSpace"=>"DeviceRGB","BitsPerComponent"=>8,"SMask"=>mask},img.to_rgb8().into_raw()));
    Ok((id, h as f32 / w as f32))
}

fn resource(
    doc: &Document,
    res: &mut Dictionary,
    kind: &str,
    name: &str,
    id: ObjectId,
) -> Result<()> {
    let mut items = match res.get(kind.as_bytes()) {
        Ok(obj) => doc.dereference(obj)?.1.as_dict()?.clone(),
        Err(_) => Dictionary::new(),
    };
    ensure!(!items.has(name.as_bytes()), "Nama sumber daya PDF bentrok.");
    items.set(name, id);
    res.set(kind, items);
    Ok(())
}

pub fn compose(
    sources: &[MergeSource],
    angles: &[i64],
    opt: &Options,
    cancel: &AtomicBool,
) -> Result<Document> {
    ensure!(!angles.is_empty(), "Tambahkan halaman.");
    ensure!(
        opt.mark.bytes().all(|b| (32..=126).contains(&b)) && opt.mark.len() <= 80,
        "Gunakan maksimum 80 karakter Latin dasar untuk watermark."
    );
    ensure!(!cancel.load(Ordering::Relaxed), "Dibatalkan.");
    let mut doc = assemble(sources)?;
    let font =
        doc.add_object(dictionary! {"Type"=>"Font","Subtype"=>"Type1","BaseFont"=>"Helvetica"});
    let alpha = doc.add_object(dictionary! {"Type"=>"ExtGState","ca"=>0.25f32});
    let sign = opt
        .signature
        .as_ref()
        .map(|p| signature(&mut doc, p))
        .transpose()?;
    let pages = doc.get_pages();
    ensure!(pages.len() == angles.len(), "Jumlah halaman berubah.");
    for ((n, id), turn) in pages.into_iter().zip(angles) {
        ensure!(!cancel.load(Ordering::Relaxed), "Dibatalkan.");
        let mut page = doc.get_dictionary(id)?.clone();
        let rect = doc
            .dereference(page.get(b"CropBox").or_else(|_| page.get(b"MediaBox"))?)?
            .1
            .as_array()?;
        ensure!(rect.len() == 4, "Ukuran halaman tidak valid.");
        let mut b = [0.; 4];
        for (v, obj) in b.iter_mut().zip(rect) {
            *v = doc.dereference(obj)?.1.as_float()?;
        }
        let m = opt.margin as f32 * 72. / 25.4;
        let (x, y, w, h) = (
            b[0] + m,
            b[1] + m,
            b[2] - b[0] - 2. * m,
            b[3] - b[1] - 2. * m,
        );
        ensure!(w > 1. && h > 1., "Margin terlalu besar untuk halaman {n}.");
        let rot = (page
            .get(b"Rotate")
            .ok()
            .and_then(|v| doc.dereference(v).ok()?.1.as_i64().ok())
            .unwrap_or(0)
            .rem_euclid(360)
            + turn)
            .rem_euclid(360);
        let (rw, rh, mat) = match rot {
            0 => (w, h, [1., 0., 0., 1., -x, -y]),
            90 => (h, w, [0., -1., 1., 0., -y, x + w]),
            180 => (w, h, [-1., 0., 0., -1., x + w, y + h]),
            270 => (h, w, [0., 1., -1., 0., y + h, -x]),
            _ => anyhow::bail!("Rotasi tidak didukung."),
        };
        let (mut pw, mut ph) = match opt.paper {
            1 => (595.276, 841.89),
            2 => (595.276, 935.433),
            3 => (612., 792.),
            _ => (rw, rh),
        };
        if opt.paper != 0 && rw > rh {
            std::mem::swap(&mut pw, &mut ph);
        }
        let s = (pw / rw).min(ph / rh);
        let (dx, dy) = ((pw - rw * s) / 2., (ph - rh * s) / 2.);
        let [a, b, c, d, e, f] = mat.map(|v| v * s);
        let prefix = format!(
            "q\n{dx:.5} {dy:.5} {:.5} {:.5} re W n\n{a:.5} {b:.5} {c:.5} {d:.5} {:.5} {:.5} cm\n",
            rw * s,
            rh * s,
            e + dx,
            f + dy
        );
        let mut suffix = String::from("\nQ\n");
        let mut res = match page.get(b"Resources") {
            Ok(r) => doc.dereference(r)?.1.as_dict()?.clone(),
            Err(_) => Dictionary::new(),
        };
        if opt.numbers || !opt.mark.is_empty() {
            resource(&doc, &mut res, "Font", "IsengLabel", font)?;
        }
        if opt.numbers {
            suffix += &format!(
                "q BT /IsengLabel 10 Tf {:.3} 12 Td ({n}) Tj ET Q\n",
                pw / 2. - 3. * n.to_string().len() as f32
            );
        }
        if !opt.mark.is_empty() {
            resource(&doc, &mut res, "ExtGState", "IsengAlpha", alpha)?;
            let size = (pw * 0.8 / opt.mark.len() as f32).min(52.);
            let label = opt
                .mark
                .replace('\\', "\\\\")
                .replace('(', "\\(")
                .replace(')', "\\)");
            suffix+=&format!("q /IsengAlpha gs 0.25 g BT /IsengLabel {size:.3} Tf {:.3} {:.3} Td ({label}) Tj ET Q\n",(pw-size*opt.mark.len() as f32*0.56)/2.,ph/2.);
        }
        if let Some((img, ratio)) = sign {
            if n as usize == opt.sign_page.clamp(1, angles.len()) {
                resource(&doc, &mut res, "XObject", "IsengSign", img)?;
                let sw = (pw * 0.24).min(ph * 0.14 / ratio);
                suffix += &format!(
                    "q {sw:.4} 0 0 {:.4} {:.4} {:.4} cm /IsengSign Do Q\n",
                    sw * ratio,
                    pw * 0.93 - sw,
                    ph * 0.08
                );
            }
        }
        let mut content = vec![Object::Reference(
            doc.add_object(Stream::new(dictionary! {}, prefix.into_bytes())),
        )];
        content.extend(doc.get_page_contents(id).into_iter().map(Object::Reference));
        content.push(
            doc.add_object(Stream::new(dictionary! {}, suffix.into_bytes()))
                .into(),
        );
        page.set("Contents", content);
        page.set("Resources", res);
        page.set("MediaBox", vec![0.into(), 0.into(), pw.into(), ph.into()]);
        for k in ["CropBox", "Rotate", "BleedBox", "ArtBox", "TrimBox"] {
            page.remove(k.as_bytes());
        }
        doc.objects.insert(id, Object::Dictionary(page));
    }
    doc.prune_objects();
    doc.compress();
    Ok(doc)
}

pub fn save(mut doc: Document, out: &Path, cancel: &AtomicBool) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(out.parent().unwrap_or(Path::new(".")))?;
    doc.save_to(&mut tmp)?;
    ensure!(!cancel.load(Ordering::Relaxed), "Dibatalkan.");
    tmp.persist_noclobber(out).map_err(|_| {
        anyhow::anyhow!("Gagal menyimpan. Pilih nama baru dan folder yang dapat ditulis.")
    })?;
    Ok(())
}
