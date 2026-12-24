use anyhow::{bail, Result};

/// Mem-parsing string rentang halaman (1-indexed), mendukung "1-5,8,10-12", "5,1,3", "1,1,2".
pub fn parse_page_ranges(input: &str, max_pages: u32) -> Result<Vec<u32>> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok((1..=max_pages).collect());
    }

    let mut result = Vec::new();
    for part in trimmed.split(',') {
        let token = part.trim();
        if token.is_empty() {
            continue;
        }

        if let Some((start_str, end_str)) = token.split_once('-') {
            let start: u32 = start_str
                .trim()
                .parse()
                .map_err(|_| anyhow::anyhow!("Angka awal tidak valid: '{}'", start_str))?;
            let end: u32 = end_str
                .trim()
                .parse()
                .map_err(|_| anyhow::anyhow!("Angka akhir tidak valid: '{}'", end_str))?;

            if start == 0 || end == 0 {
                bail!("Nomor halaman dimulai dari 1 (ditemukan 0).");
            }
            if start > max_pages || end > max_pages {
                bail!(
                    "Rentang {}-{} melebihi total halaman dokumen ({}).",
                    start,
                    end,
                    max_pages
                );
            }

            if start <= end {
                for p in start..=end {
                    result.push(p);
                }
            } else {
                for p in (end..=start).rev() {
                    result.push(p);
                }
            }
        } else {
            let page: u32 = token
                .parse()
                .map_err(|_| anyhow::anyhow!("Nomor halaman tidak valid: '{}'", token))?;
            if page == 0 || page > max_pages {
                bail!(
                    "Halaman {} di luar batas dokumen (1..={}).",
                    page,
                    max_pages
                );
            }
            result.push(page);
        }
    }

    if result.is_empty() {
        bail!("Tidak ada halaman valid yang dipilih.");
    }

    Ok(result)
}

/// Mem-parsing grup rentang dipisahkan titik koma, contoh: "1-3; 4-6; 7,9"
pub fn parse_range_groups(input: &str, max_pages: u32) -> Result<Vec<Vec<u32>>> {
    let mut groups = Vec::new();
    for part in input.split(';') {
        let t = part.trim();
        if t.is_empty() {
            continue;
        }
        groups.push(parse_page_ranges(t, max_pages)?);
    }
    if groups.is_empty() {
        bail!("Masukkan minimal satu grup rentang (pisahkan dengan ';').");
    }
    Ok(groups)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_custom_order_and_duplicates() {
        let pages = parse_page_ranges("5,1,1,2-3", 10).unwrap();
        assert_eq!(pages, vec![5, 1, 1, 2, 3]);
    }

    #[test]
    fn test_out_of_bounds() {
        assert!(parse_page_ranges("1-15", 10).is_err());
        assert!(parse_page_ranges("0,2", 10).is_err());
    }
}
