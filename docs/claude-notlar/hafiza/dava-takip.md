---
name: dava-takip
description: "Dava Takip Süreçleri (hukuk, idari, ceza): kullanıcı kararları, şema 0053, dava_veri.rs, öneri-onay düzeni; plan planlar/dava-takip.md"
metadata:
  type: project
---

13.12.2026 kullanıcı kararları: hukuk, idari yargı ve ceza birlikte; ayrı "Dava Takip Süreçleri" sayfası; dava işleri
kendiliğinden kullanıcıya (dosyanın sorumlusu `dosya.sorumlu_id`, boşsa kaydı giren) düşer ama onay ister, elle de
eklenir. Keşif (UYAP mahkeme ekranları, "Yaklaşan Duruşmalarım" ucu) kullanıcıyla birlikte, sonra.

Öneriler `is_oneri` tablosunda (gorev.durum genişletilmedi); onaylanınca iş açılır, reddedilen `anahtar` yüzünden
yeniden önerilmez. Süre kuralları `sure_kurali`nda, hazır değerler `dogrulandi=false` (kullanıcı kontrol edecek).

**Why:** iş listesindeki ~23 sorgu açık işi durumdan sayıyor; yeni durum hepsini bozardı.
Ekranlar: `enjekte/dava.js` (sol menü "Dava Takip Süreçleri"), İş Listesi "Önerilen işler"; uçlar `src/dava_api.rs`.

**How to apply:** ilerleme ve sıradaki adım `docs/claude-notlar/planlar/dava-takip.md` "İlerleme"de. İlgili:
[[gunluk-rapor-bolumleri]], [[exe-degisim-adimlari]].

- Dava dosya listesi UYAP'tan: `src/dava_liste.rs` (13.12.2026). Önce mahkeme türleri + tahmin, onayla liste, sonra
  isteğe bağlı taraflar. Elle kayıt UYAP kaydıyla birleşir. Ceza/CBS/idari/arabuluculukta istekler canlıda denenmedi.
