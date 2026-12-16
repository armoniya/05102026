# İcra dosyası ↔ arabuluculuk ↔ itirazın iptali davası bağı (plan, 15.12.2026 — onay bekliyor)

Kullanıcı isteği (15.12.2026): "Bir dosyada borca itiraz edilmiş ve arabuluculuğa başvurmuşum. Ya da itirazın iptali
davası açılmış. Bu iki dosyayı bağlamam mümkün mü?" Bugün değil: `dosya_bag` yalnız icra ↔ icra (talimat, diğer haciz,
rehin, iflas) ve yalnız otomatik; elle bağ yok.

## Hedef

İtiraz edilen takip dosyası, onun için yapılan arabuluculuk başvurusu ve açılan dava (itirazın iptali; ileride menfi
tespit / istirdat da aynı yapıyla) tek zincir olarak görünür; iki pencerede de karşı dosyaya tek tıkla gidilir.
**UYAP'a hiç istek gitmez**: yalnız büro veritabanındaki dosyalar bağlanır.

## Var olan altyapı (yeniden kullanılır)

- `dosya_bag` (şema 0023): `ana_dosya_id`, `bagli_dosya_id`, `tur` (serbest metin), `eslesme`, `durum`
  (otomatik / bekliyor / onaylandi / reddedildi), onaylayan ve zaman. Reddedilen bağ yeniden önerilmez.
- `dosya_taraf.itiraz_edildi_mi`, `itiraz_tarihi` (UYAP'tan ya da elle: `icra_api` POST `itiraz`).
- `dosya_taraf.bizim_vekil` dava ve arabuluculuk dosyalarında da işaretli; `taraf` kimlik / `ad_anahtari`.
- Dava dosyaları `dosya.yargi_turu` 1 (hukuk), arabuluculuk 25.

## Yapılacaklar

1. **Yeni bağ türleri** (`icra_bag`, şema değişikliği yok ya da yalnız bir CHECK / dizin):
   - `arabuluculuk`: ana = icra dosyası, bağlı = arabuluculuk dosyası;
   - `itirazin_iptali`: ana = icra dosyası, bağlı = hukuk dava dosyası.
   Mevcut icra ↔ icra hesabı (`baglari_hesapla`) bu türlere dokunmaz; ayrı fonksiyon.
2. **Öneri (otomatik bulma)**: icra dosyasında en az bir borçlu itiraz etmiş (`itiraz_edildi_mi`) ve alacaklı
   müvekkilimiz, arabuluculuk / dava dosyasında da müvekkilimiz (başvurucu / davacı tarafta) ve itiraz eden borçlu
   orada karşı taraf. Kimlikle eşleşirse `otomatik`, yalnız adla `bekliyor` (onayınızla geçerli). Arabuluculuk ya da
   dava açılış tarihi itiraz tarihinden önceyse önerilmez.
   Dava dosyası türü bilinmiyorsa (UYAP dava türünü her zaman vermez) "itirazın iptali" yerine genel "dava" adıyla
   önerilir; kullanıcı türü bağ satırında değiştirebilir.
3. **Elle bağlama**: icra penceresinde "Dava / arabuluculuk bağla…" düğmesi → büroda dosya numarası / taraf adıyla
   arama (yalnız dava ve arabuluculuk dosyaları) → tür seç → bağla. Elle bağ `onaylandi` olarak yazılır. Bağı
   kaldırma: "Bağı kaldır" (`reddedildi`; yeniden önerilmez). Aynı düğme dava penceresinde ters yönde.
4. **Görünüm**:
   - İcra penceresi → Dosya Bağları: yeni "Dava / arabuluculuk" grubu; satırda dosya, tür, durum, açılış tarihi,
     "Aç" düğmesi.
   - Dava Takip listesinde ve duruşma satırında küçük "İcra 2026/1234" etiketi (tıklayınca icra penceresi).
   - Dava penceresi (Aşama 2) künyesinde bağlı icra dosyası.
5. **İş Listesi / rapor (ikinci adım, ayrı onay)**: itirazdan sonra bağlı arabuluculuk ya da dava yoksa
   "itirazın iptali için süre" hatırlatması; arabuluculuk sona erdiyse dava açma hatırlatması. Süre kuralları
   (başlangıç, arabuluculukta geçen sürenin etkisi) kullanıcıyla netleştirilmeden kod yazılmaz.

## Sorulacaklar (kodlamadan önce)

- Menfi tespit / istirdat ve borçlunun açtığı davalar (biz davalıyken) da bağlansın mı, yoksa yalnız itirazın iptali mi?
- Bir icra dosyasına birden çok dava / arabuluculuk bağlanabilsin mi (ör. birden çok borçlu)? Öneri: evet.
- 5. adımdaki süre kuralları.

## Test

- `icra_bag` birim testleri: öneri koşulları (itirazsız dosya önerilmez, tarih sırası, kimlik / ad, reddedilen geri
  gelmez), elle bağ ve kaldırma.
- Veritabanı senaryosu `uctan_uca` içinde; arayüz 1366×768 önizleme; `arayuz_denetim.py`.

## Tahmini iş

1–4: bir oturum (sunucu + iki pencere). 5: kurallar netleşince ayrı.
