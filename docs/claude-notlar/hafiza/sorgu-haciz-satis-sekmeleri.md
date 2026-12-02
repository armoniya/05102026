---
name: sorgu-haciz-satis-sekmeleri
description: "İcra Takip Süreçleri'ne Sorgu / Haciz / Satış sekmeleri: plan notu, kararlar, Sorgu sekmesinin kodlanan aşamaları (1, 2, 2b); exe en son (28.11.2026)"
metadata:
  node_type: memory
  type: project
  originSessionId: a52dbb5b-d852-4b62-98a7-e7741f881b39
  modified: 2026-11-28T17:06:45.997Z
---

28.11.2026'da kullanıcı sorgu kodlarından sonra üç iş tanımladı: (1) Süreçler'de sorgu sonuçlarını gösteren arayüz: Sorgu, Haciz, Satış sekmeleri; (2) varlıklara daha önce işlem yapılmış mı (dosyadan veritabanına veri çekme) + iş ataması; (3) kendi dosya penceremiz. Önce (1) planlanıyor. Talepler bütün sorgu kalemlerinden sonra.

Yerler:
- Plan notu: `C:\Users\WİN10\Desktop\süreçler\sorgu haciz satış sekmeleri.md` (kararlar tablosu sonunda).
- Arayüz taslağı (uydurma veri): https://claude.ai/artifact/NqBsRivaR3kA3PpJF2f54u — kaynağı oturum scratchpad'inde, kalıcı değil; güncellemek için önce artifact'ı oku.

Önerilen tasarım (onay bekliyor): Sorgu satırı = borçlu, sorgu türleri sütun; Haciz satırı = varlık; Satış satırı = hacizli araç / taşınmaz. Sekmeler UYAP'a istek atmaz; toplu sorgu "Sorgula…" kutusundan, veritabanında tutulan sırayla.

28.11 akşamı: kullanıcı planı ve taslağı beğendi ("Çok iyi. Çok hoşuma gitti"); altı karara tek tek yanıt vermedi, önerilerle devam edildiği kendisine bildirildi. İki isteği yapıldı: taslağa sütun başlığı süzgeçleri eklendi ([[sutun-basligi-suzgeci]]); taslaktaki durum renkleri temaya eklendi (`uyap_core/enjekte/tema.css`, `--cu-d-iyi / -uyari / -kritik / -bilgi / -mor / -notr`, her biri `-zemin` ve `-yazi` tonuyla; Koyu temada ayrı; 9 temada karşıtlık hesaplandı, henüz hiçbir ekran kullanmıyor). Haciz sekmesi [[haciz-talebi-takibi]] planıyla yeniden tanımlandı (Talep → Karar → İşlem → Sonuç adımları, 8 durum kartı).

KARARLAR (kullanıcı, 28.11.2026 gece; ilk plandaki altı soru):
1. Haciz'de her varlık bir satır, ama alt alta ve DOSYA BAŞINA BİR GRUP olarak.
2. Abonelik, Banka, Gayrimenkul Satış ayrılır. Gayrimenkul Satış ve bütün ipotek dosyalarında (başka dairede açılmış olsa da) ve rehin dosyalarında başka malvarlığı sorgulanıp işlem yapılamaz → Sorgu ve Haciz kapsamı dışı. MTS'de sorgu ve haciz yapılmaz. (Uygulama kuralı: daire adı "Gayrimenkul Satış" ya da takip yolu rehnin / ipoteğin paraya çevrilmesi, takip şekli Örnek 6, 8, 9. Kullanıcı kuralı gördü, tek düzeltmesi: rehin açığı belgesine dayanan takiplerde bütün sorgu ve hacizler yapılabilir → kapsamda.)
3. Standart sorgu kümesi ve sırası kabul: SGK → Araç → Tapu → Banka → SGK Haciz → Posta çeki → Firma → İcra Dosyası.
4. Tazelik varsayılan 30 gün ("sorgu eskidi"); kullanıcı Ayarlar'dan değiştirir.
5. "Kişi başına tek sorgu" REDDEDİLDİ: aynı kişi başka dosyamızda yeni sorgulanmış olsa bile her dosyadan ayrı haciz uygulanır; sorguyu atlamak yanlış. (Bunu bir daha önerme.)
6. Sıra ertesi gün tek tıkla "Devam et"; kendiliğinden başlatma sonraya.
EK İSTEKLER (kullanıcı, 28.11.2026 gece):
- Sorgu sekmesi UYAP'a istek atmaz; sorgulama sekmenin İÇİNDEN yapılır.
- Sorgu sekmesinin altında ALT SEKMELER: "Tümü" (bütün sorgular tek tabloda) + her sorgu türü için ayrı liste (Banka, Araç, Tapu, SGK, SGK Haciz, Posta Çeki, Firma, İcra Dosyası). Kodlandı (aşağıda 2b).
- Sıra: önce toplu sorgu sırası (2. aşama), sonra alt sekmeler. EXE EN SON değiştirilecek (kullanıcı böyle istedi; ara aşamalarda exe önerme).
- Haciz planının beş kararı ve maaş müzekkeresi sorusu kullanıcıya yeniden yazıldı; yanıt bekleniyor.

