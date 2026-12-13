---
name: gunluk-rapor-bolumleri
description: "Günlük İş Raporu'na 12.12.2026'da eklenen bölümler (açılan takip, görüşme, onaya sunulan, UYAP işleri, elle kayıt, taraflar) ve PDF bölüm seçimi ve PDF öncesi düzenleme ekranı"
metadata:
  type: project
---

12.12.2026: rapora açılan takipler, görüşmeler, onaya sunulanlar, tamamlanan işler, programdaki UYAP işleri, elle iş
kaydı ve dosya tarafları eklendi; PDF'te bölüm seçimi; PDF bağlantısı her zaman https://www.cokluuyap.com.
Ayrıntı ve kararlar: `docs/claude-notlar/planlar/gunluk-is-raporu.md` → "12.12.2026 eklenenler".

**Why:** kullanıcı günlük raporda "o gün ne yapıldı"nın tamamını istiyor; PDF bağlantısı 127.0.0.1 açıyordu.

PDF öncesi düzenleme ekranı (12.12 akşam): "PDF indir…" raporun kopyasını açar; bölüm kutuları, satır başına Çıkar / Geri al,
metinler (talep/karar metni, görüşme, not, gerekçe, sonuç) yerinde düzeltilir; POST gunluk_rapor_pdf {rapor, bolumler,
duzen:{cikan, degisen}}; sunucu üyenin raporunu süzer, özeti `ozet_yeniden` ile yeniden sayar, PDF sonuna "hazırlayan
tarafından düzenlendi" notu yazar. Veritabanı ve arşiv değişmez (kullanıcı kararı).

**How to apply:** Bölümler 12.12 19:40 exe'sinde canlı (uçlar 200 döndü). 13.12.2026 14:23 exe (şema 0051, 0052) ile düzenleme ekranı, sorular, telefonlar, yeni PDF tasarımı ve UYAP açılış tarihinden takipler de canlı. Açılan takip
kaydı yalnız harç ödemesi vekil sunucudan geçerse yazılır (geçmiş günler boş). UYAP işlerinde yalnız bu sürümden sonra
başlatılan, hesabı bilinen işler görünür. İlgili: [[yeni-takip-sorusu]], [[exe-degisim-adimlari]].

13.12.2026 kullanıcı kararı: UYAP açılış tarihi (`dosya.acilis_tarihi`) aralıkta olup `takip_acilis`te olmayan büro
dosyaları da "Açılan takipler"e girer; kişisi boş ("Kimin yaptığı bilinmiyor", eski adı "Gönderen bilinmiyor"), yalnız
herkesin raporunda; `kaynak: "uyap_acilis"`, harç "Bilinmiyor". Yakalanan takiple çift sayılmaz (dosya id ya da daire+no).
