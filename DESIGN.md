# Çoklu UYAP / Armonia — Tasarım kuralları

Arayüz yapmadan ya da değiştirmeden önce bu dosyayı oku. Her kural kullanıcının kendi düzeltmesinden çıktı; altındaki
yorumda tarih ve kullanıcının sözü var. Yeni bir düzeltme bir kuralla çelişirse kullanıcıya sor, yenisini yazmadan
eskisini sessizce ezme. Denetlenebilen kurallar `Uyap Haricen Giriş/ruyap/araclar/arayuz_denetim.py` ile otomatik
aranır; arayüz işinden sonra çalıştır.

Ana hedef (01.12.2026): kolay, yumuşak, işi kolaylaştıran ve iş yaptıkça rahatlama hissi veren bir arayüz.
**Basitlik ve sadelik ödün verilmez kuraldır**; ikisi çatışırsa sadelik kazanır.

## Yerleşim ve sadelik

- **Programa yeni sabit düğme, kenar düğmesi ya da ayrı pencere eklenmez; yeni özellik çekmecenin Araçlar sekmesine,
  dosya kartına (bağlama) ya da web arayüzüne konur. Eklentiler UYAP'ın kendi düğmelerini asla örtmez.**
  Why: kullanıcı programı ve tepsiyi hafifletmeye çalışıyor; UYAP'a alışmış kullanıcı ekrana dağılmış yeni düğmeleri
  öğrenmekte zorlanıyor.
  <!-- 2026-11-11: "sağdan soldan çok fazla buton giriyor, UYAP'ın düğmelerini kapatıyor"; 2026-11-16: "programı şişiriyorsun, ben tepsi ve programı hafifletmeye çalışıyorum" -->

- **Yeni liste ve ekranlar 1366×768'de denenir: karar verdiren sütunlar solda, süzgeç amaçlı sütunlar (ör. Alacaklı)
  sonda; tablonun üstü sıkı (açıklama tek satır, uzunu ipucunda); kart adları 16 karakteri geçmez.**
  Why: kullanıcının ekranı küçük; tablo yana kaydığı için sütun sırası neyin görüneceğini belirler.
  <!-- 2026-11 (ekran-1366x768 notu) -->

## Hareket ve geri bildirim

- **Sık yapılan işte (liste satırı, sekme geçişi, süzgeç, klavye kısayolu) animasyon olmaz; seçimler fare taklidiyle
  değil anında yapılır. UYAP'ın animasyonlarını kapatan `uyap_core/enjekte/tema.css` bloğu korunur.**
  Why: her animasyon ve taklit tık kullanıcıya bekleme olarak döner.
  <!-- 2026-11-10: "Gereksiz tıklamaları hiç sevmiyorum", "yine fare tıklaması gibi; yani yine bekliyoruz" -->

- **Yumuşaklık yalnız şu üç yolla verilir: basılabilen öğede `:active { transform: scale(.97) }` (120 ms); beliren
  öğe 200 ms, kaybolan 140 ms, eğri `var(--cu-ease-out)` (`cubic-bezier(0.23, 1, 0.32, 1)`, tema.css); iş bitince
  ✓ / ! işaretli kısa bildirim (`window.__uyapBildirim(metin, 'tamam' | 'hata')`). Gösteri animasyonu, ardışık giriş
  gösterisi, süs hareketi yok. `transition: all`, `scale(0)` ve `ease-in` kullanılmaz; hareket
  `prefers-reduced-motion` ile kapanabilir olur, üzerine gelme renkleri `@media (hover: hover) and (pointer: fine)` içinde.**
  Why: kullanıcı yumuşak ve rahatlatan bir his istiyor ama beklemek istemiyor. *Sayılar Emil Kowalski ilkelerinden
  önerildi, kullanıcı planı onayladı.*
  <!-- 2026-12-01: "Amacımız kolay, yumuşak, iş yapmayı kolaylaştıran ve iş yaptıkça rahatlama hissi veren bir ui ux. Tabi basitlik ve sadeliği de ödün vermez kuralımız olarak koruyalım" -->

## Renk ve tema

