# Uji Blendrift dengan data Sandai

Simulasi perangkat lunak. Jangan gunakan daftar muat ini untuk pengiriman.

## Sumber dan asumsi

[Ramadan, Syahrudin, dan Syafrianto, Universitas Tanjungpura, Tabel 5, hlm. 3](https://jurnal.untan.ac.id/index.php/JMHMS/article/download/57169/75676594676#page=3) memuat tonase dan kadar tiga ROM PT Jaga Usaha Sandai, Ketapang. sandai.csv menggunakan Tabel 5 termasuk silika reaktif, bukan silika total. Nomor ROM menjadi ID.

Blendrift memperlakukan tonase sebagai ton basah, kadar air sebagai persen berat basah, dan oksida sebagai persen berat kering. Basis ini perlu dikonfirmasi di lapangan. Simulasi memakai truk 30 t dan target 2.100 t. Artikel menyebut Al₂O₃ > 50%, R-SiO₂ < 5,5% dan air < 15%. Aplikasi memakai batas inklusif 50, 5.5 dan 15. Kosongkan batas Fe₂O₃.

## Hasil setelah 70 rit

| Skenario | Rit ROM 21 / 40 / 52 | Al₂O₃ % | R-SiO₂ % | Fe₂O₃ % | Air % | Status |
|---|---|---:|---:|---:|---:|---|
| Tabel 5 tanpa margin | 25 / 13 / 32 | 50,00071 | 5,24525 | 8,06066 | 15,00143 | Tidak lolos |
| Tabel 5 dengan margin | 24 / 27 / 19 | 50,05036 | 5,32502 | 8,79773 | 14,94671 | Lolos |
| Alternatif tanpa margin | 31 / 22 / 17 | 50,00052 | 5,29348 | 8,59282 | 14,99757 | Lolos |

Margin simulasi 0,05 poin persentase pada Al₂O₃, R-SiO₂ dan air menghasilkan batas 50,05%, 5,45% dan 14,95%. Ini satu kasus uji, bukan rekomendasi margin operasi.

Pada skenario pertama, (25 × 15,26 + 13 × 14,68 + 32 × 14,93) / 70 = 15,00142857%. Pada dua desimal hasilnya terlihat sebagai 15,00%. Blendrift kini menampilkan 15,001429% pada layar dan 15,001429 di kolom kadar laporan baru. Penilaian memakai nilai penuh sehingga lembar Daftar muat tidak diterbitkan.

Pada skenario alternatif, hanya pasangan kadar Al₂O₃ dan R-SiO₂ ROM 21 dan 52 yang ditukar sesuai Tabel 6 dan 7 serta kesimpulan artikel. Perbedaan ini mengubah status. Konfirmasi identitas sampel dengan data laboratorium sebelum menerapkan hasil. Untuk mengulang skenario alternatif, impor lembar Data dari Simulasi-Alternatif.xlsx.
