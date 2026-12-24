<p align="center">
  <img src="assets/IsengPDF.png" width="96" alt="Logo Iseng PDF">
</p>

<h1 align="center">Iseng PDF</h1>

<p align="center">
  Baca, susun, dan konversi PDF langsung di Windows.<br>
  Dibuat dengan Rust. Dokumen diproses di komputer Anda.
</p>

## Mulai di Windows x64

Unduh `IsengPDF.exe` dari [rilis resmi](https://github.com/Kumikan/IsengPDF/releases/latest), simpan di folder tetap, lalu jalankan. Jika Anda memakai ZIP portable, ekstrak dahulu. Versi yang sedang dikembangkan di cabang ini adalah **0.2.0**. Periksa nomor versi di **Pengaturan** untuk mencocokkannya dengan [catatan perubahan](CHANGELOG.md).

Seret PDF ke **Baca PDF**. Gunakan **Olah PDF** untuk mengambil halaman yang sedang dibaca, menggabungkan dokumen, menyusun halaman, atau mengoptimalkan PDF tanpa mencari berkasnya lagi.

| Saat membaca | Kontrol |
| --- | --- |
| Gulir antarhalaman | Roda mouse atau trackpad |
| Pindah satu halaman | Tombol panah, `Page Up` atau `Page Down` |
| Ke awal atau akhir dokumen | `Home` atau `End` |
| Perbesar di sekitar kursor | `Ctrl` + roda mouse |
| Tandai halaman dan buka kembali | **Tandai halaman** dan **Penanda** |
| Buka dialog cetak Windows | `Ctrl + P` |
| Aktifkan mode fokus atau kembali | `F11` atau `Esc` untuk keluar |

Untuk membuka PDF langsung dari File Explorer, pilih **Pengaturan → Jadikan Iseng PDF pembaca default**. Konfirmasikan pilihan untuk `.pdf` di Windows. Jika lokasi EXE berubah, ulangi langkah tersebut.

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

### Susun dan edit

Di **Atur halaman → Susun dan edit**, tambahkan satu atau beberapa PDF. Seret nomor urut untuk memindahkan halaman. Anda juga bisa memutar, menduplikasi, dan menghapus halaman. Pratinjau menampilkan halaman sumber.

Pilih ukuran asli, A4, F4 (210 × 330 mm), atau Letter. Anda bisa memotong margin, menambahkan watermark teks, memberi nomor halaman, menempelkan gambar tanda tangan, dan melindungi salinan dengan kata sandi. Simpan dengan nama baru.

### Memilih cara kompresi

| Tujuan | Mode |
| --- | --- |
| Pertahankan kualitas gambar, teks, dan vektor | **Optimasi lossless** membersihkan objek yang tidak digunakan. Ukuran belum tentu berkurang. |
| Perkecil foto sambil mempertahankan teks | **Perkecil gambar** mengompres gambar RGB atau abu-abu yang didukung ke JPEG. Teks dan lapisan OCR yang sudah ada tetap bisa dicari. Salinan dibuat jika ukuran berkurang. |
| Penuhi batas ukuran unggahan | **Kompres hingga batas ukuran** mencoba beberapa resolusi dan kualitas JPEG. Jika batas tidak tercapai, hasil tidak disimpan. |
| Tentukan resolusi dan format sendiri | **Rasterisasi** menyediakan pilihan DPI, JPEG, PNG, dan skala abu-abu. |

Dua mode terakhir mengubah halaman menjadi gambar. Teks tidak lagi bisa dipilih atau dicari. Iseng PDF tidak menambahkan OCR baru.

### Cara memilih halaman

Nomor halaman dimulai dari 1. Di menu **Atur halaman**, pilih mode sesuai jumlah file yang ingin dihasilkan.

| Mode | Masukan | Hasil |
| --- | --- | --- |
| Ambil halaman pilihan | `1-3,7` | Satu PDF berisi halaman 1, 2, 3, dan 7. |
| Ambil halaman pilihan | `5,1,1,2-3` | Satu PDF berisi lima halaman sesuai urutan masukan. Halaman 1 muncul dua kali. |
| Pisah jadi beberapa PDF → beberapa grup | `1-3; 4,6` | Dua PDF. File pertama berisi halaman 1–3 dan file kedua berisi halaman 4 dan 6. |

## Komponen dan privasi

Jalankan `IsengPDF.exe` di **Windows x64**. Aplikasi dapat digunakan secara offline. PDFium sudah disertakan dalam EXE dan diekstrak otomatis ke `%LOCALAPPDATA%\PDFToolkit` saat pertama kali digunakan.

Untuk mengonversi atau menggabungkan dokumen Office, instal aplikasi desktop Microsoft Office yang sesuai dengan jenis file. Buka **Pengaturan** untuk memeriksa ketersediaan Word, Excel, PowerPoint, dan PDFium.

Aplikasi memproses dokumen secara lokal. Preferensi yang disimpan berada di samping EXE. Penanda yang Anda buat tersimpan di `%LOCALAPPDATA%\IsengPDF\Bookmarks` berdasarkan pengenal lokasi berkas. Jika PDF dipindahkan, penandanya tidak otomatis ikut. Windows, Office, dan layanan pencetakan dapat menyimpan riwayat sendiri.

### Catatan tentang hasil PDF

- Saat mengambil, memisahkan, atau menggabungkan halaman, Iseng PDF membuat dokumen baru dan menghapus anotasi seperti komentar dan sorotan.
- Salinan hasil penyusunan tidak membawa formulir, bookmark sumber, atau tanda tangan digital. Gambar tanda tangan hanya bersifat visual.
- Memotong margin menyembunyikan isi di luar area tampilan. Jangan gunakan fitur ini untuk menghapus informasi rahasia.
- PDF terenkripsi belum didukung untuk penyusunan halaman dan optimasi.

## Build dari source

Siapkan Rust stable dengan toolchain MSVC, Visual Studio Build Tools dengan workload **Desktop development with C++**, dan Windows SDK. Build pertama memerlukan koneksi internet untuk mengunduh dependensi.

Buka folder yang berisi `Cargo.toml` di VS Code. Untuk menjalankan aplikasi dalam mode pengembangan, gunakan terminal PowerShell.

```powershell
cargo run --locked
```

Untuk membuat paket portable, gunakan PowerShell 7 dari akar repositori.

```powershell
.\build_desktop.ps1
```

Skrip memeriksa format, menjalankan tes, membuat build rilis, lalu memeriksa ikon, versi, dan pengenal lokal. ZIP dalam `IsengPDF_Portable` hanya berisi EXE. Nomor versi mengikuti `Cargo.toml`. Skrip `build_release.bat` menjalankan proses yang sama.
