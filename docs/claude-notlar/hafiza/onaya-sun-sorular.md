---
name: onaya-sun-sorular
description: "12.12.2026: İş Listesi / dosya penceresinden soru sorarak yöneticiye 'Onaya sun', yanıtlar, 'Sorular ve yanıtlar' sekmesi, #cu-is bağlantısı; kaynakta, exe ve web yayını yok"
metadata:
  type: project
---

12.12.2026: "Onaya sun…" (İş Listesi başlığı + dosya penceresindeki "+ İş ata"nın yanı) → konu, yönetici, açıklama,
birden çok soru, son gün, dosya. Şema 0052 `gorev_soru`; `src/is_soru.rs` (onaya_sun, yanitla, liste, yeni_yanitlar);
uçlar `/__cu__/veri/is/onaya_sun`, `soru_yanitla`, `sorular?yon=sorduklarim|bana`. İş Listesi'nde "Sorular ve yanıtlar"
alt sekmesi; yeni yanıt `ozet.yeni_yanitlar` ile uyarı + rozet. Günlük raporda tür "Soru", soru ve yanıt Not sütununda;
PDF'te "Yanıtla / incele" bağlantısı `https://www.cokluuyap.com/#cu-is=<id>` (rapor.js ve webapp `cuRaporDosya`'ya
"is:<id>" yazar, açık sekmeye `{tur:'rapor-is'}` gönderir; `__cuIsGoster` açar).

Kullanıcı kararları: her soruyu yanıtlamak zorunlu değil (Onayla'da "N soru yanıtsız · yine de onayla" uyarısı);
onaylayıcı yalnız yönetici olabilir; soran kendi sorusunu yanıtlayamaz.

**Why:** kullanıcı patronuna dosya ya da iş üzerinden soru sorup yanıtı İş Listesi'nde ve PDF bağlantısından görmek istedi.

**How to apply:** Kaynakta; birim + uçtan uca sınamalar geçti, ekran önizlendi (rapor). Exe yenilenmedi (şema 0051 ve
0052 için soğuk yedek gerekir), webapp/index.html (iki kopya) yayınlanmadı: yayın olmadan PDF'teki #cu-is bağlantısı
yalnız ana sayfayı açar. İlgili: [[gunluk-rapor-bolumleri]], [[taraf-telefon]], [[exe-degisim-adimlari]].
