---
name: borclu-sorgu-kesif
description: "27.11.2026 gece: UYAP borçlu sorguları (araç/tapu/SGK/banka/posta çeki…) uçları, hak sayacı ve canlı deneme sonuçları; plan henüz yazılmadı"
metadata:
  node_type: memory
  type: project
  modified: 2026-11-27T19:30:56.378Z
---

27.11.2026 22:30 keşif (kod yazılmadı, plan sonra yapılacak). Hedef: ruyap dosya panelindeki Borçlular sekmesine sorgu eklemek.

Uçlar (POST JSON, gövde `{dosyaId, kisiKurumId}`):
- Ortak ön ek: `borclu_bilgileri_goruntule_*.ajx`.
- `egm_brd` gövdesine ayrıca `pageIndex` girer. Sayfalıdır. Plaka başına `arac_mahrumiyet_brd {plaka: plakaSifreli}` çağrılır.
- `takbis` ardından `tasinmaz_hisse_brd`/`tasinmaz_takyidat_brd` gelir (tasinmazId, hisseId).
- `banka`, `posta_ceki`, `sgk_haciz`, `icra_dosyasi`.
- SGK 7 alt uç: `sgk_kamuCalisaniBilgileri`, `sskCalisaniBilgileri` …
- Ayrıca: mernis, mersis, iski, gib_adres, gsm, dis_isleri, firma.
- Borçlu listesi: `dosya_borclu_list {dosyaId}`. Alınanlar: kisiKurumId, turu (0 kişi).
- dosyaId oturuma özgü şifreli değerdir, tırnaklarıyla gelir. `search_phrase_detayli` ile alınır (birimTuru2 1101, birimTuru3 2).

Hak sayacı:
- Okuma ucu: `ws_sorgu_bakiyesi.ajx {dosyaId}`. Dönen alanlar: sorguKalanIslemSayisi, ucretsizSorguLimit=5, sorguBakiye, sorguBakiyeAltLimit=50.
- Sayaç dosya başına tutulur, borçlu başına değil.
- Kalan 0 olunca `ws_sorgu_dosya_kontrolu_brd {dosyaList}` çağrılır. ucretAlinacakDosyaSayisi>0 ise sorgu ücretlidir ve onay ister.

Canlı (dosya 2026/27625 Manisa):
- Posta çeki sorgusu kalan hakkı 5'ten 4'e düşürdü.
- SSK Çalışanı sorgusunun sonucu "kayıt yok" çıktı. Hak düşmedi.
- Açık soru: SGK alt sorguları hiç sayılmıyor mu, yoksa yalnız sonuçsuz olanlar mı sayılmıyor?
- EGM'de sonraki sayfa istekleri sayılıyor mu? Bilinmiyor.
- Ham yanıtlar ve bileşen kodları scratchpad'deydi (borclu_sorgu_kesif). Kalıcı değiller.

**Why:** Hak aşılırsa sorgu büro bakiyesinden ücretli olur. Bakiye 2,5 TL, alt limiti 50 TL.

**How to apply:**
- Her sorgudan önce ws_sorgu_bakiyesi ile kalan hak okunur. 0 ise durulur.
- Ücretli onaya hiç girilmez.
- Sonuç `borclu_sorgu` tablosuna yazılır. Tablo şema 0002'de var, kullanılmıyor.
- Canlı deneme yalnız 18:00 sonrası yapılır ([[uyap-canli-tarama-mesai-sonrasi]]).

