<p align="center">
  <img src="assets/IsengPDF.png" width="96" alt="Logo Iseng PDF">
</p>

<h1 align="center">Iseng PDF</h1>

<p align="center">
  Baca, susun, dan konversi PDF langsung di Windows.<br>
  Dibuat dengan Rust. Dokumen diproses di komputer Anda.
</p>

## Dari beberapa dokumen jadi satu PDF

Misalnya, Anda perlu menyatukan surat pengantar dari Word, tabel anggaran dari Excel, dan dua halaman lampiran dari PDF. Buka **Gabung dokumen**, tambahkan ketiga file, lalu atur urutannya. Pada baris lampiran, isi `2,5` untuk mengambil halaman 2 dan 5 saja.

Saat disimpan, setiap halaman mempertahankan ukuran kertas, area potong, dan orientasinya. Tabel lanskap bisa tetap lebar di antara halaman surat yang berorientasi potret.

## Fitur

| Menu | Yang bisa Anda lakukan |
| --- | --- |
| **Baca PDF** | Seret PDF ke jendela, lompat ke halaman tertentu, atau sesuaikan tampilan dengan lebar layar. Aktifkan mode fokus untuk menyembunyikan sidebar dan tekan `Esc` untuk kembali. |
| **Atur halaman** | Ambil halaman pilihan, ubah urutannya, ulangi halaman, atau pisahkan dokumen menjadi beberapa PDF. |
| **Gabung dokumen** | Susun PDF dan dokumen Office dalam satu daftar. Gunakan pratinjau PDF untuk memeriksa halaman sebelum menyimpan. |
| **Gambar dan PDF** | Susun gambar PNG dan JPEG menjadi satu PDF atau ekspor halaman PDF menjadi gambar terpisah. Pilih DPI sesuai kebutuhan. |
| **Office ke PDF** | Konversi dokumen Word, Excel, dan PowerPoint satu per satu atau gabungkan hasilnya. |
| **Optimasi PDF** | Kompres data dan bersihkan objek yang tidak terpakai, atau ubah halaman menjadi gambar pada DPI pilihan. |

### Cara memilih halaman

Nomor halaman dimulai dari 1. Di menu **Atur halaman**, pilih mode sesuai jumlah file yang ingin dihasilkan.

| Mode | Masukan | Hasil |
| --- | --- | --- |
| Ambil halaman pilihan | `1-3,7` | Satu PDF berisi halaman 1, 2, 3, dan 7. |
| Ambil halaman pilihan | `5,1,1,2-3` | Satu PDF berisi lima halaman sesuai urutan masukan. Halaman 1 muncul dua kali. |
| Pisah jadi beberapa PDF → beberapa grup | `1-3; 4,6` | Dua PDF. File pertama berisi halaman 1–3 dan file kedua berisi halaman 4 dan 6. |

## Menjalankan aplikasi

Jalankan `IsengPDF.exe` di **Windows x64**. Aplikasi dapat digunakan secara offline. PDFium sudah disertakan dalam EXE dan diekstrak otomatis ke `%LOCALAPPDATA%\PDFToolkit` saat pertama kali digunakan.

Untuk mengonversi atau menggabungkan dokumen Office, instal aplikasi desktop Microsoft Office yang sesuai dengan jenis file. Buka **Pengaturan** untuk memeriksa ketersediaan Word, Excel, PowerPoint, dan PDFium.

### Catatan tentang hasil PDF

- Saat mengambil, memisahkan, atau menggabungkan halaman, Iseng PDF membuat dokumen baru dan menghapus anotasi seperti komentar dan sorotan.
- Pilih **Optimasi lossless** bila teks perlu tetap bisa diseleksi. Rasterisasi mengubah seluruh halaman menjadi gambar.
- PDF terenkripsi belum didukung untuk penyusunan halaman dan optimasi.

## Build dari source

Siapkan Rust stable dengan toolchain MSVC, Visual Studio Build Tools dengan workload **Desktop development with C++**, dan Windows SDK. Build pertama memerlukan koneksi internet untuk mengunduh dependensi.

Buka folder yang berisi `Cargo.toml` di VS Code. Untuk menjalankan aplikasi dalam mode pengembangan, gunakan terminal PowerShell.

```powershell
cargo run --locked
```

Untuk membuat versi portable, jalankan skrip berikut.

```powershell
.\build_release.bat
```

Skrip memeriksa format kode, menjalankan tes, dan menghasilkan `IsengPDF_Portable\IsengPDF.exe`.

### Pengembangan

Antarmuka menggunakan egui. Kode tampilan berada di [src/gui](src/gui) dan tema bersama di [src/theme.rs](src/theme.rs). Pengolahan PDF ada di [src/pdf](src/pdf), sedangkan integrasi Microsoft Office ada di [src/office](src/office).

Untuk memeriksa perubahan secara lokal, jalankan kedua perintah berikut.

```powershell
cargo fmt --all --check
cargo test --locked
```
