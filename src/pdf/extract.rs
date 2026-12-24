use anyhow::{Context, Result};
use lopdf::{Document, Object, ObjectId};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct MergeSource {
    pub path: PathBuf,
    pub pages: Vec<u32>, // 1-indexed
}

pub fn inspect_pdf_page_count(path: &Path) -> Result<u32> {
    let doc = Document::load(path)
        .with_context(|| format!("Gagal membuka PDF (rusak/tidak valid): {}", path.display()))?;
    if doc.is_encrypted() {
        anyhow::bail!(
            "File PDF terenkripsi/dilindungi password: {}",
            path.display()
        );
    }
    Ok(doc.get_pages().len() as u32)
}

/// Membangun PDF baru dari daftar sumber & halaman terpilih tanpa rasterisasi.
pub fn build_pdf_from_sources(sources: &[MergeSource], output_path: &Path) -> Result<()> {
    let mut out_doc = assemble(sources)?;
    let parent = output_path.parent().unwrap_or_else(|| Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    out_doc.save_to(&mut tmp)?;
    tmp.persist_noclobber(output_path)?;
    Ok(())
}
pub fn assemble(sources: &[MergeSource]) -> Result<Document> {
    let mut out_doc = Document::with_version("1.7");
    let pages_id = out_doc.new_object_id();
    let mut kids: Vec<Object> = Vec::new();

    for src in sources {
        let src_doc = Document::load(&src.path)
            .with_context(|| format!("Gagal memuat sumber PDF: {}", src.path.display()))?;
        if src_doc.is_encrypted() {
            anyhow::bail!(
                "PDF terenkripsi tidak didukung tanpa dekripsi: {}",
                src.path.display()
            );
        }

        let src_pages = src_doc.get_pages();
        let mut id_map: BTreeMap<ObjectId, ObjectId> = BTreeMap::new();

        for &page_num in &src.pages {
            let &src_page_id = src_pages.get(&page_num).with_context(|| {
                format!(
                    "Halaman {} tidak ditemukan di {}",
                    page_num,
                    src.path.display()
                )
            })?;

            let new_page_id =
                clone_page_deep(&src_doc, &mut out_doc, src_page_id, pages_id, &mut id_map)?;
            kids.push(Object::Reference(new_page_id));
        }
    }

    let mut pages_dict = lopdf::Dictionary::new();
    pages_dict.set("Type", Object::Name(b"Pages".to_vec()));
    pages_dict.set("Kids", Object::Array(kids.clone()));
    pages_dict.set("Count", Object::Integer(kids.len() as i64));
    out_doc
        .objects
        .insert(pages_id, Object::Dictionary(pages_dict));

    let catalog_id = out_doc.new_object_id();
    let mut catalog_dict = lopdf::Dictionary::new();
    catalog_dict.set("Type", Object::Name(b"Catalog".to_vec()));
    catalog_dict.set("Pages", Object::Reference(pages_id));
    out_doc
        .objects
        .insert(catalog_id, Object::Dictionary(catalog_dict));

    out_doc.trailer.set("Root", Object::Reference(catalog_id));
    out_doc.compress();

    Ok(out_doc)
}

fn clone_page_deep(
    src_doc: &Document,
    out_doc: &mut Document,
    src_page_id: ObjectId,
    parent_pages_id: ObjectId,
    id_map: &mut BTreeMap<ObjectId, ObjectId>,
) -> Result<ObjectId> {
    let page_obj = src_doc.get_object(src_page_id)?.clone();
    let mut page_dict = page_obj.as_dict()?.clone();

    for key in [b"Resources".as_ref(), b"MediaBox", b"CropBox", b"Rotate"] {
        if !page_dict.has(key) {
            if let Some(inherited) = find_inherited_attr(src_doc, src_page_id, key) {
                page_dict.set(key.to_vec(), inherited);
            }
        }
    }

    page_dict.remove(b"Parent");
    page_dict.remove(b"Annots");

    let mut remapped = remap_object(src_doc, out_doc, Object::Dictionary(page_dict), id_map)?;
    remapped.as_dict_mut()?.set("Parent", parent_pages_id);
    Ok(out_doc.add_object(remapped))
}

fn find_inherited_attr(doc: &Document, page_id: ObjectId, key: &[u8]) -> Option<Object> {
    let mut current_id = page_id;
    for _ in 0..128 {
        let dict = doc.get_object(current_id).ok()?.as_dict().ok()?;
        if let Ok(val) = dict.get(key) {
            return Some(val.clone());
        }
        if let Ok(Object::Reference(parent_id)) = dict.get(b"Parent") {
            current_id = *parent_id;
        } else {
            break;
        }
    }
    None
}

fn remap_object(
    src_doc: &Document,
    out_doc: &mut Document,
    obj: Object,
    id_map: &mut BTreeMap<ObjectId, ObjectId>,
) -> Result<Object> {
    match obj {
        Object::Reference(old_id) => {
            if let Some(&mapped_id) = id_map.get(&old_id) {
                return Ok(Object::Reference(mapped_id));
            }
            let new_id = out_doc.new_object_id();
            id_map.insert(old_id, new_id);

            let referenced = src_doc.get_object(old_id)?.clone();
            let remapped_child = remap_object(src_doc, out_doc, referenced, id_map)?;
            out_doc.objects.insert(new_id, remapped_child);
            Ok(Object::Reference(new_id))
        }
        Object::Array(arr) => {
            let mut new_arr = Vec::with_capacity(arr.len());
            for item in arr {
                new_arr.push(remap_object(src_doc, out_doc, item, id_map)?);
            }
            Ok(Object::Array(new_arr))
        }
        Object::Dictionary(dict) => {
            let mut new_dict = lopdf::Dictionary::new();
            for (k, v) in dict.iter() {
                new_dict.set(
                    k.clone(),
                    remap_object(src_doc, out_doc, v.clone(), id_map)?,
                );
            }
            Ok(Object::Dictionary(new_dict))
        }
        Object::Stream(mut stream) => {
            let new_dict_obj =
                remap_object(src_doc, out_doc, Object::Dictionary(stream.dict), id_map)?;
            stream.dict = new_dict_obj.as_dict()?.clone();
            Ok(Object::Stream(stream))
        }
        other => Ok(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::dictionary;

    fn source(path: &Path, widths: &[i64]) -> Result<()> {
        let mut doc = Document::with_version("1.7");
        let root = doc.new_object_id();
        let mut kids = Vec::new();
        for &width in widths {
            let page = doc.add_object(dictionary! {
                "Type" => "Page", "Parent" => root,
                "MediaBox" => vec![0.into(), 0.into(), width.into(), 720.into()],
            });
            kids.push(page.into());
        }
        doc.objects.insert(
            root,
            dictionary! {
                "Type" => "Pages", "Kids" => kids, "Count" => widths.len() as i64,
                "Rotate" => 90, "CropBox" => vec![10.into(),20.into(),300.into(),700.into()],
            }
            .into(),
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
        doc.trailer.set("Root", catalog);
        doc.save(path)?;
        Ok(())
    }

    #[test]
    fn merged_pages_keep_order_and_repetitions_across_sources() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let first = dir.path().join("first.pdf");
        let second = dir.path().join("second.pdf");
        source(&first, &[400, 500])?;
        source(&second, &[600])?;
        let output = dir.path().join("merged.pdf");
        build_pdf_from_sources(
            &[
                MergeSource {
                    path: first,
                    pages: vec![2, 1, 2],
                },
                MergeSource {
                    path: second,
                    pages: vec![1],
                },
            ],
            &output,
        )?;
        let doc = Document::load(output)?;
        let parent = doc.catalog()?.get(b"Pages")?.as_reference()?;
        let mut widths = Vec::new();
        for id in doc.get_pages().values() {
            let page = doc.get_dictionary(*id)?;
            assert_eq!(page.get(b"Parent")?.as_reference()?, parent);
            assert_eq!(page.get(b"Rotate")?.as_i64()?, 90);
            let crop = page
                .get(b"CropBox")?
                .as_array()?
                .iter()
                .map(Object::as_i64)
                .collect::<lopdf::Result<Vec<_>>>()?;
            assert_eq!(crop, [10, 20, 300, 700]);
            widths.push(page.get(b"MediaBox")?.as_array()?[2].as_i64()?);
        }
        assert_eq!(widths, [500, 400, 500, 600]);
        Ok(())
    }
}
