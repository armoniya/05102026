# Çok avukatlı oturum (13.12.2026) — aşama 1–3 kopyada yazıldı (bkz. sonda)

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

## Yapılanlar (gece 13–14.12)

Ayrı kopya: `C:/dev/cokluuyap-coklu-avukat` (dal `coklu-avukat`), işlenmedi. Uygulama çalıştırılmadı, karta / UYAP'a /
canlı veritabanına dokunulmadı; yalnız `cargo check` ve birim testleri (ayrı hedef klasörü `C:/dev/target-coklu`).

**Aşama 1 — kart güvenliği**
- `akis_pkcs11.rs`: `C_GetTokenInfo` (`getTokenInfo`, `TokenInfo`: etiket, seri, `CKF_USER_PIN_COUNT_LOW / FINAL_TRY /
  LOCKED`), PIN dönüş kodları. Sürücüde işlev yoksa hata döner (yükleme bozulmaz).
- `udf_signer.rs`: imza artık "önce kartı tanı, sonra PIN gir": bütün yuvalar PIN'siz taranır, sertifika seri numarası
  (`Imzaci.seri`) tutan **tek** yuvaya, kalan hak uygunsa PIN girilir. Eşleşme yoksa "Av. X'in kartı bulunamadı", PIN
  hiçbir karta gitmez. `certs[0]` / ilk anahtar / `slots[0]` yedekleri yalnız seri bilinmiyor **ve tek kart takılıysa**
  (eski tek avukatlı kullanım). Seçim saf işlev (`yuva_sec`, `pin_denenebilir`), donanımsız sınanıyor.
- `_sign_content`'in sertifikayı yok sayması düzeldi: `sign_document / sign_udf_bytes / _sign_content / _make_sign_sgn`
  açık `Imzaci` (seri, certificateId, ad) taşır.
- Kart PIN'i reddederse hata `PIN_RED_ONEKI` taşır; `GatewaySession::belge_imzala` yalnız o avukatın oturumunu kilitler.
  Kilitli oturumla karta hiç gidilmez. Bütün imzalayan yerler (GercekUyap, sign_udf, ipotek, tebligat 21/2, takip, mts)
  artık `belge_imzala`'dan geçer.
- Giriş: `select_certificate` istenen `certificateId` yoksa **başka sertifika seçmez**; seri/TCKN biliniyorsa ve tutmazsa
  giriş yapılmaz. Kimlik verilmediyse tek sertifika ya da hepsi aynı okuyucudaysa eski davranış; farklı okuyucularda hata.
- Girişler birer birer (`perform_login` içinde `giris_sirasi`); 5975'e PIN giden adım ve PKCS#11 imzaları ortak
  `kart_sirasi` kilidinde.