## 28.11.2026 09:55 — 10 rastgele açık dosyada canlı deneme (kullanıcı onayıyla, cumartesi)
Ham yanıtlar: `C:\Users\WN10~1\AppData\Local\Temp\claude\ace0018d73a7249b\a52dbb5b-d852-4b62-98a7-e7741f881b39\scratchpad\sorgu10\` (sorgu10.py, kayit.jsonl, NN_<uç>.json; kişisel veri, geçici).

Hak sayacı (kesinleşmiş): EGM her sorguda 1 düşer, araç olsun olmasın. Banka 1 düşer (8/8 dosyada sonuç vardı). Posta çeki sonuçsuzken de 1 düşer. TAKBİS yalnız taşınmaz bulunca 1 düşer, "kayıt yok" ise düşmez. SSK Çalışanı sonuçlu da sonuçsuz da düşmez. Ayrıntı çağrıları düşmez: `borclu_bilgileri_goruntule_arac_mahrumiyet_brd`, `_tasinmaz_hisse_brd`, `_tasinmaz_takyidat_brd`. Beş temel sorgu bir dosyada en çok 4 hak yer.
Kesinleşmemiş takip: tüm sorgular `{errorCode:"PRTL_AVKT_10104", error:"…kesinleştirilmediği için sorgulama yapamazsınız."}` döndürür, hak düşmez. Sorgu düğmesi yalnız kesinleşmiş dosyada etkin olmalı.
Ayrıntı uçlarının adlarında `borclu_bilgileri_goruntule_` öneki var. Gövdelerine dosyaId+kisiKurumId girer: mahrumiyet {plaka:plakaSifreli}, hisse {tasinmazId}, takyidat {tasinmazId,hisseId}.
Yanıt biçimleri: `sorguSonucu`/`hasData` güvenilmez (EGM araç bulsa da false; banka hasData true; SSK sonuçlu iken hasData false). Karar sorguSonucDVO içeriğinden verilir:
- EGM: aracBilgileri{aracList[plaka maskeli, marka, model(yıl), ticariAd, renk, cins, plakaSifreli], aracSayisi}.
- Mahrumiyet: otoparkBilgileri[] (yediemin), mahrumiyetBilgileri{hataMesaj, output[takyidatAdi, ekleyenBirim, evrakSayisi, eklemeTarihi, kurumAd…]}. "EGM ile baglanti kurulamadi" hata mesajı olsa bile output dolu gelebiliyor.
- TAKBİS: liste [{tasinmazDVO{tasinmazId, il, ilçe, mahalle, nitelik, ada, parsel, yuzolcum, tesisIslem…}}] ya da düz metin "Kişiye ait taşınmaz kaydı yok." (hasError true). Hisse: {hisseList[hisseId, pay, payda, hisseTip, malik{malikOzetBilgi}, tasinmazId]}. Takyidat: {serhList[serhBeyanTip, sablon, cumle, tarih…], …}.
- Banka: [{bankaAdi, eftKodu, logo(bayt dizisi, PNG), logoBulunamadi}]. Hesap/bakiye bilgisi yok. Logo saklanmamalı.
- SSK: sonuçlu ise {ilkIseGirisTarihi, sicilNo, isyeriBilgileri[isyeriUnvan, isyeriAdresi, isyeriSicilNo, vergiNo, sonIseGirisTarihi, donem]}. Sonuçsuz ise {errorCode:"PRTL_GNL_1-1", params:[mesaj]}.
- Posta çeki: sonuçsuzsa sorguSonucDVO alanı hiç gelmiyor. Önceki dosyada şube boş, bakiye 0 bir satır gelmişti.
- Araç ayrıntısı (28.11): mahrumiyet 4/4 araçta `hatakod -1 "EGM ile baglanti kurulamadi"` döndü, output yine de tamdı (takyidatSayisi = output uzunluğu). UYAP ekranı hatakod≠0 iken listeyi göstermiyor, yalnız hata mesajını gösteriyor. Bizim ekran listeyi göstersin, uyarıyı da yanına yazsın. `evrakSayisi` "2026-9012 İcra" biçiminde geliyor ve birim adıyla birlikte bizim haczimizin konulup konulmadığını gösteriyor. Mahrumiyet türü kodları: 3 HACİZLİ, 4 İH.TEDBİR, 8 REHİNLİ, 35 YAKALAMA, 43 İHTİYATİ HACİZ. Haciz talebi: `getAracHacziParams_brd {}` şerh seçeneklerini döndürür. Talebe plaka=plakaSifreli, plakaYildizli, hacizSerhi girer.
- Açık plaka (28.11, denendi): Talep evrakı yalnız hazırlanır, imzalanmaz ve gönderilmez. 1) `getPortalAvukatTalepList {dosyaId, islemTuru:"haciz"}` çağrılır ve talepKodu 0 "Araç Haczi Talebi" alınır (masrafsız). 2) `getIcraTalepEvrakHazirla.uyap {dosyaId, filename, kisiKurumId, talepBilgileri: JSON[{...tur, sorguId:0, plaka:plakaSifreli, plakaYildizli, hacizSerhi:0, hacizSerhiText:"Haciz", masraf, fields, id:0}]}` gönderilir. Zip yerine `<template>` XML döner. Plaka `<data><talepAciklama>` içinde gelir: "1-35XX0000 plakalı araca HACİZ konulmasını talep ederim." Birden çok araç tek çağrıda numaralı satırlarla gelir. Şerh seçenekleri `getAracHacziParams_brd {}`: Haciz=0, Rehinin Paraya Çevrilmesi=9.
- Kullanıcının haciz sırası kuralları (28.11): Kamu haczi düşmez. Kamu haczi: turu 3 ve kurumAd "Adalet Bakanlığı" değil (vergi dairesi; belediye "İçişleri Bakanlığı" olarak gelir). Rehin (8) düşmez. İcra dairesi haczi sorgu tarihinden 1 yıl önceden eskiyse düşer; aynı birim+evrakSayisi ile yakalama (35) varsa düşmez. Sıra = bizim hacizden önce konmuş geçerli kamu+rehin+icra şerhleri + 1. Saklanacaklar: sorgu tarihi, bizim haciz tarihi, açık plaka, mahrumiyetler. Örnek: 08 numaralı araçta 43 haciz var ama yalnız 2'si geçerli, sıra 3.
- 1 yıl sınırı (kullanıcı, 28.11): Haciz, konduğu günün bir yıl sonrasına denk gelen gün dahil geçerlidir. Örnek: 28.11.2025 haczi için 28.11.2026'da satış istenebilir, 29.11.2026'da haciz düşer. Kural: ekleme günü ≥ sorgu günü − 1 yıl ise geçerli.
- SONRAYA (şimdi yapılmayacak): Haczimiz düşmüşse "haczimiz düşmüş" uyarısı ve haciz talebi düğmesi çıksın.
- İhtiyati haciz araştırması (28.11): Kesin hacze dönüşene kadar İİK 106 süresi işlemez. Yerleşik görüş HGK 2021/1723 ve İBK 2016/4 E. 2018/1 K. Yeni bir HGK kararı (29.04.2026) haciz kararı tarihini esas almış olabilir, tam metni doğrulanmadı. EGM verisi dönüşme tarihini vermiyor. Ayrıca satış istenmişse süre 1 yıl daha uzar (İİK 106/2, 7343). Bunu da EGM'den göremeyiz.
- KARARLAR (28.11, kullanıcı onayladı):
  - İhtiyati haciz düşmez sayılır. Sıraya katılır, ekranda ayrı gösterilir ("kesin hacze dönüşme tarihi bilinmiyor").
  - Satış isteme yakalama şerhiyle başlar. Yakalama yoksa satış da yoktur, 1 yıl kuralı katı uygulanır ("1–2 yıl belki ayakta" diye bir küme yok).
  - Tedbirler (ihtiyati tedbir vb.) mutlaka veritabanına yazılır ve satış engeli olarak uyarı verilir.
  - Tablolar: borclu_sorgu (ortak üst kayıt, hak önce/sonra, ham yanıt) + sorgu_arac + sorgu_arac_mahrumiyet + sorgu_arac_otopark (zorunlu). Diğer türler aynı kalıpla: sorgu_tasinmaz…
- Tapu yanıtları (28.11, 07 dosyası: 6 taşınmaz, ilkinin hisse ve takyidatı çekildi):
  - takbis: [{tasinmazDVO{tasinmazId, tasinmazTip, il, ilce, kurum(tapu md.), mahalle, mevkii?, nitelik, ciltNo, sayfaNo, pafta, ada, parsel, yuzolcum, bagimsizBolum?, tapuBolumDurum, tesisIslem{islemTanimAd, yevmiye{tarih, yevmiyeNo}}}}].
  - hisse: {hisseList[hisseId, pay "371,000", payda, hisseTip(Istirak/Musterek), malik{malikOzetBilgi}, tesisIslem]}.
  - takyidat: {serhList[...]}. Şerh/beyan satırı: serhBeyanTip(Serh/Beyan), sablon("İcrai Haciz", "İhtiyati Haciz", kamulaştırma…), cumle, baslamaTarih, tapuBolum(Zemin/ZeminHisse), lehtarlar. Haciz cumle biçimi: "İcrai Haciz : X İcra Dairesi nin dd/mm/yyyy tarih YYYY/NNNN sayılı Haciz Yazısı"; yazı tarihi ile tescil tarihi (baslamaTarih) 1–2 gün farklı olabilir. Rehin satırı: rehinId, rehinTip, rehinAlacaklilar[0].malik, miktar, miktarBirim, krediTip, faiz, derece, siraNo, tesisIslem.yevmiye (UYAP koduna göre; örnekte rehin yoktu). Takyidat hisse başına çekilir.
- Tapu kararları (28.11, kullanıcı):
  - tasinmazDVO alan alan sütunlara işlenir, tek cümle olarak değil. Hisse bilgisi ve edinme şekli/tarihi (hisse tesisIslem: islemTanimAd, baslamaSekilAd, yevmiye tarih/no) de ayrı sütunlara gider.
  - İştirak hisse ortaklığın giderilmesi gerektirir, bu yüzden hisse ucu önemli.
  - Takyidatta tedbir ve şerhler önemli. Satışa arz şerhi ancak satışın ilerleyen aşamasında işlenir, satışın başladığını tapudan anlamak zor.
  - Satış bilgisi şuradan gelecek: aynı borçlunun borçlu olduğu ve bizim "diğer haciz/rehin alacaklısı" olduğumuz dosyalar genelde satış dosyasıdır (araçta da). Bu dosyalar, takip dosyamıza borçlu üzerinden bağlanmalı. Dosya listesi güncellemesinde rolümüz veritabanına işlenmeli.
  - Açık sorular (kullanıcı sonra cevaplayacak): yazı mı tescil tarihi mi esas alınacak; kamu haczi şablon adları; kamulaştırma ve elbirliği uyarısı; ayrıntıların otomatik çekilmesi.
- Tapu kararları 2 (28.11, kullanıcı):
  - Hacizde yazı tarihi değil, işlenme (tescil, baslamaTarih) tarihi esas alınır. Yazı tarihiyle fark varsa kullanıcıya bildirilir.
  - Kamu haczi genelde vergi dairesi, SGK ya da belediye. Esnek tespit yapılır (anahtar kelimeler) ve kullanıcının onayına sunulur.
  - Şerhler (kamulaştırma, tedbir vb.) ve elbirliği uyarı verir.
  - Tablolar önerildi: sorgu_tasinmaz (tasinmazDVO alan alan), sorgu_tasinmaz_hisse (pay, hisse tipi, edinme işlemi/şekli/yevmiye, elbirliği işareti, haciz özeti), sorgu_tasinmaz_takyidat (şerh/beyan/ipotek; haciz metninden daire, yazı tarihi, dosya no; sınıf; geçerli; bizim; bağlı satış dosyamız mı → dosya_bag ile birim+dosya no eşleşmesi).
  - Cevapsız kalanlar (önerilen varsayılanlar): ayrıntılar otomatik çekilir; zemin şerhleri taşınmaz başına bir kez saklanır; süresi geçmiş beyan "süresi geçmiş olabilir" diye gösterilir.
- Tapu kararları 3 (28.11, kullanıcı):
  - Hisse ve takyidat ayrıntıları sorgudan hemen sonra çekilip veritabanına işlenir.
  - SONRAYA: icra dairesine talep gönderilip tapu takyidatının dosyaya kaydedilmesi istenecek (genel talep; talep türü henüz araştırılmadı).
  - Takyidat borçlu başına saklanır (sorgu → borçlu → taşınmaz → hisse → takyidat). Dosyada birden çok borçlu varsa hepsinin sorgusu ve takyidatı alınır.
  - Hak sınırı: 5 hak dosya başına sayılıyor, borçlu başına değil. Çok borçlulu dosyada hak sırası ve bekletme kuralı belirlenmeli; öneri kullanıcıya sunuldu.
- Tapu kararları 4 (28.11, kullanıcı):
  - Hak kuralı onaylandı: sorgudan önce tahmini hak gösterilir; yetmezse borçlu ve sorgu önceliğini kullanıcı seçer; hak bitince durulur; kalanlar ertesi güne bekleyen iş olur; ücretli onaya hiç girilmez.
  - Takyidat: Bir borçlunun taşınmazındaki takyidatta aynı dosyanın başka bir borçlusu da görünüyorsa (aynı taşınmazda paydaş, ya da o borçlu aleyhine konmuş haciz), bu bağ kaydedilir ve takyidat iki borçluya da bağlanır. Bu durum yoksa takyidat borçlu başına saklanır. (Kullanıcıya bu yorumla teyit edildi.)
- UNUTMA (28.11): Satış eşleşmesi henüz kodlanmadı. Sorgu tabloları yazılırken eklenecek. Araçta mahrumiyet ekleyenBirim + evrakSayisi ("2026-2284 İcra"), tapuda haciz metnindeki daire + dosya no, dosya_bag'deki satis_haciz türündeki bağlı dosyanın birim adı ve dosya_no'suyla eşleşirse "satış bizim bağlı dosyamızda yürüyor" işareti konur. Dosyaya ayrıca "satış dosyası" işareti (Gayrimenkul Satış dairesi ya da satış talebi/kıymet takdiri evrakı) önerildi; kullanıcı yanıtı bekleniyor.
- BANKA kapsamlı inceleme (28.11):
  - Sorgu yanıtı: sorguSonucDVO = [{bankaAdi, eftKodu, logo (PNG bayt dizisi, ~4,5 KB), logoBulunamadi}]. Yanıtın büyük kısmı logo (24–74 KB). Hesap, şube, bakiye yok. Kaynak GİB: "aktif hesabı bulunan bankalar". 8/8 dosyada sonuç vardı (3–11 banka, 16 farklı banka). sorgulamaTuru "BANKA". Eski biçimde bankaUnvan alanı olabilir. Sonuçsuz sorgunun hak düşürüp düşürmediği bilinmiyor.
  - UYAP ekranı: sonucu TalepGondermeContext.bankaList'e yazıyor; "Banka Haciz Talebi" bileşeni bu listeyi gösteriyor ama bankayı kullanıcı elle seçiyor.
  - getBankaHacziParams_brd {} (okuma, hak düşmez) → [bankalar(58: ilgili, ilgiliKisiIlkKisiKurumId, mersisNo, rol "Tebligat Yapılacak 3. Taraf"), hesap türleri(15: tktId HTBLG0001.., kod, aciklama), evrak(MZK haciz müzekkeresi, IHB 89/1, IHB_2 89/2, IHB_3 89/3), hariç(MAAS, BELEDIYE)].
  - Ad eşleme: sorgudaki ad ile talep listesindeki ad farklı ("T.C. ZİRAAT BANKASI A.Ş." ↔ "TÜRKİYE CUMHURİYETİ ZİRAAT BANKASI ANONİM ŞİRKETİ"). Kısaltma açılımıyla 16 bankanın 15'i tek adaya eşlendi. T.O.M. KATILIM BANKASI (eft 213) UYAP haciz listesinde yok.
  - Talep: talepKodu 4 "Banka Haczi Talebi", className AvukatTalepBankaHacziDVO, talepMasrafi 28,70 TL BANKA BAŞINA (masraf = banka sayısı × 28,7), postaMasrafId 3585. Talep alanları: bankaList (id virgüllü), bankaListStr, hesapList (tktId), hesapListStr, evrakAdi/STR, haricAdi/STR, dogmusDogacakAlacaklar, tarafList (diğer kesinleşmiş borçlular), 89/2 ve 89/3 için tebligTarihi (önceki ihbarnamenin tebliğ tarihi). Kişi borçluda varsayılan MAAS, kurum borçluda BELEDIYE.
  - getIcraTalepEvrakHazirla ile yalnız hazırlama denendi (imza/gönderim yok). Metin: "1-<BANKA> nın <hesap türleri> hesap türlerine, doğmuş ve doğacak hak ve alacaklarına haciz konulması için 89/1 haciz ihbarnamesi gönderilmesini talep ederim."
  - getTakibiKesinlesenBorcluListesi_brd {dosyaId}: takibi kesinleşmiş borçlular. Kesinleşmemiş dosyada [] döner. Sorgudan ÖNCE hak harcamadan uygunluk kontrolü için kullanılır. MERNİS ayrıntısı da veriyor (meslek, öğrenim).
- BANKA kararları (28.11, kullanıcı):
  - Önce sorgu ve veritabanı: her sorguda sorgu tarihi ve sonuçlar kaydedilir.
  - Talep ayarları Ayarlar menüsünden: 89/1 mi haciz müzekkeresi mi gönderilecek; başka (kesinleşmiş) borçlular talebe eklensin mi.
  - Talep içeriği: bütün hesap türleri, maaş hesabı hariç, doğmuş ve doğacak hak ve alacaklar dahil.
  - Borçlulara da aktif/pasif ayrımı (dosyalardaki gibi). Pasif borçlular sorgu ve haciz işlemlerine katılmaz.
- PLAN 1. aşama (28.11, onay bekliyor):
  - A) Borçlu aktif/pasif: dosya_taraf.islem_durumu (+not, tarih, bekleme bitişi), dosya bazında. Pasif ya da beklemede borçlu veya dosya sorguya ve hacze girmez.
  - B) Ortak sorgu altyapısı: borclu_sorgu üst kaydı (hak önce/sonra, sonuç durumu, logosuz ham yanıt). Önce kesinleşme kontrolü (getTakibiKesinlesenBorcluListesi_brd), sonra hak kontrolü. Tahmini hak gösterilir; yetmezse öncelik seçilir; kalanlar ertesi güne kalır.
  - C) Banka: sorgu_banka + banka_rehberi (EFT kodu → UYAP banka kimliği; listede olmayan banka işaretlenir).
  - D) Ayarlar → "Haciz talepleri" bölümü (buro_ayar): banka evrakı 89/1 ya da müzekkere; diğer kesinleşmiş borçlular eklensin mi. Sabit kurallar: bütün hesaplar, maaş hariç, doğmuş ve doğacak dahil.
  - E) Dosya paneli → Borçlular: "Banka sorgula" düğmesi ve sonuçlar; aynı gün yapılmış sorgu varsa uyarı.
  - F) Test: sahte yanıtlar (sabahki 8 gerçek yanıt), uçtan uca PG; canlı deneme yalnız onayla.
  - Sonra: 2. aşama araç ve tapu; 3. aşama SGK ve posta çeki (önce inceleme).
- 1. AŞAMA KODLANDI (28.11 akşam; commit yok, exe yerine konmadı):
  - Şema 0024_borclu_sorgu.sql: dosya_taraf.islem_durumu (+not, tarih, bekleme_bitis) ve uyap_kisi_kurum_id; borclu_sorgu'ya durum, hata_metni, kalan_once, kalan_sonra; sorgu_banka, uyap_banka, banka_rehberi tabloları.
  - src/borclu_sorgu.rs: sorgu_adimi. Sırası: dosya ve borçlu aktif mi → getTakibiKesinlesenBorcluListesi_brd (kesinleşmeyi yazar, kisiKurumId'yi saklar; 29.11.2026'dan beri YALNIZ GEREKİNCE: seçilen borçluların hepsinin kesinleşmesi UYAP'tan son 30 günde okunmuş ve kimliği kayıtlıysa atlanır, kayıtlı kimlikle sorulur; sorgu hata / ret dönerse liste o an okunur, kimlik değişmişse sorgu bir kez yeniden denenir; `KAYITLI_KIMLIK_GUN`, `kayitli_kimlik_sql`) → bakiye → sorgu → bakiye → kayıt. Aynı gün sorgulanmışsa tekrar=true olmadan yeniden sorulmaz. Hak 0 ise durur. Gerekirse getBankaHacziParams_brd ile UYAP banka listesi alınır, rehber eşlenir.
  - Tek dosya işi: DosyaIstegi.sorgu ({borclular, turler:["banka"], tekrar}). Yalnız sorgu istenirse takip türü okunmaz.
  - API: GET borclu_sorgulari?dosya=, POST borclu_islem_durumu, GET/POST haciz_ayarlari, GET banka_rehberi, POST banka_rehberi_karar.
  - Arayüz: icra.js panel → Borçlular kartı → sorguBolumu (işlem durumu, "Banka sorgula", bugün sorgulandıysa iki tık, son sonuç ve banka etiketleri). ayarlar.js → "Haciz talepleri" bölümü (89/1 ya da müzekkere, diğer borçlular, banka rehberi onayı).
  - Testler: lib 119 geçti; uçtan uca PG senaryosu borclu_sorgu::veritabani_senaryosu (sahte UYAP) geçti.
- 2. AŞAMA KODLANDI (28.11 gece; commit yok, exe yerine konmadı): araç ve tapu.
  - Şema 0025_arac_tapu_sorgu.sql: sorgu_arac, sorgu_arac_mahrumiyet, sorgu_arac_otopark, sorgu_tasinmaz, sorgu_tasinmaz_hisse, sorgu_tasinmaz_takyidat, kamu_kurum_aday, kamu_kurum.
  - src/sorgu_varlik.rs: ayrıştırma, ortak sira_hesapla (kamu/rehin/ihtiyati düşmez; icra 1 yıl, sınır günü dahil; araçta yakalamalı korunur; aynı anda işlenen önde sayılır), bizim haczimiz ve bağlı dosya eşleşmesi (Kunye: ad_anahtari(birim) + no_coz), tapu haciz metni çözümü (daire, yazı tarihi, no, tarih farkı), kamu_aday ve kurum kararı (kamu_karari → hisse_ozet_yenile), plakalar_coz.
  - borclu_sorgu::sorgu_adimi: arac → EGM ilk sayfa + her araç için mahrumiyet + açık plaka (Araç Haczi Talebi evrakı yalnız hazırlanır; TALEP_GONDER çağrılmaz); tapu → TAKBİS + hisse + takyidat. Ayrıntılardan sonra bakiye bir kez daha okunur, hak düşmüşse uyarı verilir. EGM'de 50'den fazla araç varsa yalnız ilk sayfa alınır, uyarı verilir.
  - API: GET kamu_adaylari, POST kamu_karari {anahtar, kamu}. Panel: Banka/Araç/Tapu düğmeleri, araç ve taşınmaz kartları (sıra etiketleri, açılır mahrumiyet/otopark/takyidat, kamu kararı düğmeleri). Ayarlar → Haciz talepleri → Kamu kurumu kararları.
  - Testler: lib 125 geçti; uçtan uca PG geçti. Bir çalıştırmada testin sonundaki "sunucu durmuş olmalı" kontrolü bir kez düştü, iki tekrarda geçti; sebebi bulunamadı. Şüphe: açılıştaki geri doldurma iş parçacığı ile kapatma arasında zamanlama.
- SGK İNCELEMESİ (28.11 akşam, canlı; 8 dosya × 7 alt sorgu + 1 SGK Haciz):
  - Uçlar (borclu_bilgileri_goruntule_*.ajx, {dosyaId, kisiKurumId}): sgk_kamuCalisaniBilgileri (4/C çalışma), sgk_kamuEmekliBilgileri (4/C emeklilik), sgk_sskCalisaniBilgileri (4/A çalışma), sgk_sskEmekliBilgileri (4/A emeklilik), sgk_bagkurCalisaniBilgileri (4/B tescil), sgk_bagkurEmekliBilgileri (4/B emeklilik), sgk_isYeriBilgileri (borçlunun işvereni olduğu işyerleri), sgk_haciz (ayrı menü).
  - HAK: 7 alt sorgunun hiçbiri hak düşürmüyor (48 sorgu, hak sabit). sgk_haciz 1 hak düşürüyor.
  - Olumsuz yanıt: sorguSonucDVO {errorCode:"PRTL_GNL_1-1", params:["Borçlunun 4/X (...) kapsamında aktif bir … kaydı bulunmamaktadır."]}.
  - Alanlar (UYAP ekran kodu + canlı):
    - kamu_calisan: kurum, kurumIl, kurumIlce, iseBaslamaTarihi, unvan, durumKapsami, durumAciklamasi.
    - kamu_emekli: emekliKaydi4C[] sicilNo, aylikBaslamaTarihi, unvan, yakinlik, derece, kademe, bankaAdi, bankaIli, subeAdi, aylikTur, pay, payda, aylikDurumu, aylikPeriyot.
    - ssk_calisan: sicilNo, ilkIseGirisTarihi, isyeriBilgileri[] isyeriUnvan, isyeriAdresi, isyeriSicilNo, vergiNo, donem, mernisNo (işveren TC), sonIseGirisTarihi, araciTuru (Asıl/Alt İşveren), istenCikisTarihi, asilIsverenUnvan/Adres/SicilNo/VergiNo.
    - ssk_emekli: emekliKaydi4A[] bankaAdi, subeAdi, sicilNo, tahsisNo, aylikBaslangicTarihi, aylik, pay, payda, kesinti, donem.
    - bagkur_calisan: tescilKaydi4B[] bagNo, tescilTarihi, terkTarihi, terkAciklama ("#01-İşi Bırakma"), meslekIli, meslekIlcesi. Canlıda terk edilmiş kayıt da "sonuç var" döndü.
    - bagkur_emekli: emekliKaydi4B[] aylikNevi, bankaAdi, aylikGelirKatSayisi, subeAdi, yakinlik, odemeDonemi, aylikBaslangicTarihi, brutAylik, tahsisDosyaNo, ekOdemeTutari, tahsisIlAdi, saglikKesintiTutari, durum, toplam.
    - isYeri: {borcluKisiMi, isyerleri[] siraNo, unvan, il, eskiSubeKodu, yeniSubeKodu, mahiyet, adres, yoneticiler[] (tcKimlikNo, ad, soyad, baba/ana, cinsiyet, doğum, yoneticiKod "İŞVEREN"…), yoneticiler (üst), isyeriHataMesaji, yoneticiHataMesaji}. sorguSonucu kayıt yokken de true.
    - sgk_haciz: [{kisiTipString ("SSK İşvereni (Gerçek)", "Bağ-Kur Sigortalı Aktif", "SSK İşvereni (Araci)", "GSS Sigortalısı (Gerçek)", "Diğer - Gerçek"), show}]. show=true olanlarda UYAP "Haciz Talebine Ekle" gösteriyor (kurumAdi=kisiTipString; SGK Mosip haczi). Tutarsızlık: Bağkur tescilinde terk 03.04.2026 varken sgk_haciz "Bağ-Kur Sigortalı Aktif" dedi.
  - Maaş haczi talebi (talepKodu 1, 440 TL): getMaasHacziParams_brd → çalışma durumu 0 Çalışan Kamu, 1 Çalışan Özel, 2 Emekli Kamu, 3 Emekli Özel. Masraf durum 2/3 için 0, diğerlerinde 440. Çalışan için maaş veren kurum dosyaya "aracı kişi kurum" taraf olarak eklenir (avukatPortalDosyaTarafKaydet.ajx; getDosyaTarafListesiWithTarafRol). Alanlar: kurumAdi, kurumId, calismaDurumu, maasininBirBoluDordu, alacaklarininTamami, emekliIkramiyeHaczi, nafaka, nafakaTutari, aciklama.
  - Ham yanıtlar: scratchpad/sgk/ (geçici).
- SGK KARARLARI (28.11, kullanıcı):
  - SGK ikiye ayrılır: "SGK sorgusu" (7 alt sorgu) ve "SGK Haciz" (ayrı, 1 hak).
  - SGK sorgu düğmesinde alt seçenekler çıkar; her alt sorgu ayrı zaman ve istek maliyeti olduğu için kullanıcı seçer.
  - İşveren dosyaya taraf olarak EKLENMEZ. İşveren kayıtları veritabanına eklenir: borçlu iş değiştirebilir; işveren maaş ödemesi yapar ve ileride tahsilat eşleşmesi bununla yapılacak.
  - Kaynaklar arası tutarsızlık (Bağkur tescili ile SGK Haciz gibi): veriler ayrı ayrı tutulur, birleştirilmez.
- 3. AŞAMA KODLANDI (28.11 gece; commit yok, exe yerine konmadı): SGK.
  - Şema 0026_sgk_sorgu.sql: sorgu_sgk_alt (alt sorgu başına durum, mesaj, ham), sorgu_sgk_calisma, sorgu_sgk_emeklilik, sorgu_sgk_bagkur, sorgu_sgk_isyeri (+_yonetici), sorgu_sgk_haciz, isveren (anahtar vergi:/sicil:/kamu:/ad:), borclu_isveren (taraf_id = kişi, kapsam 4A/4C, giriş/çıkış, dönem, aracı türü, asıl işveren, ilk/son görülme).
  - src/sorgu_sgk.rs: ALT_SORGULAR (kod, uç, ad, kapsam), alt_sonucu (params → yok; iş yerinde sorguSonucu=true'ya güvenilmez), sgk_yaz (işverenleri rehbere yazar, dosyaya taraf EKLEMEZ), sgk_haciz_yaz, panel okuma, borclu_isverenleri.
  - borclu_sorgu: TURLER'e "sgk" ve "sgk_haciz" eklendi; SorguIstegi.sgk_alt eklendi (sgk için zorunlu). sgk_adimi: hak yalnız başta ve sonda okunur; başta hak 0 ise sorgu yapılmaz; "bugün sorgulandı" kontrolü yok. sgk_haciz normal akışta 1 hak.
  - Arayüz: "SGK sorgula ▾" (7 onay kutusu + Tümü, istek sayısı, seçim localStorage cu-sgk-alt), "SGK Haciz sorgula", alt sorgu başına sonuç, SGK Haciz etiketleri (talep eklenebilir), İşverenler listesi.
  - Testler: lib 127 geçti; uçtan uca PG geçti (7 alt sorgu, hak başta ve sonda, işveren ve asıl işveren rehberde, taraf sayısı değişmedi, SGK Haciz 5→4).
- POSTA ÇEKİ İNCELEMESİ (28.11):
  - Uç: borclu_bilgileri_goruntule_posta_ceki.ajx {dosyaId, kisiKurumId}. Hak: sonuç olsun olmasın 1 düşer (9/9 gözlem).
  - Yanıt: kayıt yoksa sorguSonucDVO alanı HİÇ yok (8/8). Kayıt varsa sorguSonucDVO = [{kimlikNo, vergiNo, unvan, ad, soyad, babaAd, anaAd, dogumTarih (yyyymmdd sayı), hesapSubeAd, hesapBakiye, hacizKoyan, hacizTarih (sayı), hacizTutar, isNew}]. Tek örnek (Manisa, 27.11): şube boş, bakiye 0, haciz alanları boş; buna rağmen sorguSonucu true, hasData false.
  - UYAP ekranı yalnız "Kişiye/Kuruma ait posta çeki kaydı var/yok" yazıyor; kararı alanın varlığına göre veriyor (içeriğe bakmıyor). Kayıt varsa "Haciz Talebine Ekle" çıkıyor (dosyaTurKod 294 hariç).
  - Talep: talepKodu 3 "Posta Çeki Haczi Talebi", AvukatTalepPostaCekiDVO, masraf 2,90 TL, postaMasrafId 4864. Seçenek yok ({...tur, sorguId:0, masraf, fields:[{id:"",title:""}]}). Hazırlanan metin: "1-Entegrasyon sorgusu sonucu gelen Posta Çeki hesabına haciz konulması için yazı yazılmasını talep ederim." UYAP kayıt olmasa da evrakı hazırladı (kontrol talep gönderiminde olabilir; denenmedi).
- POSTA ÇEKİ KODLANDI (28.11 gece; commit yok): Şema 0027_posta_ceki.sql (sorgu_posta_ceki; hesap_bilgisi_bos). borclu_sorgu: TURLER'e "posta_ceki", POSTA_CEKI ucu, posta_satirlari / posta_gunu (19790808 → tarih) / posta_bos_mu / posta_yaz / posta_sonuclari. Rapor özeti: "N posta çeki hesabı" ya da "kayıt var, hesap bilgisi boş". Panel: "Posta çeki sorgula", hesap şubesi ve bakiyesi, "Hesapta haciz var" uyarısı. Varsayılanlar kullanıcıya bildirildi: üç durum, haciz bilgisi uyarı olarak, talep sonraya. lib 128 geçti, uçtan uca geçti.
- Posta çeki (28.11, kullanıcı isteği): 0 TL bakiye de saklanır ve "bakiye 0,00 TL" diye gösterilir (hesap var ama boş; sonradan yatan para için anlamlı). Bakiye alanı gelmediyse boş kalır.
- FİRMA İNCELEMESİ (28.11):
  - Uç: borclu_bilgileri_goruntule_firma.ajx {dosyaId, kisiKurumId}. UYAP menüsünde type 0: yalnız kişi borçluda. HAK: sonuç olmasa da 1 düşer (04 dosyası: liste boş, 2→1; deneme orada durduruldu, olumlu yanıt görülmedi).
  - Yanıt: sorguSonucDVO {data: {durum, liste: [...]}, metadata: {FMTY:"SUCCESS", FMTE, FMC}}. Kayıt yoksa liste []; sorguSonucu false.
  - Liste satırı alanları (UYAP ekran kodu): firmaUnvani, mersisNo, ortaklikTuru, tescilDurumu, aktifPasif, merkezSube, tCKimlikNo, adi, soyadi, pasaportNo, tur, yetkiSuresi, baslangicTarihi, bitisTarihi. UYAP "Kişiye ait firma kaydı var/yok" yazıyor.
  - Talep (satırda "Haciz Talebine Ekle"; büyük olasılıkla talepKodu 48 "Şirket Ortaklığının Haczi Talebi", doğrulanmadı): talepIslemTuru 0 Haciz İhbarnamesi / 1 Haciz Müzekkeresi; firma dosyada 3. şahıs olmalı (yoksa "Taraf Ekle" → avukatPortalDosyaTarafKaydet; kişi kurum id = kisiKurumID); adresTuru (GET_PORTAL_TALEP_ADRES_TURU_LIST), adres (ICRA_TEBLIGAT_TALEP_ADRES_SORGULA), tebligatTuru = postaMasraflariId (GET_PORTAL_TALEP_TEBLIGAT_TURU_LIST; masraf = fiyati), isteğe bağlı "Ticaret Sicil Müdürlüğüne" (KEP ücreti eklenir: GET_PORTAL_AVUKAT_KEP_UCRETI), aciklama. Alanlar: firmaUnvani, ortaklikTuru, aktifPasif, kisiKurumId, adresTuru/Aciklama, adres, tebligatTuru/Aciklama, masraf, ticaretSicilMudurlugu, kepUcretiAlinacak.
- FİRMA OLUMLU ÖRNEK (28.11, 06 dosyası 2026/29459; hak 2→1): data.liste = 4 satır = 2 şirket × 2 rol. Satır: {firmaUnvani, mersisNo, ortaklikTuru ("GERÇEK ORTAK" | "Müdür"), tur ("ORTAK" | "TEMSILCI"), aktifPasif ("Aktif"), tescilDurumu ("TescilEdilmis"), merkezSube ("Merkez"), tCKimlikNo, adi, soyadi, pasaportNo, baslangicTarihi ("31.12.2024"), bitisTarihi (""), yetkiSuresi ("Aksi karar alınıncaya kadar" temsilcide)}. Pay oranı / sermaye bilgisi YOK. Aynı şirket her rol için ayrı satır (MERSİS ile gruplanır). Olumluda sorguSonucu true, hasData false.
  - Hak belirsizliği: firma sorgusu 04 ve 06'da 1 düşürdü, ama İzmir 4. İcra 2019/9008 (yenilenmiş eski dosya; kayıt yok) dosyasında 5→5 kaldı. Sebebi bilinmiyor (eski / yenilenmiş dosyalar ücretsiz hak sayacına girmiyor olabilir). Kod hakkı her zaman önce ve sonra okumalı.
  - Kullanıcı kararı: toplu sorguda firma da dahil, sorgu türlerini kullanıcı seçer. Talep tasarımı olumlu sonuçtan sonra konuşulacak.
  - Aday bulma yöntemi işe yaradı: SGK iş yeri sorgusunda kendi adına iş yeri çıkan borçlu.
- FİRMA KODLANDI (28.11 gece; commit yok): Şema 0028_firma.sql (sorgu_firma, sirket [anahtar mersis:/ad:], borclu_sirket [taraf_id, sirket_id, rol ORTAK|TEMSILCI; tekil]). borclu_sorgu: TURLER'e "firma", FIRMA ucu, firma_satirlari / firma_ozeti / firma_yaz / firma_sonuclari (MERSİS'e göre gruplu) / borclu_sirketleri. Rapor: "N şirket; ortak olduğu: M". Panel: "Firma sorgula", şirket başına roller, "Şirketler" listesi (ortak → "pay haczi mümkün"). lib 129 geçti, uçtan uca geçti. Talep tasarımı sırada (yalnız ORTAK satırlarında talep).
- MERNİS BAĞLANDI (28.11 gece; commit yok; 30 gün kuralı sonra kaldırıldı, aşağıya bak): Şema 0029_mernis_sorgu.sql (sorgu_mernis: adres alanları + adres_ham jsonb; geçmiş). borclu_sorgu: TURLER'e "mernis" (uç icra_mernis::MERNIS_SORGUSU). Yanıt icra_mernis::mernis_adresi ile çözülür. mernis_kaydi_yaz: borclu_mernis'te yalnız adres + ham + zaman güncellenir, 21/2 sonucu (kategori, teblig_adresi, aciklama) KORUNUR. mernis_onbellegi / mernis_kopyala: aynı kişinin (herhangi bir dosyada) son 30 gündeki sonucu UYAP'a sorulmadan kullanılır; tekrar=true (iki tık) ile sorulur. Panel: "MERNİS sorgula" (30 gün içinde ise "N gün önce sorgulandı — yine de sor"), son adres. MERNİS'in hak düşürüp düşürmediği canlıda görülecek (kalan hak kaydediliyor). lib 129, uçtan uca geçti.
- MERNİS 30 GÜN KURALI KALDIRILDI (28.11, kullanıcı): Kural, veritabanı yokken 21/2 menüsüne her girişte yeniden sorgu atılmasın diye konmuştu; sonuç artık kayıtlı olduğu için gereksiz. icra_mernis'ten ONBELLEK_GUN ve onbellek() silindi; borclu_sorgu'dan mernis_onbellegi / mernis_kopyala / mernis_son silindi. Kalanlar: (1) 21/2 toplu sorgusunda kesin sonuçlu (uygun/farklı) borçlu yeniden sorulmaz (mer_onbellek sayacı; rapor "kayıtlı kesin sonucu kullanıldı"); (2) MERNİS düğmesinde öbür sorgular gibi yalnız "aynı gün iki tık". Kesinleştirme yardım metni güncellendi. lib 129, uçtan uca geçti.
- İCRA DOSYASI İNCELEMESİ (28.11):
  - Uç: borclu_bilgileri_goruntule_icra_dosyasi.ajx {dosyaId, kisiKurumId, pageSize:100, pageNumber[, il | bagliDosyaYil + bagliDosyaSira]}. DÜZELTME (kullanıcı uyardı): "İl veya Dosya No Yıl bilgisi boş olamaz" doğrulaması YALNIZ kurum borçluda (borcluBilgileri.tarafTuru == 1). Kişi borçluda il/yıl gönderilmez ve bütün icra daireleri aranır. il = plaka kodu (illeri_getirJSON.ajx).
  - Anlamı: borçlunun ALACAKLI olduğu icra dosyaları (borçlunun alacağı; haczedilebilir).
  - HAK: sorgu başına 1 düşer, sonuç olmasa da. 05 dosyası il=35 ile (yanlışlıkla sınırlı) 2→1; 08 dosyası il göndermeden (bütün daireler) 2→1. İkisinde de kayıt yok. "İl başına hak" diye bir şey YOK; o yorum yanlıştı.
  - Kayıt yokken: sorguSonucDVO hiç yok, sorguSonucu false.
  - Satır alanları (ekran kodu): birimAdi, dosyaNo, dosyaId, guncelKisiKurumId, dosyaAcilisTarihiStr, dosyaKapanisTarihiStr, dosyaDurumuAciklama, takipTurAciklamasi, takipYoluAciklamasi, takipSekliciklamasi (UYAP yazımı). Sayfalı (100'er; az gelirse son sayfa).
  - Talep (satırda "Haciz Talebine Ekle"; talep listesinde talepKodu 7 "Alacaklı Olduğu Dosya", masraf 0): {...tur, sorguId:0, dosyaId (bulunan dosya), kisiKurumId: guncelKisiKurumId, birimAdi, dosyaNo, dosyaTurKod, masraf}.
  - 10 rastgele açık dosya (28.11 akşam; 9'u İzmir Abonelik, 1'i İzmir 3. İcra; kişi borçlu, il yok): 0/10 kayıt, hepsinde hak 5→4. Abonelik borçluları bireysel tüketici; alacaklı oldukları dosya beklenmez. Olumlu örnek için esnaf/şirket ortağı borçlu daha uygun (ör. 06 dosyasının borçlusu: 2 şirkette ortak, SGK işvereni; 06'da 1 hak kaldı).
  - İKİNCİ 10 DOSYA (Abonelik dışı, 28.11 akşam): 1 olumlu (Denizli İcra 2025/9009: 5 kayıt), 6 sonuçsuz (hak 1 düştü), 3 RED: "Bu işlemi bu dosya için gerçekleştiremezsiniz. Dosyada ALACAKLI vekili değilsiniz." Redde hak DÜŞMEDİ (Çorlu 2025/14025, İzmir Banka Alacakları 2025/9005, Büyükçekmece 2024/162965). Sorgu yalnız alacaklı vekili olduğumuz dosyada yapılabilir; kodda rolümüz (dosya_taraf.bizim_vekil, rol alacakli) önceden denetlenmeli.
  - OLUMLU YANIT: sorguSonucDVO = liste; sorguSonucu true, hasData false. Satır: {birimAdi, dosyaNo, dosyaId, dosyaTurKodu (35 icra / 1 talimat), dosyaTurKoduAciklama, dosyaDurumuAciklama ("Açık"), dosyaAcilisTarihiStr ("2025-04-30 00:16:10"), takipTurAciklamasi ("iLAMSIZ"), takipYoluAciklamasi, takipSekliciklamasi (UYAP yazımı), tarafRolu ("ALACAKLI"), guncelKisiKurumId (borçlunun o dosyadaki kimliği), dayanakBelgeZorunlumu (bool)}. Kapanış tarihi alanı açık dosyalarda yok. Talimat dosyalarında takip türü alanları yok. Örnek: 5 dosya (Antalya Genel ×2 kambiyo, Bakırköy 7 talimat, Denizli ×2).
- İCRA DOSYASI KODLANDI (28.11 gece; commit yok): Şema 0030_icra_dosyasi.sql (sorgu_icra_dosyasi; borclu_alacakli_dosya rehberi [taraf_id, birim_adi, dosya_no tekil]). borclu_sorgu: TURLER'e "icra_dosyasi", SorguIstegi.il (1–81), Aday.kurum. Rol denetimi: alacakli_vekili_mi → işaretlere göre alacaklı vekili değilsek istek atılmaz (işaret yoksa gider). Kurum borçluda il yoksa istek atılmaz. icra_dosyasi_adimi: 100'erlik sayfalar; her sayfadan sonra hak okunur, 2. sayfadan itibaren hak düşerse durur; en çok 20 sayfa. Alacaklı vekili reddi "reddedildi". Panel: "İcra Dosyası sorgula" (+ kurum borçluda il seçimi), dosya listesi, "Alacaklı olduğu dosyalar" rehberi. Testte bir döngü hatası (2. sayfanın iki kez istenmesi) yakalandı ve düzeltildi. lib 129, uçtan uca geçti.
- BES (28.11 gece): Ekran bileşeni main.js'te değil, tembel yüklenen parça 5043'te (static/js/5043.83e70aa3.chunk.js; 200 parça scratchpad/chunks altında). Uç borcluBilgileriGoruntuleBES.ajx {dosyaId, kisiKurumId}. Yanıt (koddan): sorguSonucDVO.data.tcknList[0].sirketList[{sirketAck}]; sirketAck doluysa "Kişiye ait BES hesap kaydı var" yazıp şirket adlarını tablolar. Hak sayacı bileşeni var, ücret kontrolü (ws_sorgu_dosya_kontrolu) de var. CANLI: 10 rastgele dosyanın (hepsi İzmir Abonelik) 10'unda {"errorCode":"SYS_GNL_10262","error":"Gerçekleştirdiğiniz İşlemde Hata Oluştu..."}; hak düşmedi. Menü tanımı main.js'te yok (sunucudan geliyor olabilir). Kullanıcının UYAP ekranında denemesi bekleniyor.
