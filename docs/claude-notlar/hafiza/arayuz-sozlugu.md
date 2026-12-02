---
name: arayuz-sozlugu
description: "İcra Takip Süreçleri'nde düğme adı sözlüğü (fiil başına tek anlam), aynı işe her sekmede aynı ad, UYAP işi başlamadan önce plan kutusu; 29.11.2026 düzenlemesi"
metadata:
  node_type: memory
  type: feedback
  originSessionId: a52dbb5b-d852-4b62-98a7-e7741f881b39
  modified: 2026-11-29T01:22:40.857Z
---

Kullanıcı (29.11.2026, kendi sözü): "Tüm dosyalar, tebligatlar ve kesinleştirme kısmında butonların isimleri ve yaptıkları iş çok karışık … Süreçler hariç olan kısmın tamamını kolay kullanılır hale getir." Daha önce de (20.11) "çok sayıda buton var ve adları ne işe yaradıklarını anlatmıyor" demişti.

Uyguladığım sözlük (kullanıcı uyurken yaptım; benim tasarımım). Kullanıcı 29.11 sabahı raporu okuyup yanıtladı: **"İlk üçü birden" uygun**; adlara başka itiraz gelmedi (exe 29.11 öğlen değişti; adları ekranda görünce itiraz gelebilir):
- **UYAP'tan al**: dosya bilgisini UYAP'tan büro kayıtlarına getirir (hak harcamaz, UYAP'ta bir şey değişmez).
- **sorgula**: borçlu / barkod hakkında kuruma sorar; kime sorulduğu yazılır ("PTT'de sorgula", "Mernis adresini sorgula", "Banka sorgula").
- **gönder**: e-imzalı talep (geri alınamaz); düğmede "…", onayda "E-imzala ve gönder (N borçlu)".
- **yeniden hesapla**: yerel hesap. Kutu adı: "Toplu işlem". "Güncelle", "tara", "oku", "çek", "eşleştir" yeni metinde kullanılmaz.

**Why:** aynı işin sekmeye göre farklı adı vardı ("Dosya listesini güncelle" = "Açık dosya listesini UYAP'tan al"), "güncelle" her şeye deniyordu (talep gönderilirken bile "güncelleniyor"), "Tüm verileri güncelle" tebligatı almıyordu, "dosya listesi" üç anlamdaydı.

**How to apply:**
- Yeni düğme eklerken sözlükten fiil seç; aynı iş başka sekmede varsa AYNI adı kullan. Adlar `icra.js`'te sabitlerde: `GT_TUR` / `GT_SUREN` (iş adı, sürerken başlık), `DL_TURLER` / `DL_KISA`, `KS_ISLER` / `KS_KISA`.
- Araç çubuğunda işler etiketli grupta (`.i-is-grubu` + `.i-is-etiket`: "UYAP'tan al:", "Kesinleşme:", "İade dönenler:"); düğme nesneyi söyler, tam ad `aria-label`'da ve kutu başlığında. Sekme başına tek vurgulu (`ana`) düğme.
- UYAP'a istek atan her iş ÖNCE kutu açar: başlıkta kapsam ("süzgeçteki N dosya" / "seçili N dosya"), istek sayısı, süre; düğme "Başlat (N dosya)". Tebligat için tahmin ucu `tebligat_istek` (`icra_guncelle::tebligat_tahmini`), kutu `tebPlanKutusu` (sınıf `sg-kutu teb-plan`; `.i-gt` verme: toplu işlem paneli ilk `.i-gt`'yi değiştirir).
- Plan kutusu açıkken kapsam (süzgeç, seçim, sekme, liste) değişirse kutu BAYAT kalmamalı: gösterilen tahmin ile başlatılan iş aynı kapsam olmalı. Kalıplar: `tebPlanGecerli()` (imza değişince kutu kapanır; kapsam ve imza await'ten ÖNCE birlikte alınır), `sgPlanTazele()` (Sorgu: tahmin yeniden hesaplanır). 29.11 kod denetimi bu hatayı iki yerde buldu.
- Tek dosya işi (`dosyaGuncelle`) sürerken ikinci iş başlatılmaz (sunucu süren işi döndürür, istek yutulur): önce `dosyaIsSuruyor`.
- Başlatma gövdesine `suzgecten: true` koy (kapsam süzgeçten geldiyse): ilerleme başlığı "Süzgeçteki N dosya" yazar.
- "Kayıtlı liste" = kullanıcının adlı dosya grubu; "dosya listesi" sözünü UYAP'tan alınan açık dosyalar için kullanma ("yeni ve kapanan dosyalar").
- Süreçler sekmesine dokunulmadı. **Kullanıcı kararı (29.11 sabah): Süreçler'deki eski "Toplu tarama" kutusu KALSIN** (kaldırmayı bir daha önerme).
- Renk: sayfa zemininde duran soluk yazı için `--i-soluk-z` (zemine göre karışır); `--i-soluk` yalnız kart yüzeyinde 4,5'i geçer.

Ayrıntı ve önce → sonra tablosu: `docs/29.11.2026 arayüz düzenlemesi (düğme adları).md`. İlgili: [[secime-islem]], [[oncelik-sirasi]], [[sutun-basligi-suzgeci]], [[arayuz-onizleme]], [[renk-degisikligi-karsitlik-taramasi]].
