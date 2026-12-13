---
name: kesinlestirme-gruplari
description: "Kesinleştirme sekmesi grupları: 'Kesinleştirilebilir' yalnız kesinleşme günü belli ve gelmişse; 12.12.2026 kullanıcı bulgusu ve düzeltmesi"
metadata:
  type: project
---

Kullanıcı bulgusu (12.12.2026): Kesinleştirme sekmesinde "Kesinleştirilebilir"de süresi dolmamış takipler vardı ve
kesinleşme günü yazmıyordu; "Kesinleşme bekleniyor kısmı nerede?" diye sordu. Amaç baştan beri: Kesinleştirilebilir =
süresi dolmuş, günü yazan borçlular.

Düzeltme (kaynakta; 12.12'de exe'ye geçmedi): `icra_kesinlestirme::grup_bul` → Kesinleştirilebilir yalnız
`kesinlesti` + gün belli + gün ≤ bugün; günü ileride olan → `sure_isliyor`, günü yok → `bekleniyor`. `sure_isliyor`
grubunun adı "Süre işliyor" → **"Kesinleşme bekleniyor"** (kod aynı kaldı). `icra_durum::durumlari_guncelle` bütün
dosyalar kipinde günü boş `kesinlesti` / `kesinlesme_bekliyor` kayıtlarını barkodsuz dosyada da yeniden hesaplar.

Çözülmeyen: bu makinedeki büro veritabanında (≈1.800 borçlu) günü boş "kesinleşti" kaydı YOKTU; hata burada
üretilemedi. Kullanıcının gördüğü veri başka bilgisayarda (ofis) olabilir; bir örnek dosya numarası istendi.

**Why:** Sorun bir kez kullanıcıdan geldi; nedeni kanıtlanmadan "düzeldi" denmemeli.
**How to apply:** Kullanıcı örnek verince o borçlunun `kesinlesme_durumu`, `kesinlesme_tarihi`, `uyap_kesinlesti`
değerlerine bak (salt okuma: parola DPAPI'li, `veritabani.json`; kullanıcı `cokluuyap`). İlgili: [[goster-ama-istek-atma]],
[[haciz-talebi-takibi]], [[exe-degisim-adimlari]].
