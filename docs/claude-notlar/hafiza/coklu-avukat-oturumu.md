---
name: coklu-avukat-oturumu
description: "13.12.2026: tek oturumda çok e-imza avukatı planı (taslak, kod yok); kartlar aynı anda takılı; iş yedek kopya klasörde yapılacak"
metadata:
  type: project
---

Plan: `docs/claude-notlar/planlar/coklu-avukat-oturumu.md` (13.12.2026, taslak; kod yazılmadı).

Kullanıcı kararları: iki okuyucu, kartlar aynı anda takılı; ortak dosyada imzalayanı kullanıcı seçer; yetki çalışan
başına ayrı; avukatlar arası ortak hız sınırı yok ama 3–4 sn bekleme her avukatın işinde sürer ([[istek-araligi]]).

**Why:** Kullanıcı çalışan kodun bozulmasından korkuyor ("geri almak büyük iş olur"); iki kartla PIN'in yanlış karta
gidip kartı kilitlemesinden de korkuyor.
**How to apply:** İşe başlamadan `ruyap` kopyalanır (target hariç), iş kopyada; canlı veritabanına yeni şema uygulanmaz.
İlk iş: kart güvenliği (önce kartı PIN'siz tanı, sonra yalnız o yuvaya PIN) ve aşama 0 deneme aracı.

**Durum (14.12.2026 sabahı):** Aşama 1–7 kopya klasörde yazıldı: `C:\dev\cokluuyap-coklu-avukat` (git worktree, dal
`coklu-avukat`, commit yok; tasarım dalının değişiklikleri de içinde). Derleme `CARGO_TARGET_DIR=C:/dev/target-coklu`,
`-j 2` (makinede 8 GB bellek). cargo check temiz; hedefli testler 21 + 101 geçti. Canlı deneme (aşama 0), şema
0054/0055'in canlıya uygulanması ve exe yapılmadı. Ayrıntı ve sabah listesi: worktree'deki plan dosyası
"Yapılanlar" / "Yapılanlar 2" bölümleri. Açık sorular: PIN hakkı azalmış kartın reddi, yetki geçiş kuralı, avukatsız
dosyaların görünürlüğü, UYAP dosya kimliği oturuma özgü mü.