**Aşama 2 — şema 0054** (`sema/0054_coklu_avukat.sql`, `SEMALAR`'a eklendi): `avukat`, `dosya_avukat`,
`dosya.imzalayan_avukat_id`, `kullanici_avukat`. PIN sütunu yok. `avukat_veri.rs`: girişte kayıt (arka planda, hatası
girişi bozmaz), avukat listesi, çalışan yetkileri, dosya↔avukat bağı, imzalayan çözümü (seçilen → tek bağlı → sor).
`perform_login` artık `GirisKimligi` döndürür (UYAP avukat kimliği, certificateId, konu, ad, seri, TCKN). Seri 5975
kaydından (sertifika base64'ü / serialNumber alanı — alan adı belgesiz, aşama 0 kesinleştirecek), yoksa karttan PIN'siz
okunup TCKN/adla eşleştirilerek bulunur. `eimza_avukatini_kaydet` aynen çalışıyor.

**Aşama 3 — oturum listesi** (`uyap_proxy.rs`): tek `GW` yerine anahtarlı liste (`avukat_oturumlari`, `get_gw_avukat`,
`gw_sec`, `avukat_oturumu_ekle/kaldir`, `varsayilan_avukati_sec`). Anahtar ilk girişte UYAP avukat kimliğine döner.
`get_gw()` = varsayılan avukat (eski çağıranlar değişmedi), `configure()` varsayılanı yeniler, öbürlerini korur.
Geçici hata / deneme zamanı oturum başına (`son_gecici_hata()` durum satırı için). Canlı tutma bütün oturumları dolaşır,
kilitli olanı atlar. Yeniden girişte UYAP avukat kimliği değişirse oturum kilitlenir. Avukatlar arası hız sınırı yok.
`GercekUyap(ind, Option<avukat>)` ve `sign_udf?avukat=` tesisatı hazır (şimdilik herkes `None` → varsayılan).

**Kalanlar**
- Aşama 0 (canlı ön deneme) yapılmadı: 5975 `getCertificates` yanıtında sertifika DER'i / seri alanı var mı, iki okuyucuda
  `certificateId` kalıcı mı — bilinmiyor. Seri bulunamazsa iki kartla imza güvenli biçimde **reddedilir**.
- Aşama 4: isteklerin (yalnız imzanın değil) dosyanın avukatının oturumundan gitmesi, toplu işlerin avukata göre
  gruplanması, `X-CU-Avukat`, gönderim kayıtlarına avukat. Aşama 5–7: tarayıcı çipi, UYAP'tan al + sütunlar, tepsi
  "Avukatlar" ekranı ve yetki ekranı (`kullanici_avukat` boşsa ne olacağı orada kararlaştırılacak).
- Kopyanın canlı veritabanına uygulanması (0054) yalnız kullanıcı onayıyla, yedekten açılmış veritabanında denendikten sonra.

## Yapılanlar 2 (gece 14.12)

Yine yalnız ayrı kopyada (`coklu-avukat` dalı, işlenmedi). Uygulama, sunucu, kart, UYAP, canlı veritabanı yok; yalnız
`cargo check --lib --tests --bins -j 2` (hatasız), hedefli birim testleri ve `node --check`.

**Yetki kuralı (ara karar, kullanıcı onaylamalı):** yönetici bütün avukatları görür. `kullanici_avukat` tablosu
**boşsa herkes bütün avukatları görür** (bugünkü davranış). Tabloya tek satır girilince her çalışan yalnız kendisine
işaretlenen avukatları görür; işareti olmayan çalışan hiçbirini görmez. Hiçbir avukata bağlanmamış dosyalar (avukatı
henüz bilinmeyen) herkese görünür. Yetki 30 sn önbellekli. Veritabanı hatasında hiçbir şey görünmez (kapalı başarısızlık).

**Aşama 4 — yönlendirme** (`avukat_veri.rs`): dosya → avukat: seçili imzalayan → tek bağlı avukat → sor. Gönderimde
(talep, maaş/banka/alacak/varlık, kesinleştirme, yeniden tebliğ, tebligat 21/2, takip açılışı, ipotek, mts) avukat
belirsizse, oturumu yoksa ya da kilitliyse ya da çalışanın yetkisi yoksa dosya **atlanır**: nedeni rapora yazılır, UYAP'a
istek gitmez. Okumada belirsizse dosyada vekil olan ilk kullanılabilir avukat, bağ yoksa varsayılan avukat kullanılır.
- `evrak_toplu.rs`: `Indirme.avukat`. Bütün `_uyap*` istekleri o oturumdan gider. 3–4 sn aralık oturum başına tutulur
  (`SON_ISTEK` oturuma göre); avukatlar arasında sınır yok.
- `icra_guncelle.rs` `coklu_akis`: tek oturumda eski akış aynen çalışır. Çok oturumda dosyalar avukata göre
  gruplanır, her grup kendi oturumuyla sırayla yürür; rapor "— Av. X (N dosya):" başlıklarıyla birleşir. Bütün liste
  her avukatla ayrı alınır, künyeler `dosya_avukat`'a bağlanır. Kapanan dosya denetimi yalnız son grupta yapılır ve
  bütün grupların listesiyle; bir grup eksik kaldıysa denetim o tur yapılmaz.
- `jobs.rs`, `job_handlers.rs`, `ipotek.rs`, `mts.rs`: `ctx.gw()` iş parametresindeki `avukat` ile çalışır. Parametre
  yoksa istekteki avukat (başlık ya da çerez) kullanılır; yetki denetlenir.
- Tarayıcı: `X-CU-Avukat` başlığı / `cu_avukat` çerezi (`istek_avukati`). Başlık katıdır; geçersizse 403 döner. Vekil
  sunucu UYAP'a bu avukatın oturumundan gider. `sign_udf` çok avukatta avukat bilinmeden imzalamaz. 121 talebi ve
  e-imza betikleri (`uyap_proxy.rs`) ile `yazi.js` başlığı yollar.
- Şema **0055**: `gonderim_avukati()` ve `haciz_talebi_gonderim / kesinlestirme_talebi / yeniden_teblig_talebi.avukat_id`.
  Boş bırakılan kayıtta tetik kurala göre doldurur. `portal_talep` (121) gönderen avukatı açıkça yazar.

**Aşama 5 — tarayıcı:** `gorevcubugu.js`'e avukat çipi eklendi. Çip yalnız birden çok avukat varken görünür, avukatın
renginde ve kısaltmasıyla. Menüde yetkili avukatlar ve durumları listelenir; seçince çerez yazılır, sayfa yenilenir.
Öbür betikler `window.CU.avukat` ile kullanır. `icra.js` "UYAP'ta aç" önce dosyanın avukatına geçer: belirsizse ve
o anki avukat dosyada vekil değilse küçük seçim kutusu açılır. `yazi.js` kartı açıldığı avukatla bağlar ve imzalamadan
önce imzalayanı sorar. İmzalayan, kartın oturumundan başka bir avukatsa gönderim yapılmaz (dosyaId o oturuma ait).

**Aşama 6 — listeler:** Dosya Listesi'ne "Avukat" çip sütunu eklendi: süzgeç, sıralama, birden çok çip. Sunucu
satırları yetkiye göre süzer. Plan kutularında avukat dağılımı gösterilir ("12 dosya Av. A, 5 dosya Av. B ile";
`avukat_dagilimi`). Bu hem Dosya Listesi güncellemelerinde hem tebligat/haciz planında. Dosya penceresinde "İmzalayan
avukat" seçimi var (`imzalayan` ucu). `dava_liste.rs`: dava listesi her avukatla alınır, bağ yazılır; taraflar aynı
oturumdan alınır. Uçlar: `avukatlar`, `dosya_avukat`, `imzalayan`, `avukat_dagilimi`, `avukat_yetkileri`, `avukat_renk`.

**Aşama 6 ek (14.12 sabaha karşı) — öbür listeler:** "Avukat" çip sütunu (başlık süzgeci + sıralama, Dosya Listesi
deseni; yalnız birden çok avukat varken görünür) Kesinleştirme (`icra_kesinlestirme.rs`, KS_SUTUN), Sorgu ve sorgu
alt türleri (`icra_sorgu_liste.rs`, `icra_sorgu_tur.rs`), Haciz ve Taleplerim (`icra_haciz_liste.rs`; satırlar
`icra_taleplerim.rs` / `icra_haciz_varlik.rs`), Dava Takip dosya tablosu (Sorumlu'nun yanında; `dava_api.rs` satıra
çipleri koyar, `dava.js`) ve Günlük Rapor'a (`gunluk_rapor.rs` `dosyalar.<id>.avukatlar/avukat`, `rapor.js`; PDF'te
dosya hücresinde avukat adı) eklendi.
Sunucu süzgeci: `icra_api::handle` çalışanın kapsamını istek boyunca iş parçacığına yazar
(`avukat_veri::istek_kapsami_kur`). `icra_listeler::suz`, bütün icra dosya sekmelerinin ortak geçidi; Tebligatlar
sekmesi de buna dahil. Bu geçit yetkisiz avukatın dosyalarını düşürür. Günlük Rapor'da
`gunluk_rapor::avukat_kapsami_uygula` satırları ve `dosyalar`ı süzer, özeti yeniden sayar. Bu ekran raporu, PDF'i
(düzenlenmiş gövde dahil) ve arşivden açılanı kapsar. Dava listesi `avukat_veri::kisi_kapsami` ile süzülür (İş
Listesi uçlarının kişisi). Hiçbir avukata bağlı olmayan dosyalar herkese görünür.

**Aşama 7 — masaüstü ve web:** program penceresinde, paylaşım sürerken "Avukatlar" kartı görünür. Her avukatın durumu
gösterilir: açık / kapalı / kart yok / kilitli. "Avukat ekle…" 5975 sertifikalarını **yalnız düğmeye basınca** okur;
sertifika seçilir, PIN girilir, oturum hemen açılır (`avukat_oturumunu_baslat`). PIN yalnız bellekte tutulur. Kilitli
oturum kaldırılıp doğru PIN ile yeniden eklenir. Paylaşım başlarken bütün avukatlar sırayla açılır. Web'de Ayarlar →
"Avukatlar ve yetkiler" yalnız yöneticiye açıktır: avukat renkleri ve çalışan × avukat onay kutuları. İlk işarette
uyarı çıkar.

**Kalanlar**
- Dava Takip'in Duruşmalar / Süreler / Kararlar sekmeleri, dava dosya paneli, İş Listesi ve dosya penceresi
  (`dosya` ucu) yetkiye göre süzülmüyor. Yalnız listeler süzülüyor; dosya kimliğini bilen doğrudan açabilir.
- Excel çıktılarında (Taleplerim, Dosya Listesi) "Avukat" sütunu yok. Kapsam süzgeci Excel'de de çalışıyor.
- dava.js'te "UYAP'ta aç" yok (yapılacak bir şey çıkmadı).
- Avukat paylaşım dışında eklenemiyor: varsayılan avukat paylaşım başlarken `configure()` ile yenileniyor.
- Varsayılan avukat masaüstünden kaldırılamıyor.
- Ara / gerekçeli karar / takip listesi / PTT yalnız varsayılan (yetkili) avukatla çalışıyor.
- Aşama 0 (canlı ön deneme) hâlâ yapılmadı.

**Riskler**
- UYAP `dosyaId`'sinin oturuma özgü olduğu varsayıldı; bu yüzden bir dosyanın bütün zinciri tek avukatla yürür. Doğru
  değilse zarar yok, yalnız gereğinden sıkı.
- `evrak_belge::taze_kimlik` önbelleği avukattan bağımsız.
- Kapanan dosya denetimi son grubun oturumuyla arıyor.
- `runtime::batch_write` hâlâ genel kilit.
- Tek oturumda 0055 tetiği avukatı kurala göre yazıyor (gerçek imzalayan varsayılan avukat olabilir).
- Gönderim kayıtlarında avukat yalnız 121 talebinde açıkça yazılıyor.

**Sabah canlı denenecekler (iki okuyucu, iki kart; önce yedekten açılmış veritabanında 0054 + 0055):**
1. Paylaşımı A ile başlat. Kartta "Avukat ekle…" → B'nin sertifikası + PIN; B "açık" olmalı. Yanlış PIN → yalnız B
   "kilitli" olmalı, A çalışmaya devam etmeli.
2. Web'de çip görünmeli; B'ye geçince UYAP ekranı B'nin dosyalarıyla açılmalı.
3. Dosya Listesi → "UYAP'tan al: Yeni ve kapanan dosyalar": iki avukatın listesi ayrı alınmalı; Avukat sütunu dolmalı,
   ortak dosyada iki çip görünmeli. Kapanan işaretlemesi yanlış dosyaya dokunmamalı.
4. Ortak dosyada imzalayan seçilmeden toplu talep → dosya "imzalayan seçin" nedeniyle atlanmalı. Seçince doğru kartla
   gitmeli: UYAP'ta gönderen avukatı ve `haciz_talebi_gonderim.avukat_id` kontrol edilmeli.
5. Plan kutusunda dağılım metni çıkmalı; iki avukatın istekleri arasında bekleme olmamalı, aynı avukatta 3–4 sn olmalı.
6. Yazı editörü: B oturumunda açılmış kartta A ile imzala → gönderim reddedilmeli.
7. Ayarlar → yetkiler: bir çalışana yalnız A işaretlenmeli. O çalışan çipte yalnız A'yı, listede A'nın ve bağsız
   dosyaları görmeli. `X-CU-Avukat: B` ile istek 403 almalı.

**Denetim durumu (14.12 sabaha karşı):** Öbür listelerin eki `cargo check --lib --tests --bins -j 2` ile hatasız geçti.
`avukat` (14) ve `gunluk_rapor::` (8) testleri geçti. Sonraki hedefli test koşusu (kesinleştirme, sorgu, haciz,
taleplerim, dava) makinede bellek azalınca sistemce durduruldu ve yeniden başlatılmadı. Excel uçlarına eklenen kapsam
(`icra_api.rs`, `taleplerim_excel` / `tebligatlar_excel`) ondan sonra yazıldığı için hiç derlenmedi. Sabah önce
`cargo check --lib --tests --bins -j 2` ve `cargo test -j 2 --lib icra_kesinlestirme icra_sorgu icra_haciz
icra_taleplerim icra_dosyalar dava_` çalıştırılmalı.
