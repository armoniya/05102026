---
name: yeni-takip-sorusu
description: "Yeni açılan icra takibinde 'UYAP'tan alayım mı?' sorusu (12.12.2026): harç ödemesinden yakalanır; ilk canlı deneme ödeme ucu yanlış olduğu için çıkmadı, düzeltildi; teşhis izi GET .../yeni_takip/iz"
metadata:
  type: project
---

12.12.2026, kullanıcı: "İcra takibi açtığımda otomatik olarak dosyayı uyaptan almak isteyip istemediğimi sormasını istiyorum."

**Kullanıcı kararları:** takip hem UYAP ekranından hem MTS / XML / ipotek araçlarından açılıyor; soru esas no çıkınca
(harç ödendikten sonra) gelsin; kapsam künye + takip türü + taraflar (kesinleşme yok, takip yeni).

**Yapılan:** `src/yeni_takip.rs` + `buroya_ekle.js` sonundaki soru kutusu.
- Programın araçları harcı ödemiyor; ödeme her durumda UYAP ekranından vekil sunucudan geçiyor. Kanca `uyap_proxy.rs`
  (portal_talep'in yanında) ve `office_agent.rs` (dış ağ) içinde.
- **İlk canlı deneme (12.12, 15:25 exe) kutu çıkmadı:** kanca `davaAcilisOdemeIslemleri_brd.ajx`'e bakıyordu. O uç MTS
  notunda "terk edildi" diye yazılı; UYAP ekranı `mtsDavaAcilis_BRD.ajx` (büyük harf BRD, {dosyaId, odemeTipi:"7"},
  yanıtta `dosyaNo` esas no) kullanıyor. Düzeltme (17:13 exe): uç adı küçük harfle, "davaacilis" geçen ve "evrak"
  geçmeyen her .ajx ödeme sayılır; yanıttaki esas no Tamamlanmayan Dosyalar listesinde aranır, bulunmazsa daire adı
  olmadan aday olur (kart numarayla UYAP aramasından).
- **İkinci canlı deneme (17:14 exe) de çıkmadı; iz gerçeği gösterdi:** genel haciz takibinde ödeme ucu GERÇEKTEN
  `davaAcilisOdemeIslemleri_brd.ajx` ({dosyaId, odemeTipi:"7", kisiKurumId, ...}), yanıt `{"type":"success","message":
  "... <strong>İzmir 10. İcra Dairesi</strong> - <strong>2026/10552</strong> esas numaralı dosyanız açılmıştır."}`.
  Ödenen dosya Tamamlanmayan Dosyalar listesinden ÇIKIYOR (liste kayıtlarında `dosyaNo` alanı hiç yok; alanlar
  `birimID`, `birimAdi`, `dosyaID`, `taraflar`). Düzeltme (17:29 exe): daire + esas no iletiden okunur
  (`iletideki_esas`); taraflar ve birimID ödeme jetonuyla son listeden; kart numara + birimId ile UYAP aramasından.
  `davaAcilisIptalEt_brd.ajx` ödeme sayılmaz.
- **Üçüncü deneme (17:48 exe) çalıştı:** kutu çıktı, dosya eklendi. Kullanıcı sonra: "Ayrı bir kutu çıkmasını değil,
  ödeme yapıldığında gelen kutucuk ile birlikte tek bir kutucuk olmasını istiyorum." → (18:24 exe) soru UYAP'ın ödeme
  kutusunun içine, "esas numaralı dosyanız" metin düğümlü öğenin altına konur (`ytKutuIci`, XPath, her çerçevede 700 ms);
  POST `kutuda` ayrı pencereyi bastırır; UYAP kutusu cevapsız kapanırsa `sorma`. Ayrı pencere yalnız yedek: kutuda
  gösterilmemiş ve 15 sn'den eski aday (GET adaylar artık `yas`, `kutuda` taşır). UYAP kutusunun DOM'u bilinmiyor; yalnız metinle bulunuyor.
  18:26 exe denemesinde kutuya girmedi: XPath `//*[contains(text(),…)]` yalnız ilk metin düğümüne bakıyordu; düzeltme
  `//text()[contains(.,…)]` + parentElement (yalnız JS). Enjekte betikleri `_EK_BETIK_ONBELLEK` (Lazy) ile ilk
  kullanımda önbelleğe alınır: JS değişikliği derleme istemez ama program yeniden başlatılmalı.
  18:31 denemesi: soru kutuya girdi ama kutu boydan boya uzadı (bizim metin en altta) ve soruda dosya no yoktu.
  Tahmin: ileti ile simge yan yana dizili alanda blok dar sütuna sıkıştı. Düzeltme: blok iletinin İÇİNE, tam genişlik;
  hâlâ < 260 px ise en çok 4 üst öğeye taşınır (dialog/modal/popup sınırında durur); soru "2026/x numaralı dosyayı…".
- Kullanıcı: "liste kendiliğinden yenilensin" → büroya ekleme bitince `buroya_ekle.js` BroadcastChannel
  "cokluuyap-buro" yayar (kart "Büroya ekle" + yeni takip); `icra.js` açıksa gösterdiği sekmeyi `yukle()` ile yeniler
  (alana yazarken / süzgeç kutusu açıkken / sayfa gizliyken bekler, 3 sn'de bir yeniden dener).
- UYAP `dosyaId`'si her yanıtta değişen jeton: dosya daire + taraflar metniyle (ya da ödeme yanıtındaki esas noyla)
  izlenir. Liste görülmezse ödemeden 8 ve 60 sn sonra kendisi ister (en çok 2 istek).
- Uç: `/__uyap_agent__/icra_guncelle/yeni_takip` (GET adaylar, GET `iz`, POST `al` {anahtar}, POST `sorma` {anahtarlar}).
  `iz`: açılış / ödeme / harç / tamamlanmayan / tevzi geçen son 40 POST'un kırpılmış istek-yanıtı ve modülün kararları
  (yalnız bellekte). Kutu yine çıkmazsa önce buna bak; alan adları tahminle yazılmıştı.
- `al` → mevcut "Büroya ekle" tek dosya işi (`dosya_isi_govdeden`, pub(crate)).

**How to apply:** Bu makinede Windows Python yok (12.12): `arayuz_denetim.py` çalışmadı, kuralları elle grep'le
denetledim. İlgili: [[arayuz-sozlugu]], [[oncelik-sirasi]], [[exe-degisim-adimlari]].
