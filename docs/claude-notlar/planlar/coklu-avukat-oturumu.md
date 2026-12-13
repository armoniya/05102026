# Çok avukatlı oturum (13.12.2026) — TASLAK, kod yazılmadı

Kullanıcı isteği: "Tek cokluuyap oturumunda birden fazla e-imza avukatının bağlantısını kurmak, her avukatın dosyalarını
aynı yerde ama kullanıcının ayırt edebileceği bir şekilde göstermek, imzalama, talep gönderme, Armonia Yazı ile imzalayıp
gönderme işlemini o dosyanın avukatını bildiği için o avukatın imzası ile yapmak."

## Kullanıcı kararları (13.12.2026)

| Konu | Karar |
| --- | --- |
| Kartlar | Avukatların kartları **aynı anda takılı** durur; iki ayrı kart okuyucu. |
| Ortak dosya | Aynı dosyada birden çok avukatımız vekilse imzalayan avukatı **kullanıcı seçer**. Seçilmemişse gönderimden önce sorulur. |
| Yetki | Her büro çalışanına hangi avukatlarla iş yapabileceği **ayrı ayrı** tanımlanır. |
| Hız sınırı | Avukatlar arası ortak ek sınır **yok**. Toplu işlerdeki 3–4 sn rastgele bekleme **her iki avukatın kendi işinde sürer**. |
| Çalışma yeri | İş **ayrı bir kopya klasörde** yapılır; çalışan kod bozulmaz (aşağıda "Yedek klasör"). |

## Bugünkü durum (kod okumasından)

- **Tek oturum:** `uyap_proxy::GW` (`uyap_proxy.rs:288`, `get_gw()` :330), `GatewaySession` (:344): tek PIN, tek sertifika,
  tek çerez kavanozu. Vekil sunucu, toplu işler (`jobs.rs`, `job_handlers.rs`, `evrak_toplu::_uyap`), tünel, imza hep bunu kullanır.
  "Çoklu" bugün = birçok büro çalışanı tek avukatın oturumunu paylaşır.
- **Avukat kimliği atılıyor:** `verify_login_success` UYAP avukat kimliğini döndürür, `perform_login` atar
  (`uyap_giris_disaridan.rs:681`). Kalan tek iz: sertifika adı → `buro_ayar.eimza_avukat.adlar` (`icra_dosyalar.rs:580`),
  yalnız "Tarafımız / Rolüm" için.
- **Dosyanın sahibi yok:** `dosya` tablosunda avukat sütunu yok; `sorumlu_id` büro çalışanıdır.
- **Kart imzası hatası:** `_sign_content` sertifika kimliğini yok sayıyor (`udf_signer.rs:365`, `None`); her zaman `slots[0]`
  (:247) ve PIN sertifikaya bakmadan girilir (:253).
- **İmzalı gönderen yerler** (hepsi tek oturumun PIN/sertifikası): `GercekUyap::imzala` (`icra_guncelle.rs:141`) üzerinden
  talep_gonder, maas/banka/alacak/varlik_haczi_gonder, icra_kesinlestirme, icra_mernis; doğrudan `gw.login_args.pin` ile:
  job_handlers (tebligat 212, takip açılışı), ipotek, mts; tarayıcıdan `/__uyap_agent__/sign_udf` (`jobs.rs:648-703`):
  Armonia Yazı (`yazi.js` imzala → `evrakGonder_brd.ajx`), e-imza düğmesi, sağ tık 121 talebi (`uyap_proxy.rs:5263-5413`).
- **Hız / kilit:** `runtime` yazma kilidi, `evrak_toplu::SON_ISTEK`, `SIRA_KILIDI`, `SON_GECICI_HATA/DENEME` hep global.

## En büyük risk: yanlış karta PIN gitmesi (kartı kilitler)

Kart birkaç yanlış PIN'den sonra kilitlenir (PUK / yeni kart gerekir). Bugünkü kodda iki kartla yanlış karta PIN
gönderebilecek üç yer var:

1. **Giriş:** istenen sertifika bulunamazsa "süresi geçmemiş ilk sertifika" seçilir
   (`uyap_giris_disaridan.rs:278, 310-323`) → A'nın PIN'i B'nin kartına.
2. **Evrak imzası:** her zaman ilk yuva, PIN sertifikadan önce (`udf_signer.rs:247, 253`). Yuva sırası okuyucu
   söküp takınca / yeniden başlatınca değişebilir.
3. **Sertifika tercihi hiç ulaşmıyor** (`udf_signer.rs:365`).

Ek: geçici hatada giriş 20 sn'de bir kendiliğinden yeniden denenir ve her deneme karta imza attırır; kalıcı kilit
(`giris_hatasi`) tek oturumluk.

### Önlem: "önce kartı tanı, sonra PIN gir"

- Sertifika PIN'siz okunur (herkese açık nesne): her yuva PIN'siz taranır, seri numarası avukatınkiyle eşleşen yuva
  bulunur, PIN **yalnız o yuvaya** girilir. Eşleşme yoksa PIN hiçbir karta gitmez: "Av. X'in kartı bulunamadı".
- PIN'den önce `C_GetTokenInfo` ile kalan hak bakılır (`CKF_USER_PIN_COUNT_LOW / FINAL_TRY / LOCKED`; `akis_pkcs11.rs`'e
  eklenecek). Az / son hak ise PIN denenmez, kullanıcıya sorulur.