- **UYAP'ın gri fonları, renkleri, simgeleri, yazı tipleri ve yükleme animasyonları kullanılmaz; varsayılan Armonia
  paletidir (adaçayı #7D9A7D, koyu #1F2A24, kırık beyaz #FBFCF6). İstisna: "UYAP" ve "Koyu" temaları seçenek olarak
  kalır. Arayüzden "bizim arayüzümüz" diye söz edilir, tema.css "UYAP'ın teması" diye anlatılmaz.**
  Why: fikri mülkiyet ve programın kendi kimliği.
  <!-- 2026-11-14: kullanıcı defalarca vurguladı, "UYAP'ın hiçbir tasarım öğesi kalmayacak" -->

- **Renk ya da tema değişikliğinden sonra ana sayfa, İcra / İş Listesi ve dosya kartında bütün deri temalarına
  sırayla geçilerek karşıtlık taraması yapılır (düğme metni ile ilk saydam olmayan ata zemin, eşik 3).**
  Why: rengi başka bir öğeden okuyan yerler sessizce okunmaz hale geliyor.
  <!-- 2026-11-23: "Niye sıçıp batırdın böyle?" (üst çubuk rengi ana sayfa bandını ve "PDF Paylaş" düğmesini okunmaz yaptı) -->

## Listeler ve toplu işler

- **Her liste ilk sürümünden sütun başlığı süzgeci (ara, A→Z / Z→A, onay kutulu değer listesi, "Tümünü seç") ve
  sıralamayla gelir; konan süzgeçler tablonun üstünde ✕ ile kaldırılabilir etiket olarak görünür.**
  Why: bu programdaki bütün listelerin ortak davranışı; eksik olursa kullanıcı unutuldu sanıyor.
  <!-- 2026-11-28: "listelerde sütun başlarına filtreleme eklemeyi unutmuşsun. Bizim her arayüzümüzde bu filtreleme oluyor." -->

- **Toplu iş düğmesi seçim varsa yalnız seçili kayıtlara, seçim yoksa o sekmenin süzgecindeki kayıtlara işler; kapsam
  düğmenin yanında yazar. UYAP'a gitmeden önce istek sayısı ve süre tahmini gösterilir.**
  Why: UYAP'ı yormamak birinci öncelik; süzgeç dışına giden istek gereksiz trafik.
  <!-- 2026-11-19: "Gereksiz trafik istemiyorum"; 2026-11-28: "1) UYAP'ı yormamak, 2) kullanım kolaylığı ve sadelik" -->

- **İşlem yapılamayan kayıt (kesinleşmemiş, pasif, elle değer girilmiş borçlu vb.) listeden gizlenmez: görünür, nedeni
  yazar, ona istek atılmaz. Ön denetim ayrı adım ya da kapalı seçenek yapılmaz; iş kendisi en ucuz yoldan denetler.**
  Why: kullanıcı veriyi toplu görüp toplu yönetmek istiyor; gizlemek denetimi imkânsız kılıyor.
  <!-- 2026-11-29: "Kesinleştirme olmayan dosyalar da görünsün ki kullanıcı kesinleştirmeyi kontrol etsin. Sadece istek atılmasın." -->

- **Uzun ad (firma unvanı, daire adı) tabloda en çok iki satır görünür, sonu "…"; tam metin hücrenin ipucundadır
  (`icra.js` `ikiSatir`). Telefondaki kart görünümünde tam yazılır. Tutar, tarih ve numara hiç kesilmez.**
  Why: tek uzun unvan satırı dört satıra çıkarıp listeyi okunmaz yapıyordu.
  <!-- 2026-12-01: uç veri sınamasından sonra kullanıcı seçimi: "2 satırda kes" -->

## Metin

- **Düğme fiilleri sözlükten seçilir: "UYAP'tan al" (UYAP'tan büro kayıtlarına getirir), "sorgula" (kuruma sorar;
  kime sorulduğu yazılır), "gönder" (e-imzalı, geri alınamaz; düğmede "…"), "yeniden hesapla" (yerel hesap). Aynı iş
  her sekmede aynı adı taşır. "Güncelle", "tara", "oku", "çek", "eşleştir" yeni düğme metninde kullanılmaz.**
  Why: aynı işin sekmeye göre farklı adı vardı, "güncelle" her şeye deniyordu.
  <!-- 2026-11-29: "butonların isimleri ve yaptıkları iş çok karışık"; 2026-11-20: "adları ne işe yaradıklarını anlatmıyor" -->
