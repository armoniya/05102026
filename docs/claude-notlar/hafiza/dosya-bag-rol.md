---
name: dosya-bag-rol
description: "28.11.2026: avukat rolünü veritabanına yazma ve 'diğer haciz/rehin alacaklısı' (satış) dosyalarını aynı borçlu üzerinden takip dosyamıza bağlama işi; plan onay bekliyor"
metadata:
  type: project
---

28.11.2026'da kullanıcı borçlu sorgusunu ara verip dosya listesi güncellemesine döndü. İstediği: rolümüz veritabanına işlensin. Bizim alacaklı vekili olduğumuz takip dosyası ile aynı borçlunun borçlu olduğu ve bizim diğer haciz/rehin alacaklısı vekili olduğumuz dosyalar bağlansın. Bu dosyalar genelde satış dosyasıdır; araç ve tapu sorgusunda satışın başladığını gösterir ([[borclu-sorgu-kesif]]).

Durum (yerel API, 28.11):
- Rol bugün kaydedilmiyor. `icra_dosyalar::benim_rolum` her listede vekil adlarından yeniden hesaplıyor.
- Rol sayıları: alacaklı 7270, diğer_alacakli 210 (204'ü açık; 30'u Gayrimenkul Satış, 19'u Banka dairesinde), borçlu 200, 3. kişi 34, diğer 27. 36679 dosyanın rolü bilinmiyor; bunların çoğu taraf bilgisi çekilmemiş kapalı dosyalar.
- Yalnız ada göre eşleştirince 210 dosyadan 110'unun borçlusu bizim alacaklı dosyalarımızda da borçlu.
- taraf.tckn ve mersis_no UNIQUE, yani kimliği bilinen kişi bütün dosyalarda aynı taraf_id ile geçer.
- Taraf yazımı: `icra_kayit::borclu_vekillerini_yaz` (taraf_bilgisi_zamani orada güncellenir). Son şema dosyası 0022.

**Why:** Satış dosyası bağı, araç ve taşınmazda satışın başlayıp başlamadığını gösterir. Haciz sırası ve düşme hesabı buna dayanır.

**How to apply:** Plan kullanıcıya sunuldu (28.11): şema 0023 (dosya.avukat_rol + dosya_bag tablosu), rolün taraf yazımında kaydedilmesi, yerel geri doldurma, bağın önce kimlik sonra ad ile eşleşmesi. Yanıtı bekle; tapu açık soruları da beklemede.

KARARLAR (28.11, kullanıcı):
1. Bağ için aynı müvekkil şarttır. Bizim alacaklı sıfatındaki müvekkilimiz/müvekkillerimiz ve borçlu her iki dosyada aynı olmalı. Talimat dosyaları da bağlanır: alacaklı ve borçlu aynı, ama dosya icra değil talimat (satış talimatla da yapılabilir).
2. Ad ile eşleşme olabilir, ama kullanıcı kontrol edip onaylamadan bağ geçerli sayılmaz.
3. Önce yalnız veritabanı tarafı yapılır, ekran sonra.
4. Rolün her seferinde hesaplanması yerine kaydedilmesi onaylandı. Rol dosya_taraf satırına "bizim vekilimiz" işaretiyle yazılır. dosya_bag tablosu genel olur (talimat, iflas, satış/diğer haciz; ileride dava ve ortaklığın giderilmesi).
Bulgu: UYAP'ın talimat dosyası arama kaydında ve dosyaAyrintiBilgileri_brd yanıtında asıl dosya bilgisi yok. Evrak açıklamalarına bakılmadı. Veritabanında 275 talimat (82'si açık ve rolümüz alacaklı) ve 1 iflas dosyası var.
KARARLAR 2 (28.11): Müvekkillerden en az biri ortak olması yeter. Kapalı dosyalar bağlanmaz.
Talimat asıl dosyası (28.11, canlı): `list_dosya_evraklar.ajx {dosyaId, pageNumber}` → tumEvraklar{"<no>(Talimat Dosyası)": [...]}. Tür "İcra Dairesi Talimat Gönderme Yazısı" olan satırda gonderenYerKisi asıl dairedir (örn. "İzmir 2. İcra Dairesi"), gonderenDosyaNo asıl dosya numarasıdır ("2019/9002"). Veritabanındaki dosya_no yenilenmiş dosyada "2019/9002 - ( 2015/9003 )" biçiminde, bu yüzden ön ekle eşleştirilir. Örnek doğrulandı: Adana 1. Genel 2024/9010 talimatı → İzmir 2. İcra 2019/9002; alacaklılar ve borçlu aynı. Bu bilgi taraflarla birlikte çekilecek (talimat başına 1 ek istek, 275 dosya).
DURUM (28.11 öğle): Veritabanı tarafı kodlandı ve test edildi. Commit yok, exe yerine konmadı.
- Dosyalar: src/sema/0023_dosya_bag.sql, src/icra_bag.rs (yeni); icra_dosyalar.rs (avukat_anahtarlari / vekillerde_avukat_var ayrıldı, talimat_asil_eksik eklendi, yeni avukat eklenince arka planda hepsini_guncelle çalışıyor); icra_guncelle.rs (TarafIsi.talimat_asil, evrak listesi isteği, her dosyadan sonra icra_bag::dosya_guncelle); veritabani.rs (şema 23 + açılışta gerekirse_geri_doldur); lib.rs.
- Testler: `cargo test --lib` 114 geçti. Uçtan uca PG testi `icra_bag::veritabani_senaryosu` dahil geçti.
- Dosya Listesi rolü hâlâ çalışma anında hesaplıyor (aynı kural). Rolün işaretten okunması sonraki adım.
- Sıradaki: kullanıcı onayıyla release derleme, exe değişimi (şema ve geri doldurma uygulanır), gerçek veride bağ sayılarının raporu. Bağ onay ekranı daha sonra.
DURUM 2 (28.11 öğleden sonra):
- "Rolüm" artık kalıcı işaretten okunuyor. Kullanıcı kararı: her açılışta hesaplanmaz, güncelleme ya da bağlama sırasında kaybolmasın. Dosya Listesi (satirlari_oku), Tebligatlar (avukat_rolleri) ve Kesinleştirme `icra_dosyalar::bizim_taraflar_sql` + `kayitli_rol` kullanıyor.
- İşaretler ve bağlar, taraf yazan üç fonksiyonun sonunda yazılıyor: icra_kayit dosya_taraf_kaydet_roller, borclu_vekillerini_yaz, borclu_kimliklerini_kaydet → icra_bag::dosya_guncelle. avukat_ekle bütün dosyalar için yeniden hesaplıyor; e-imza girişinde bu iş arka planda çalışıyor.
- Bağ onayı: "Dosya Bağları" sekmesi (icra.js bagCiz). Uçlar `GET baglar?durum=bekliyor|gecerli|reddedildi|hepsi&dosya=` ve `POST bag_karari {id, onay}`.
- Testler: lib 114 geçti, uçtan uca PG testi geçti. araclar/icra_dosya_listesi_test.py değişiklikten ÖNCE de bozuktu (mobil "Araçlar ▾" düğmesi beklenmiyor), benim değişikliğimle ilgisi yok.
- Sonraya: elle bağlama (kendi dosya penceremiz yazılınca). Exe değişimi ve commit onay bekliyor.
DURUM 3 (28.11): Satışı kim yapıyor ve satış başladı mı — kodlandı ve test edildi.
- Kullanıcı kuralı: bağlı dosyada alacaklı vekiliysek satışı biz yaparız (talimat). Diğer haciz/rehin alacaklısıysak satışı başkası yapar. Bağ türü satis_haciz → `diger_haciz` olarak yeniden adlandırıldı. `icra_bag::satisi_yapan`.
- Satış başladı: evrak türü/açıklamasında satış talebi, kıymet takdiri, satış ilanı, satışa arz, ihale vb. geçerse dosya.satis_durumu='bekliyor' olur ve kanıt saklanır. Kullanıcı "Satış başladı / Hayır" der (POST satis_karari {dosya, onay}). Karar korunur.
- Evrak listesi taraf güncellemesinde çekiliyor (`icra_bag::evrak_gerekli_sql`): talimatın asıl dosyası okunmamışsa ya da diğer haciz/rehin/talimat alacaklısı olduğumuz açık dosyada liste 7 günden eskiyse. evrak_listesi_kaydet → dosya.evrak_listesi_zamani + satis_isaretle.
- Şema 0023 genişletildi (henüz hiçbir kurulumda uygulanmamıştı): evrak_listesi_zamani, satis_durumu, satis_kanit, satis_kanit_tarihi, satis_karar_zamani.
- Dosya Bağları sekmesine "Satış" sütunu eklendi. lib 116 geçti, uçtan uca PG testi geçti.
