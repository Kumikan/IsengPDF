# Iseng PDF Desktop

## 0.2.0 · Pengembangan desktop

Perubahan sejak versi 0.1.0.

### Atur halaman

Buka **Atur halaman → Susun dan edit**. Seret beberapa PDF ke area kerja, lalu seret nomor urut atau gunakan Naik dan Turun. Setiap halaman bisa disalin, dihapus, dan diputar 90 derajat. Tombol Lihat menampilkan halaman sumber sebelum diedit.

- Pertahankan ukuran awal atau pilih A4, F4 (210 × 330 mm), atau Letter. Orientasi mengikuti halaman setelah diputar.
- Potong margin dengan ukuran sama di keempat sisi. Isi yang tersembunyi masih bisa ada dalam PDF. Jangan gunakan pemotongan untuk menyamarkan data rahasia.
- Tambahkan watermark teks Latin dasar hingga 80 karakter, nomor halaman di bawah, atau gambar tanda tangan di kanan bawah satu halaman. Gambar tanda tangan tidak memberikan validasi digital.
- Aktifkan proteksi kata sandi untuk mengenkripsi salinan. Simpan kata sandi sendiri. Aplikasi tidak menyimpannya dalam pengaturan.
- Pilih nama baru. Salinan hasil susunan tidak membawa anotasi, formulir, bookmark, metadata tingkat dokumen, atau tanda tangan digital dari PDF asal.

### Kemudahan penggunaan desktop

- Gulir lintas halaman, tombol panah, serta Ctrl + roda mouse untuk zoom di sekitar kursor sesuai batas area gulir.
- Tandai halaman dan buka daftar Penanda. Hanya penanda pilihan yang disimpan secara lokal di profil Windows, dengan pengenal berdasarkan lokasi PDF. Memindahkan PDF mengubah pengenal.
- Gunakan Olah PDF dari pembaca untuk mengambil halaman aktif, menggabungkan, menyusun, atau mengoptimalkan dokumen.
- Ctrl + P membuka dialog cetak Windows. Pilih rentang atau semua halaman. Halaman dirender sebagai gambar untuk pencetakan.
- Pengaturan dapat mendaftarkan Iseng PDF untuk akun Windows saat ini dan membuka pilihan aplikasi default. Simpan EXE di lokasi tetap sebelum mendaftarkan.
- Mode Perkecil gambar mempertahankan teks dan lapisan OCR yang sudah ada. Gambar RGB dan abu-abu yang sesuai dikompres ke JPEG. Jika ukuran tidak berkurang, aplikasi tidak membuat salinan.

### Optimasi PDF

Pilih batas ukuran per PDF dalam KB (1 KB = 1.000 byte). Mode ini mencoba beberapa kombinasi resolusi dan kualitas JPEG. Teks menjadi gambar. Jika tidak ada hasil yang memenuhi batas, salinan tidak dibuat. Untuk mempertahankan teks, gunakan optimasi lossless.

### Baca PDF

Gunakan Page Up dan Page Down untuk berpindah halaman, Home dan End untuk awal dan akhir, Ctrl + roda mouse untuk zoom, serta F11 untuk mode fokus. Esc menutup mode fokus.

### Desain dan privasi

- Logo PNG dan ikon ICO mengikuti berkas asli desktop. Versi tersedia di Pengaturan.
- Riwayat aktivitas menggunakan pesan umum selama sesi. Konversi Office memproses keluaran sementara dan menghapus Info dan XMP tingkat dokumen sebelum menyimpan hasil.
- Preferensi yang dipilih pengguna dapat tersimpan di samping aplikasi. PDFium menyimpan cache mesin di profil lokal. Windows dan Office dapat membuat riwayat sendiri.
- Jalankan `./build_desktop.ps1` dari PowerShell untuk memeriksa format, tes, aset, versi, dan pengenal lokal sebelum membuat ZIP berisi executable saja.