- Girişte sertifika kimliği tam eşleşmezse yedek seçim **yok** (`select_certificate` düzeltilir).
- İlk yanlış PIN'de o avukatın oturumu kilitlenir, kendiliğinden yeniden denenmez; öbür avukat etkilenmez.
- Girişler ve imzalar tek sırada, birer birer (`kart_kuyrugu` girişleri de kapsar).
- 5975'in `certificateId`'si ile kartın seri numarası eşleştirilir (avukat kaydında saklanır).
- Bu düzeltmeler tek avukatlı kullanımı da güvenli yapar; ilk iş olarak tek başına çıkabilir.

## Yedek klasör (kullanıcı isteği)

- `Uyap Haricen Giriş/ruyap/` (işlenmemiş değişiklikler dahil, `target/` hariç) yeni bir klasöre kopyalanır; tüm iş orada.
  Ad ve yer kullanıcıyla kararlaştırılır (öneri: `Uyap Haricen Giriş/ruyap-coklu-avukat/`).
- Kopya, çalışan exe ile aynı anda çalıştırılmaz ya da ayrı port (8800 yerine başka) ve ayrı / yedekten açılmış
  veritabanıyla çalıştırılır; canlı büro veritabanına yeni şema (0054+) kopya denenmeden uygulanmaz.
- Bitince değişiklikler asıl klasöre kullanıcının onayıyla taşınır.

## Aşamalar

| # | İş | Not |
|---|---|---|
| 0 | **Canlı ön deneme aracı** (kopyada): 1) 5975 sertifika listesi — iki okuyucu, iki kart ayrı görünüyor mu; 2) PKCS#11 yuvaları PIN'siz: okuyucu–kart–seri eşleşmesi; 3) onayla A girişi, sonra B girişi, A hâlâ açık mı; 4) her kartla birer deneme imzası. Her adım kullanıcı onayıyla, PIN'i kullanıcı girer. | 1–2. adımlar hiçbir karta PIN göndermez |
| 1 | Kart güvenliği: yukarıdaki önlemler | Tek avukatla da yararlı |
| 2 | Şema 0054: `avukat` (UYAP avukat kimliği, ad, TCKN, baro sicil, sertifika seri, 5975 certificateId, renk), `dosya_avukat` (dosya, avukat, ilk/son görülme; çoka çok), dosyada `imzalayan_avukat`, `kullanici_avukat` (yetki). Girişte kimlik kaydı. | |
| 3 | Oturum listesi: `GW` → avukata göre harita; oturum başına PIN (bellekte), sertifika, çerezler, giriş kapısı, geçici hata, canlı tutma. `get_gw()` = varsayılan avukat (eski kod bozulmaz). | En geniş ve riskli parça |
| 4 | Gönderim dosyanın avukatıyla: `Uyap` trait / `GercekUyap`'a avukat; toplu işler avukata göre gruplar; plan kutusunda dağılım ("12 dosya Av. A, 5 dosya Av. B"); oturumu kapalı / yetkisiz avukatın dosyası görünür, nedeni yazar, istek atılmaz. Armonia Yazı, 121, e-imza düğmesi bağlı dosyanın avukatını başlıkla (`X-CU-Avukat`) bildirir. Gönderim kayıtları ve Taleplerim'e avukat. Bekleme her avukatın işinde 3–4 sn. | |
| 5 | Tarayıcıda UYAP ekranı: `cu_avukat` çerezi hangi oturumu kullanacağını belirler; üst çubukta renkli avukat çipi (değiştirince sayfa yenilenir); listemizden dosya açınca kendiliğinden o avukata geçer. Yalnız yetkili avukatlar seçilebilir. | |
| 6 | "UYAP'tan al" her avukatın oturumuyla ayrı; `dosya_kunyesi_kaydet` `dosya_avukat`'ı doldurur. Avukat sütunu + renkli çip, sütun başlığı süzgeci ve sıralama: Dosya Listesi (`DL_SUTUN`), Kesinleştirme, Sorgu, Haciz, Dava, Taleplerim, Günlük Rapor. Ortak dosyada imzalayan seçimi. | |
| 7 | Masaüstü / tepsi: "Avukatlar" listesi; "Avukat ekle" takılı kartları okur, PIN girilir; durum: açık / kapalı / kart yok / kilitli. PIN diske yazılmaz. Web'de yetki ekranı (yönetici). | |
| 8 | Testler: birim, önizleme, canlı; `arayuz_denetim.py`. | |

## UYAP'a ek yük

- Giriş: avukat başına bir kez ≈5 istek. Canlı tutma: avukat sayısıyla çarpılır.
- "UYAP'tan al": her avukat için ayrı liste sayfaları (zorunlu; UYAP her avukata yalnız kendi dosyalarını verir).
- Diğer işlerde istek sayısı değişmez.

## Bilinmeyenler (aşama 0 yanıtlayacak)

- Adalet E-imza (5975) iki AKİS okuyucuyla aynı anda doğru kartı seçiyor mu?
- UYAP aynı bilgisayardan ikinci avukat girişinde birinci oturumu düşürüyor mu?
- UYAP hız sınırı avukat başına mı, IP başına mı? (Kullanıcı avukat başına olduğunu düşünüyor, emin değil.)