Açık + alacaklı vekili olduğumuz 6.448 dosya: Abonelik 5.283, Genel 1.039, MTS 124, Gayrimenkul Satış 2.

1. AŞAMA KODLANDI (28.11.2026 gece; exe yerine konmadı, commit yok): Sorgu sekmesi, görüntüleme.
- `src/icra_sorgu_liste.rs` (satır = borçlu; kapsam, küme, ipotek / rehin eleme, gruplar, süzgeç, sıralama; ayar `buro_ayar.sorgu_ayarlari` = tazelik_gun + standart küme), uçlar `sorgu_listesi`, GET / POST `sorgu_ayarlari`.
- `icra.js`: sekme 'sorgu' (Tebligatlar'dan sonra), `d.sg`, `sgCiz`, `D()` üç sekmeyi tanır; durum renkleri `--cu-d-*`. `ayarlar.js`: Ayarlar → Sorgu.
- Testler: lib 133, uçtan uca (`icra_sorgu_liste::veritabani_senaryosu`), `python araclar/icra_sorgu_sekmesi_test.py uyap_core/enjekte/icra.js <çıktı> uyap_core/enjekte/tema.css` (çizim, süzgeçler, 9 temada karşıtlık).
- Tuzak: `icra_tebligat::tr_kucuk` Türkçe harfleri de sadeleştirir ("Örnek 9" → "ornek 9"); karşılaştırma dizgilerini ASCII yaz.

2. AŞAMA KODLANDI (28.11.2026 gece; exe yerine konmadı, commit yok): toplu sorgu sırası.
- `src/icra_sorgu_sira.rs` (plan + tahmin, kalıcı sıra `sorgu_sirasi` şema 0031, sonuç işleme, `Mod::Sorgu` çalıştırıcısı); uçlar `sorgu_plani` (GET / POST), `sorgu_sirala`, `sorgu_sirasi`, `sorgu_sira_bosalt`. Başlatma: POST `/__uyap_agent__/icra_guncelle {mod: "sorgu"}` (dosyaları sunucu sıradan seçer).
- `borclu_sorgu::sorgu_adimi` artık `AdimSonucu` döner; `SorguIstegi.kalemler` (toplu sıra) ve HAK ZİNCİRİ: hak dosyada bir kez başta, sonra her sorgunun ardından okunur (borçlu başına 31 istek → 24). Tek dosya sorgusu da böyle.
- Benim verdiğim, kullanıcıya bildirilen ama AYRICA ONAYLANMAMIŞ tasarım kararları: (a) dosya içinde hak TÜR öncelikli dağıtılır (önce bütün borçluların SGK'sı, sonra araçları …); (b) SGK hak harcamaz ama hak 0 iken o da sorulmaz; (c) nedeni bilinmeden üç turda yapılamayan kalem "hata" olur; (d) "Yalnız sıraya al" düğmesi (taslakta yoktu).
- Arayüz: `icra.js` sgPlanKutusu / sgSiraKutusu, satır seçimi (`d.sg.secim`, bağ kimlikleri), "Sırada" kartı ve hücre işareti. Kutular `.sg-kutu` sınıfını taşır (`.i-gt` DEĞİL: toplu iş paneli ilk `.i-gt`'yi değiştirir).

2b. AŞAMA KODLANDI (aynı gece): Sorgu alt sekmeleri.
- `src/icra_sorgu_tur.rs`, uç `sorgu_tur_listesi?tur=`; satır = bulunan kayıt (banka, araç, hisse, SGK kaydı …), dosya başına grup; türe özgü sütunlar sunucudan gelir (`sutunlar`). Sütun anahtarları sorgu parametreleriyle çakışmamalı (`tur`, `sira` … yerine `dtur`, `hsira`).
- Durum: var / yok / sorgulanmadi / engel; tazelik ayrı süzgeç (`yas`). Açılışta `grup=var`. "Sorgu eskidi" kartı görünen durumun içinde süzer (benim kararım; taslakta eskimiş kayıt ayrı gruptu, kayıt listeden düşmesin diye değiştirdim; kullanıcıya bildirildi).
- "<Tür> sorgula…" planı alt sekmenin süzgeciyle ister (`{alt, suzgec}`); alt sekmelerde satır seçimi yok.
- Testler: lib 140+, uçtan uca (sıra: sahte UYAP ile istek sayıları; tür listesi: sekiz tür), tarayıcı testi aynı dosyada (alt sekme için Araç örneği).
- Sıradaki: Haciz sekmesi ([[haciz-talebi-takibi]]; beş karar bekliyor), Satış sekmesi, sonra exe.

Planlarken öğrenilenler (kod ve yerel API):
- Exe 29.11.2026 12:06'da değişti: 28–29.11 işleri artık canlı programda; şema 23–34 (sorgu tabloları dahil) ilk PIN girişinde uygulanır. Bkz. [[exe-degisim-adimlari]].
- Yerel API yanıtı `{ok, veri}` sarmalıdır; `x-uyap-local-token` başlığı ister. Sayım için UYAP'a gitmeden kullanılabilir.
- Kesinleştirme kapsamı MTS'den gelen dosyaları dışlar; bu yüzden o dosyalarda UYAP kesinleşmesi hiç okunmadı (UYAP'ta kesinleştiği kayıtlı 448 borçlu, programın hesabıyla 1.744).
- Kayıtlı tebligatlar (69.608) Haciz ve Satış sekmelerini sorgusuz besler: banka ihbarnameleri, maaş müzekkeresi, kıymet takdiri, satış ilanı, sıra cetveli.
- İş ataması için hazır altyapı: `is_otomatik.rs` (durum olayı → şablon → iş).

İlgili: [[oncelik-sirasi]], [[borclu-sorgu-kesif]], [[dosya-bag-rol]], [[secime-islem]].
- KARAR (kullanıcı, 29.11.2026): Sorgu ve Haciz ekranlarında HER borçlu / dosya görünür; kesinleşmediği bilinen, itirazlı / durdurulmuş, elle durumlu ve pasif olana UYAP isteği atılmaz; kesinleşmesi belirsiz olanda iş kesinleşmeyi UYAP'ta kendiliğinden denetler. Kural ve uygulama: [[haciz-talebi-takibi]] (29.11 KARARLAR satırı); kod `icra_sorgu_liste::kesinlesme_karari`, `Satir::engel` / `denetlenecek`. Kaynakta; exe'de yok.
- TASARRUF (kullanıcı kararı 29.11.2026: "Exe değişimi öncesi tasarruf planını uygula"): kesinleşen borçlu listesi (dosya başına 1 istek) artık her gelişte okunmaz. Liste her okunduğunda (sorgu, Kesinleştirme "UYAP'tan al", haciz denetimi) borçlunun UYAP kimliği de saklanır (`dosya_taraf.uyap_kisi_kurum_id`; `icra_kesinlestirme::uyap_kesinlesmesini_yaz`). `borclu_sorgu::sorgu_adimi`: seçilen borçluların hepsinin kesinleşmesi UYAP'tan son 30 günde okunmuş ve kimliği kayıtlıysa liste atlanır (`KAYITLI_KIMLIK_GUN`, `kayitli_kimlik_sql`; `Aday::kayitli_kimlik`, `AdimSonucu::liste_okunmadi`). Yedek yol: kayıtlı kimlikle sorgu hata / ret dönerse liste o an okunur (adım başına bir kez); borçlu listede yoksa kesinleşmemiş yazılır ve kalan sorguları atlanır, kimlik değişmişse sorgu bir kez yeniden denenir. Tahmin: `icra_sorgu_sira::istek_tahmini(…, hazir)` + `hazir_borclular`. Rapor satırı: "… N dosyada kesinleşen borçlu listesi yeniden okunmadı". Arayüz değişmedi.
  - Gerçek veri (29.11 yedeği): kesinleşmiş 1.515 dosyada tam turda 2.937 geliş → liste 2.937 yerine 1.515 kez okunur (1.422 istek az, ≈ 71 dk). Belirsiz 3.443 dosyada üst sınır 3.196. Yedekte kimliği kayıtlı borçlu yoktu: tasarruf dosyaya ikinci gelişten başlar.
  - Benim seçtiklerim (kullanıcı ayrıca onaylamadı): 30 günlük geçerlilik (kimliği değişen borçluda UYAP'ın davranışı canlıda görülmedi; reddetmeyip boş sonuç verirse yanlış "kayıt yok" yazılabilir; canlıda doğrulanınca uzatılabilir). Hak okumalarına dokunulmadı (ücretli sorgu güvencesi). Canlı deneme kullanıcıda: bugün sorgulanmış dosyanın kartından tek SGK alt sorgusu → raporda "… yeniden okunmadı (1 istek az)".
- HACİZ SEKMESİ (29.11.2026 akşam): ilk parçası yazıldı (zincir listesi + "Bekleyen süreler"); ayrıntı [[haciz-talebi-takibi]] son DURUM satırı ve belgenin 28. bölümü. Sekme sırası: … Tebligatlar, Sorgu, Haciz, Dosya Bağları … Satış sekmesi yok.
