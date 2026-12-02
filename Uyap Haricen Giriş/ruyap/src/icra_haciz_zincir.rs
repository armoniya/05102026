//! Haciz zinciri (29.11.2026; plan `Desktop\süreçler\haciz talebi takibi.md`, 2. aşama): bir dosyanın evrak listesi ve
//! tebligat kayıtlarından, talep kalemi başına adımları kurar:
//!
//!   talep → karar (tensip) → yazı / işlem evrakı → tebligat çıkışı → tebliğ / iade → cevap
//!
//! Saf modül: veritabanı ve UYAP yok; belge indirmez. Girdi zaten okunan iki şeydir: evrak listesi satırları
//! ([`icra_haciz_evrak::Evrak`]) ve tebligat kayıtları (`tebligat_barkod`; evrak listesindeki "Kapalı Tebligat" satırları).
//!
//! Türe göre zincir (kullanıcı, 29.11.2026):
//!   • Banka: kabul → "İcra Daireleri Haciz Tebliğ Yazısı" → banka başına tebligat → 89/1 cevabı (tebligata barkodla bağlı).
//!   • Maaş: kabul → "Haciz Karar Yazısı" (bazen genel yazı) → işverene tebligat → cevap. Kamu çalışanında yazı KEP ile
//!     gider: tebligat beklenmez (kamu çalışanı = "kamu çalışan" sorgu sonucu olumlu borçlu).
//!   • Posta çeki: kabul → PTT'ye "İcra Dairesi Genel Yazı"; sistem üzerinden gider, tebligat yoktur.
//!   • Araç, alacak, SGK: işlem evrakı. Taşınmaz: şerh yazısı → tapu cevabı.
//!
//! Bağlama kuralları (gerçek sıralardan; ayrıntı ilgili işlevlerde):
//!   • Yazı / işlem evrakı, kendisinden önce (en çok [`Esikler::bag_gun`] gün) kabul edilmiş aynı kalemli taleplerden
//!     önce HENÜZ YAZISI OLMAYAN EN ESKİSİNE bağlanır; hepsinin yazısı varsa en yenisine. (Gerçek veri: bir dosyada aynı
//!     gün yedi taşınmaz talebi kabul edilip sekiz yazı yazılmıştı; "en yeni talep" kuralı hepsini tek talebe bağlıyor,
//!     altısı "işlem bekleniyor" görünüyordu.) Kabul edilmiş talep yoksa "talepsiz" zincir açılır (dairenin kendi işlemi
//!     ya da eski tür talep): haciz nasıl istenmiş olursa olsun görünür.
//!   • "İcra Daireleri Haciz Tebliğ Yazısı" bankaya da posta çekine de yazılır: yazısı olmayan banka kalemi varsa ona,
//!     yoksa posta çeki kalemine gider.
//!   • Barkodsuz cevap (tapu, işveren) da aynı sırayla: önce cevabı eksik en eski zincire.
//!   • Tür adından tanınmayan yazı (posta çeki; bazı maaş yazıları): kabulden sonraki ilk "İcra Dairesi Genel Yazı"
//!     ADAY olur (`Yazi::aday`); metni okununca kesinleşir.
//!   • Tebligat, kendisinden önceki en yeni yazının zincirine; cevap, barkodu aynı olan tebligata bağlanır.
//!
//! Eşikler ([`Esikler`]) kullanıcı onaylıdır (28–29.11.2026): karar 3 iş günü, işlem / yazı 5 iş günü, tebligat çıkışı
//! bankada 3 iş günü ve maaşta 7 gün, cevap 10 gün.

use std::collections::{HashMap, HashSet};

use chrono::{NaiveDate, NaiveDateTime};

use crate::icra_durum::{ilk_is_gunu_sonrasi, mazbata_sonucu, MazbataSonucu, Tatiller};
use crate::banka_cevabi::BankaCevabi;
use crate::icra_haciz_belge::{AlacakHaczi, HacizYazisi, KalemCumlesi, Mahrumiyet, Muzekkere, SerhYazisi, SgkHaczi, TalepIcerigi, TapuCevabi, TensipIcerigi};
use crate::icra_haciz_evrak::{siniflandir, talepleri_esle, Evrak, Sinif};
use crate::icra_tebligat::{tr_kucuk, tur_anahtar};

/// Tebligatın sonucu (gün biliniyorsa içinde).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TebligSonucu {
    /// Çıktı; henüz tebliğ / iade bilgisi yok.
    Yolda,
    Edildi(Option<NaiveDate>),
    Iade(Option<NaiveDate>),
}

/// Tebligat kaydının sonucunu sınıflar. E-tebligat "E-Tebligat: …" durumuyla, fiziki tebligat PTT durumundaki
/// "teslim edildi" / "iade" ile; UYAP'ın evrak açıklamasına yazdığı mazbata sonucu ikisinin de önündedir.
pub fn teblig_sonucu(e_tebligat: bool, ptt_durumu: &str, son_islem: Option<NaiveDate>, evrak_aciklama: &str) -> TebligSonucu {
    match mazbata_sonucu(evrak_aciklama) {
        MazbataSonucu::Edilemedi => return TebligSonucu::Iade(son_islem),
        MazbataSonucu::Edildi => return TebligSonucu::Edildi(son_islem),
        MazbataSonucu::Yok => {}
    }
    let d = tr_kucuk(ptt_durumu);
    if e_tebligat {
        return if d.starts_with("e-tebligat") { TebligSonucu::Edildi(son_islem) } else { TebligSonucu::Yolda };
    }
    if d.contains("teslim edildi") {
        TebligSonucu::Edildi(son_islem)
    } else if d.contains("iade") {
        TebligSonucu::Iade(son_islem)
    } else {
        TebligSonucu::Yolda
    }
}

/// Bir tebligat kaydı (zincir için gereken alanlar).
#[derive(Debug, Clone)]
pub struct Tebligat {
    /// Evrak listesindeki "Kapalı Tebligat" satırının numarası.
    pub evrak_no: i32,
    /// Tebligatın çıkış günü.
    pub gun: Option<NaiveDate>,
    /// `icra_tebligat::tebligat_grubu(tebligat_turu)`: "Banka", "Maaş", …
    pub grup: String,
    pub muhatap: String,
    pub barkod: String,
    pub sonuc: TebligSonucu,
}

/// Okunmuş belgelerin içeriği (evrak numarasına göre; `icra_haciz_belge` çözümleyicilerinin çıktısı). Boş olabilir:
/// zincir yalnız listeden de kurulur; içerik varsa daha kesin olur:
///   • tensip: kalemin KENDİ kararı ve ret gerekçesi (kısmen kabul çözülür); eki talebi göstermeyen tensip, talebe talep
///     günü ve kalemle bağlanır,
///   • talep: kalemin konusu (plaka, parsel, bankalar, işveren), maaşta kamu / özel, bankada beklenen muhatap sayısı,
///   • haciz yazısı: muhataplar (talep okunmadıysa beklenen muhatap sayısı buradan),
///   • mahrumiyet evrakı: araçta haciz uygulandı mı, sonradan kaldırıldı mı (ekleme ile kaldırma aynı evrak türüdür;
///     yalnız metinden ayrılır) ve plakalar,
///   • tapu cevabı: şerh işlendi mi,
///   • şerh yazısı: parseller (yazı, parseli aynı olan talebe bağlanır; talepsiz zincirde konu buradan),
///   • müzekkere (haciz karar yazısı, genel yazı): konusu ve muhatabı (tür adından tanınmayan genel yazı kesinleşir ya da
///     adaylıktan düşer; talebi okunmamış maaş zincirinde işveren buradan),
///   • alacak haczi evrakı ve SGK haciz raporu: haczedilen dosya / kayıt, haciz günü,
///   • banka cevabı: hesap var / yok (tebligata bağlı cevabın sonucu).
#[derive(Debug, Clone, Default)]
pub struct Belgeler {
    pub talepler: HashMap<i32, TalepIcerigi>,
    pub tensipler: HashMap<i32, TensipIcerigi>,
    pub yazilar: HashMap<i32, HacizYazisi>,
    pub mahrumiyetler: HashMap<i32, Mahrumiyet>,
    pub tapu_cevaplari: HashMap<i32, TapuCevabi>,
    pub serh_yazilari: HashMap<i32, SerhYazisi>,
    pub muzekkereler: HashMap<i32, Muzekkere>,
    pub alacak_hacizleri: HashMap<i32, AlacakHaczi>,
    pub sgk_hacizleri: HashMap<i32, SgkHaczi>,
    pub banka_cevaplari: HashMap<i32, BankaCevabi>,
}

/// Süre eşikleri. Varsayılanlar kullanıcı onaylıdır; ileride Ayarlar'dan değişecek.
#[derive(Debug, Clone, Copy)]
pub struct Esikler {
    /// Talepten bu kadar iş günü sonra tensip yoksa "karar gecikti".
    pub karar_is_gunu: i64,
    /// Kabulden bu kadar iş günü sonra yazı / işlem evrakı yoksa "işlem gecikti".
    pub islem_is_gunu: i64,
    /// Banka yazısından bu kadar iş günü sonra tebligat yoksa "tebligat çıkmadı".
    pub tebligat_banka_is_gunu: i64,
    /// Maaş yazısından bu kadar gün sonra tebligat yoksa "tebligat çıkmadı".
    pub tebligat_maas_gun: i64,
    /// Tebliğden (kamu işverende ve tapuda yazıdan) bu kadar gün sonra cevap yoksa "cevap gecikti".
    pub cevap_gun: i64,
    /// Kabulden sonra tür adından tanınmayan yazının (genel yazı) aranacağı gün sayısı.
    pub yazi_arama_gun: i64,
    /// Yazının talebe, tebligatın yazıya bağlanabileceği en uzun aralık.
    pub bag_gun: i64,
}

impl Default for Esikler {
    fn default() -> Self {
        Esikler { karar_is_gunu: 3, islem_is_gunu: 5, tebligat_banka_is_gunu: 3, tebligat_maas_gun: 7, cevap_gun: 10, yazi_arama_gun: 15, bag_gun: 30 }
    }
}

/// Yazı / işlem evrakı.
#[derive(Debug, Clone, PartialEq)]
pub struct Yazi {
    pub evrak_no: i32,
    pub tarih: Option<NaiveDateTime>,
    pub tur: String,
    /// `Sinif::Islem::adim`: islem | ekleme_kaldirma | kaldirma | kaldirma_cevap.
    pub adim: &'static str,
    /// Tür adından tanınmadı; kabulden sonraki ilk genel yazı olduğu için aday (metni okununca kesinleşir).
    pub aday: bool,
}

/// Zincire bağlanan tebligat (muhatap başına bir satır) ve varsa cevabı.
#[derive(Debug, Clone, PartialEq)]
pub struct TebligatBagi {
    pub evrak_no: i32,
    pub gun: Option<NaiveDate>,
    pub muhatap: String,
    pub barkod: String,
    pub sonuc: TebligSonucu,
    pub cevap_no: Option<i32>,
    pub cevap_tarihi: Option<NaiveDateTime>,
    /// Banka cevabı okunduysa sonucu: var | yok | belirsiz.
    pub cevap_sonucu: Option<&'static str>,
    /// Banka cevabında bildirilen bakiyelerin toplamı (kuruş).
    pub cevap_tutari: Option<i64>,
}

/// Tebligata bağlanamayan cevap (barkodu yok / eşleşmedi; maaş ve tapu cevapları).
#[derive(Debug, Clone, PartialEq)]
pub struct Cevap {
    pub evrak_no: i32,
    pub tarih: Option<NaiveDateTime>,
    /// Cevap okunduysa sonucu. Banka: var | yok | belirsiz. Tapu: yapildi | yapilamadi.
    pub sonuc: Option<&'static str>,
}

/// Zincirin bulunduğu aşama.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Durum {
    /// Eski tür talep: yalnız "talep var" (kullanıcı kararı 1); izlenmez.
    TalepVar,
    KararBekleniyor,
    Reddedildi,
    /// Kabul var; yazı / işlem evrakı yok.
    IslemBekleniyor,
    /// Yazı var; tebligat çıkmamış (banka, maaş).
    TebligatBekleniyor,
    /// Tebligat çıktı; tebliğ sonucu yok.
    TebligBekleniyor,
    /// En az bir muhataba tebligat iade döndü.
    TebligatIade,
    CevapBekleniyor,
    /// Yazı sistem üzerinden gitti (posta çeki): tebligat yok, cevabın türü henüz bilinmiyor.
    YaziGonderildi,
    /// İşlem evrakı var; içeriği okunmadığı için sonucu bilinmiyor (araçta ekleme ile kaldırma aynı evrak türüdür).
    IslemYapildi,
    /// Son evrak kaldırma / silme.
    Kaldirildi,
    /// Tapu cevabı olumsuz: şerh işlenemedi.
    Islenemedi,
    /// Haciz kalemin yalnız bir bölümüne uygulandı (belgeler okundu): istenen plakalardan / parsellerden bazısının işlem
    /// evrakı ya da olumlu cevabı yok; ya da tapu cevaplarından biri olumlu, biri olumsuz.
    Kismen,
    /// Cevap geldi / haciz uygulandı (araçta mahrumiyet evrakı okundu: eklenmiş ve kaldırılmamış; alacak ve SGK'da
    /// ekleme evrakı var: türün adı açık olduğu için okunması gerekmez).
    Tamam,
}

impl Durum {
    pub fn kod(self) -> &'static str {
        match self {
            Durum::TalepVar => "talep_var",
            Durum::KararBekleniyor => "karar_bekleniyor",
            Durum::Reddedildi => "reddedildi",
            Durum::IslemBekleniyor => "islem_bekleniyor",
            Durum::TebligatBekleniyor => "tebligat_bekleniyor",
            Durum::TebligBekleniyor => "teblig_bekleniyor",
            Durum::TebligatIade => "tebligat_iade",
            Durum::CevapBekleniyor => "cevap_bekleniyor",
            Durum::YaziGonderildi => "yazi_gonderildi",
            Durum::IslemYapildi => "islem_yapildi",
            Durum::Kaldirildi => "kaldirildi",
            Durum::Islenemedi => "islenemedi",
            Durum::Kismen => "kismen",
            Durum::Tamam => "tamam",
        }
    }
}

/// Beklenen şey ve süresi ("Bekleyen süreler").
#[derive(Debug, Clone, PartialEq)]
pub struct Bekleme {
    /// karar | islem | tebligat | cevap.
    pub ne: &'static str,
    /// Sürenin başladığı gün (talep, karar, yazı ya da tebliğ günü).
    pub baslangic: NaiveDate,
    pub son_gun: NaiveDate,
    /// Süre kesin mi. Kısmen kabulde ve kararı okunamayan tensipte kalemin kabul edildiği belli değildir: son gün
    /// gösterilir ama gecikme sayılmaz.
    pub kesin: bool,
    /// `bugun` son günü geçti ve süre kesin (iş açılacak olay). Kayıtta tutulmaz; okurken `son_gun` ile hesaplanır.
    pub gecikti: bool,
}

/// Bir talep kalemi (ya da talebe bağlanamayan işlem) ve adımları.
#[derive(Debug, Clone, PartialEq)]
pub struct Zincir {
    /// portal | eski | talepsiz.
    pub kaynak: &'static str,
    pub talep_no: Option<i32>,
    pub talep_tarihi: Option<NaiveDateTime>,
    /// `icra_haciz_evrak::KALEMLER` kodu; ayrıca "diger" ve eski tür genel talepte "genel".
    pub kalem: &'static str,
    pub tensip_no: Option<i32>,
    /// Talebin kararı: kabul | ret | kismen | resen | belirsiz. Kısmen kabulde kalemin kendi kararı tensip okununca belli olur.
    pub karar: Option<&'static str>,
    pub karar_tarihi: Option<NaiveDateTime>,
    pub yazilar: Vec<Yazi>,
    pub tebligatlar: Vec<TebligatBagi>,
    pub cevaplar: Vec<Cevap>,
    /// Maaş, kamu çalışanı: yazı KEP ile gider, tebligat beklenmez.
    pub kep: bool,
    /// Ret (ya da kısmen ret) gerekçesi; tensip okunduysa.
    pub gerekce: String,
    /// Kalemin konusu (talep ya da tensip okunduysa): plaka, "il / ilçe / mahalle / parsel", banka adları, işveren.
    pub konular: Vec<String>,
    /// Banka: tebligat çıkması beklenen muhatap sayısı (talepteki banka sayısı; talep okunmadıysa okunan yazılardaki).
    pub muhatap_beklenen: Option<usize>,
    /// İşlem evrakının içeriğinden: araçta `uygulandi` | `kismen` | `kaldirildi` (bütün mahrumiyet evrakları okunduysa;
    /// plaka başına son işlem; istenen plakalardan biri eksikse kısmen), taşınmazda `yapildi` | `kismen` | `yapilamadi`
    /// (tapu cevabı okunduysa), alacak ve SGK'da `uygulandi` (evrak
    /// okundu ve "eklenmiştir" diyor), bankada `hesap_var` (okunan cevaplardan biri hesap bildiriyor) | `hesap_yok`
    /// (bütün tebligatların cevabı okundu, hepsi olumsuz). Okunmadıysa `None`.
    pub islem_sonucu: Option<&'static str>,
    /// Haczin konduğu gün (satış isteme süresi için): araçta mahrumiyetin eklendiği, taşınmazda tapunun işlediği gün
    /// (belge okunduysa); alacak ve SGK'da işlem evrakının günü.
    pub haciz_gunu: Option<NaiveDate>,
    pub durum: Durum,
    pub bekleme: Option<Bekleme>,
}

impl Zincir {
    fn yeni(kaynak: &'static str, talep_no: Option<i32>, talep_tarihi: Option<NaiveDateTime>, kalem: &'static str) -> Self {
        Zincir {
            kaynak, talep_no, talep_tarihi, kalem, tensip_no: None, karar: None, karar_tarihi: None,
            yazilar: Vec::new(), tebligatlar: Vec::new(), cevaplar: Vec::new(), kep: false, gerekce: String::new(), konular: Vec::new(),
            muhatap_beklenen: None, islem_sonucu: None, haciz_gunu: None, durum: Durum::TalepVar, bekleme: None,
        }
    }

    /// Kaldırma dışındaki yazı / işlem evrakları.
    pub fn islemler(&self) -> impl Iterator<Item = &Yazi> {
        self.yazilar.iter().filter(|y| !y.adim.starts_with("kaldirma"))
    }

    /// Zincirin ilk günü (sıralama ve talepsiz zincirin kimliği için).
    pub fn ilk_gun(&self) -> Option<NaiveDate> {
        gun(self.talep_tarihi)
            .into_iter()
            .chain(self.yazilar.iter().filter_map(|y| gun(y.tarih)))
            .chain(self.tebligatlar.iter().filter_map(|t| t.gun))
            .chain(self.cevaplar.iter().filter_map(|c| gun(c.tarih)))
            .min()
    }

    /// Cevabı gelen tebligat sayısı.
    pub fn cevapli(&self) -> usize {
        self.tebligatlar.iter().filter(|t| t.cevap_no.is_some()).count()
    }
}

fn gun(t: Option<NaiveDateTime>) -> Option<NaiveDate> {
    t.map(|x| x.date())
}

/// Karar, zincirin ilerlemesine izin veriyor mu (ret dışındaki her karar).
fn kabul_mu(karar: Option<&'static str>) -> bool {
    matches!(karar, Some("kabul" | "kismen" | "resen" | "belirsiz"))
}

/// `g`den sonraki `n`. iş günü.
pub fn is_gunu_ekle(g: NaiveDate, n: i64, tatiller: &Tatiller) -> NaiveDate {
    (0..n.max(0)).fold(g, |t, _| ilk_is_gunu_sonrasi(t, tatiller))
}

/// "İcra Daireleri Haciz Tebliğ Yazısı": bankaya da posta çekine de yazılır.
fn haciz_teblig_yazisi_mi(tur: &str) -> bool {
    tur_anahtar(tur) == "icra daireleri haciz teblig yazisi"
}

fn genel_yazi_mi(tur: &str) -> bool {
    tur_anahtar(tur) == "icra dairesi genel yazi"
}

/// Kalemi `adaylar` içinde olan, `g`den önce (en çok `bag` gün) kabul edilmiş en yeni portal zinciri. Eşitlikte
/// `adaylar`daki sıra önceliktir (ilk yazılan kazanır).
fn kabul_edilmis(z: &[Zincir], adaylar: &[&'static str], g: NaiveDate, bag: i64, haric: &HashSet<usize>) -> Option<usize> {
    z.iter()
        .enumerate()
        .filter(|(i, x)| x.kaynak == "portal" && kabul_mu(x.karar) && !haric.contains(i))
        .filter_map(|(i, x)| {
            let oncelik = adaylar.iter().position(|k| *k == x.kalem)?;
            let k = gun(x.karar_tarihi)?;
            (k <= g && (g - k).num_days() <= bag).then_some(((k, x.talep_no, adaylar.len() - oncelik), i))
        })
        .max_by_key(|(anahtar, _)| *anahtar)
        .map(|(_, i)| i)
}

/// Yazı / işlem evrakının bağlanacağı zincir: `g`den önce (en çok `bag` gün) kabul edilmiş, kalemi `adaylar` içinde olan
/// portal zincirlerinden önce henüz yazısı olmayanlar (kalem önceliği, sonra en eski karar); hepsinin yazısı varsa en
/// yenisi ([`kabul_edilmis`]). `haric`: bağlanılmayacak zincirler (içeriği okunmuş evrakın konusu tutmayanlar).
fn yazi_hedefi(z: &[Zincir], adaylar: &[&'static str], g: NaiveDate, bag: i64, haric: &HashSet<usize>) -> Option<usize> {
    z.iter()
        .enumerate()
        .filter(|(i, x)| x.kaynak == "portal" && kabul_mu(x.karar) && x.islemler().next().is_none() && !haric.contains(i))
        .filter_map(|(i, x)| {
            let oncelik = adaylar.iter().position(|k| *k == x.kalem)?;
            let k = gun(x.karar_tarihi)?;
            (k <= g && (g - k).num_days() <= bag).then_some(((oncelik, k, x.talep_no), i))
        })
        .min_by_key(|(anahtar, _)| *anahtar)
        .map(|(_, i)| i)
        .or_else(|| kabul_edilmis(z, adaylar, g, bag, haric))
}

/// Barkodsuz cevabın (tapu cevabı, işveren cevabı, barkodu eşleşmeyen banka cevabı) bağlanacağı zincir: `kalem`in,
/// `g`den önce yazısı ya da tebligatı olan zincirlerinden önce cevabı eksik en eskisi (cevap sayısı yazı sayısından az);
/// hepsi cevaplıysa en yenisi.
fn cevap_hedefi(z: &[Zincir], kalem: &'static str, g: NaiveDate) -> Option<usize> {
    let adaylar: Vec<(NaiveDate, usize, bool)> = z
        .iter()
        .enumerate()
        .filter(|(_, x)| x.kalem == kalem)
        .filter_map(|(i, x)| {
            let d = x.islemler().filter_map(|y| gun(y.tarih)).chain(x.tebligatlar.iter().filter_map(|t| t.gun)).filter(|d| *d <= g).max()?;
            Some((d, i, x.cevaplar.len() < x.islemler().count().max(1)))
        })
        .collect();
    adaylar.iter().filter(|a| a.2).min_by_key(|a| (a.0, a.1)).or_else(|| adaylar.iter().max_by_key(|a| (a.0, a.1))).map(|a| a.1)
}

/// `kalem`in, `g`den önce (en çok `bag` gün) yazısı olan en yeni zinciri.
fn yazili(z: &[Zincir], kalem: &'static str, g: NaiveDate, bag: i64) -> Option<usize> {
    z.iter()
        .enumerate()
        .filter(|(_, x)| x.kalem == kalem)
        .filter_map(|(i, x)| {
            let d = x.islemler().filter_map(|y| gun(y.tarih)).filter(|d| *d <= g && (g - *d).num_days() <= bag).max()?;
            Some(((d, i), i))
        })
        .max_by_key(|(anahtar, _)| *anahtar)
        .map(|(_, i)| i)
}

/// Aynı kalemin o günkü talepsiz zinciri; yoksa açılır.
fn talepsiz(z: &mut Vec<Zincir>, kalem: &'static str, g: NaiveDate) -> usize {
    if let Some(i) = z.iter().position(|x| x.kaynak == "talepsiz" && x.kalem == kalem && x.ilk_gun() == Some(g)) {
        return i;
    }
    z.push(Zincir::yeni("talepsiz", None, None, kalem));
    z.len() - 1
}

/// Zincirin kaleminin cümleleri (okunmuş belgeden): önce talepten, yoksa tensipten.
fn kalem_cumleleri<'a>(x: &Zincir, belgeler: &'a Belgeler) -> Vec<&'a KalemCumlesi> {
    x.talep_no
        .and_then(|n| belgeler.talepler.get(&n))
        .map(|t| t.kalemler.iter().filter(|k| k.kalem == x.kalem).collect::<Vec<_>>())
        .filter(|v| !v.is_empty())
        .or_else(|| x.tensip_no.and_then(|n| belgeler.tensipler.get(&n)).map(|t| t.kararlar.iter().map(|k| &k.kalem).filter(|k| k.kalem == x.kalem).collect()))
        .unwrap_or_default()
}

/// Kalemin İSTENEN cümleleri: tensip okunduysa yalnız kabul edilenler (kısmen kabulde reddedilen plaka / parsel
/// beklenmez); okunmadıysa `cumleler`in hepsi.
fn istenen_cumleler<'a>(x: &Zincir, belgeler: &'a Belgeler, cumleler: &[&'a KalemCumlesi]) -> Vec<&'a KalemCumlesi> {
    match x.tensip_no.and_then(|n| belgeler.tensipler.get(&n)).filter(|t| t.kararlar.iter().any(|k| k.kalem.kalem == x.kalem)) {
        Some(t) => t.kararlar.iter().filter(|k| k.kalem.kalem == x.kalem && k.karar == "kabul").map(|k| &k.kalem).collect(),
        None => cumleler.to_vec(),
    }
}

/// Zincirin bilinen parselleri (karşılaştırma anahtarları): talep / tensip cümlelerinden ve okunmuş şerh yazılarından.
fn zincir_parselleri(x: &Zincir, belgeler: &Belgeler) -> Vec<String> {
    kalem_cumleleri(x, belgeler)
        .iter()
        .filter_map(|k| k.tasinmaz_anahtari())
        .chain(x.yazilar.iter().filter_map(|y| belgeler.serh_yazilari.get(&y.evrak_no)).flat_map(|s| s.parseller.iter().map(|p| p.anahtar())))
        .collect()
}

/// Dosyanın haciz zincirlerini kurar. `kamu_calisani`: dosyada "kamu çalışan" sorgusu olumlu borçlu var (maaşta
/// tebligat beklenmez). Çok borçlulu dosyada hangi borçlunun maaşı olduğu listeden bilinmez; talep / yazı okununca
/// kesinleşir. Döner: zincirler, ilk günlerine göre sıralı.
///
/// `ek_bilinmeyen`: ek adları kaydedilmemiş tensip zabıtlarının evrak numaraları (şema 0032'den önce okunan listeler).
/// Böyle bir tensip talebe kalemle bağlanamaz; talepten sonra geliyorsa talebin kararı "belirsiz" sayılır: "karar
/// gecikti" denmez, zincir ilerler; liste yeniden okununca gerçek karar yazılır.
pub fn zincir_kur(
    evraklar: &[Evrak],
    tebligatlar: &[Tebligat],
    ek_bilinmeyen: &HashSet<i32>,
    belgeler: &Belgeler,
    kamu_calisani: bool,
    bugun: NaiveDate,
    tatiller: &Tatiller,
    esik: &Esikler,
) -> Vec<Zincir> {
    let mut z: Vec<Zincir> = Vec::new();
    // 1) Portal talepleri: kalem başına bir zincir; karar talebin kararıdır.
    let (talepler, _) = talepleri_esle(evraklar);
    for t in &talepler {
        let kalemler: Vec<&'static str> = if t.kalemler.is_empty() { vec!["diger"] } else { t.kalemler.clone() };
        for k in kalemler {
            let mut x = Zincir::yeni("portal", Some(t.talep_no), t.talep_tarihi, k);
            (x.tensip_no, x.karar, x.karar_tarihi) = (t.tensip_no, t.karar, t.karar_tarihi);
            z.push(x);
        }
    }
    let mut sirali: Vec<&Evrak> = evraklar.iter().filter(|e| e.tarih.is_some()).collect();
    sirali.sort_by_key(|e| (e.tarih, e.no));
    // Okunmuş tensipler. (a) Zaten bağlı zincirde kalemin kendi kararı ve gerekçesi yazılır. (b) Hiçbir talebe
    // bağlanmamış tensip, talep günü tutan ve kalemi tensipte geçen EN ESKİ kararsız talebe bağlanır (yalnız o talebe).
    for e in sirali.iter().filter(|e| belgeler.tensipler.contains_key(&e.no)) {
        let icerik = &belgeler.tensipler[&e.no];
        let bagli_var = z.iter().any(|x| x.tensip_no == Some(e.no));
        let hedef_talep = if bagli_var {
            None
        } else {
            z.iter()
                .filter(|x| x.kaynak == "portal" && x.tensip_no.is_none() && icerik.talep_gunu.is_some() && gun(x.talep_tarihi) == icerik.talep_gunu)
                .filter(|x| gun(e.tarih).zip(gun(x.talep_tarihi)).is_some_and(|(k, t)| k >= t) && icerik.kalem_karari(x.kalem).is_some())
                .map(|x| x.talep_no)
                .min()
        };
        for x in z.iter_mut().filter(|x| x.kaynak == "portal") {
            if x.tensip_no != Some(e.no) && (hedef_talep.is_none() || Some(x.talep_no) != hedef_talep || x.tensip_no.is_some()) {
                continue;
            }
            if let Some((karar, gerekce)) = icerik.kalem_karari(x.kalem) {
                (x.tensip_no, x.karar, x.karar_tarihi, x.gerekce) = (Some(e.no), Some(karar), e.tarih, gerekce);
            }
        }
    }
    // Kararı bulunamayan talep: sonrasında eki bilinmeyen bir tensip varsa karar "belirsiz".
    if !ek_bilinmeyen.is_empty() {
        for x in z.iter_mut().filter(|x| x.karar.is_none()) {
            let Some(t) = gun(x.talep_tarihi) else { continue };
            let tensip = sirali.iter().find(|e| {
                ek_bilinmeyen.contains(&e.no) && tur_anahtar(&e.tur) == "tensip zapti" && gun(e.tarih).is_some_and(|g| g >= t && (g - t).num_days() <= esik.bag_gun)
            });
            if let Some(e) = tensip {
                (x.karar, x.karar_tarihi) = (Some("belirsiz"), e.tarih);
            }
        }
    }
    let mut kullanilan: HashSet<i32> = HashSet::new();
    let mut cevap_satirlari: Vec<(&Evrak, &'static str, Option<String>)> = Vec::new();
    // 2) Eski tür talepler, yazılar ve işlem evrakları.
    for e in &sirali {
        let Some(g) = gun(e.tarih) else { continue };
        match siniflandir(&e.tur, &e.aciklama, &e.ekler) {
            Some(Sinif::EskiTalep { kalem }) => z.push(Zincir::yeni("eski", Some(e.no), e.tarih, kalem.unwrap_or("genel"))),
            Some(Sinif::Islem { kalem, adim: "cevap", barkod }) => cevap_satirlari.push((e, kalem, barkod)),
            Some(Sinif::Islem { kalem, adim, .. }) => {
                // Araçta mahrumiyet evrakı okunduysa PLAKASINA göre bağlanır (sıra kuralı yanlış talebe bağlayabiliyordu:
                // iki araç talebinden yalnız ikincisine mahrumiyet konunca evrak ilkine gidiyor, o "uygulandı" görünüyordu).
                //   • ekleme: plakası, talebi (ya da tensibi) okunmuş kabul edilmiş bir araç zincirinin plakasıyla aynıysa
                //     o zincire; plakası bilinen ama TUTMAYAN zincire bağlanmaz (aşağıda `haric`);
                //   • kaldırma: aynı plakayı EKLEYEN evrakın zincirine; süre sınırı yoktur (gerçek örnek: 06.01'de eklenen
                //     mahrumiyet 17.09'da kaldırılmıştı). Ekleyeni bulunamayan kaldırma ilgisiz bir talebe bağlanmaz.
                let mahrumiyet = belgeler.mahrumiyetler.get(&e.no).filter(|_| kalem == "arac");
                let eklemeden = mahrumiyet.filter(|m| m.islem == "ekleme" && !m.plakalar.is_empty()).and_then(|m| {
                    z.iter()
                        .enumerate()
                        .filter(|(_, x)| x.kaynak == "portal" && x.kalem == "arac" && kabul_mu(x.karar) && gun(x.karar_tarihi).is_none_or(|k| k <= g))
                        .filter(|(_, x)| kalem_cumleleri(x, belgeler).iter().any(|k| m.plakalar.contains(&k.plaka)))
                        .max_by_key(|(_, x)| (x.karar_tarihi, x.talep_no))
                        .map(|(i, _)| i)
                });
                // Plakası bilinen (talebi okunmuş) ve bu evrakın plakalarından hiçbirini istememiş araç zincirleri.
                let haric: HashSet<usize> = match mahrumiyet.filter(|m| !m.plakalar.is_empty()) {
                    Some(m) => z
                        .iter()
                        .enumerate()
                        .filter(|(_, x)| x.kalem == "arac")
                        .filter(|(_, x)| {
                            let plakalar: Vec<&str> = kalem_cumleleri(x, belgeler).iter().map(|k| k.plaka.as_str()).filter(|p| !p.is_empty()).collect();
                            !plakalar.is_empty() && !plakalar.iter().any(|p| m.plakalar.iter().any(|q| q.as_str() == *p))
                        })
                        .map(|(i, _)| i)
                        .collect(),
                    None => HashSet::new(),
                };
                let plakadan = mahrumiyet.filter(|m| m.islem == "kaldirma").and_then(|m| {
                    z.iter()
                        .enumerate()
                        .filter(|(_, x)| x.kalem == "arac")
                        .filter_map(|(i, x)| {
                            let d = x
                                .yazilar
                                .iter()
                                .filter(|y| belgeler.mahrumiyetler.get(&y.evrak_no).is_some_and(|o| o.islem == "ekleme" && o.plakalar.iter().any(|p| m.plakalar.contains(p))))
                                .filter_map(|y| gun(y.tarih))
                                .filter(|d| *d <= g)
                                .max()?;
                            Some(((d, i), i))
                        })
                        .max_by_key(|(anahtar, _)| *anahtar)
                        .map(|(_, i)| i)
                });
                // Taşınmazda şerh yazısı (okunduysa): parseli, talebi ya da tensibi okunmuş bir taşınmaz zincirinin
                // parseliyle aynıysa o zincire (aynı parsel için birden çok talep varsa yazıdan önce kabul edilen en yenisi).
                let parselden = belgeler.serh_yazilari.get(&e.no).filter(|_| kalem == "tasinmaz" && adim == "islem").and_then(|s| {
                    let anahtarlar: HashSet<String> = s.parseller.iter().map(|p| p.anahtar()).collect();
                    z.iter()
                        .enumerate()
                        .filter(|(_, x)| x.kaynak == "portal" && x.kalem == "tasinmaz" && kabul_mu(x.karar) && gun(x.karar_tarihi).is_none_or(|k| k <= g))
                        .filter(|(_, x)| kalem_cumleleri(x, belgeler).iter().filter_map(|k| k.tasinmaz_anahtari()).any(|a| anahtarlar.contains(&a)))
                        .max_by_key(|(_, x)| (x.karar_tarihi, x.talep_no))
                        .map(|(i, _)| i)
                });
                let i = if let Some(i) = plakadan.or(eklemeden).or(parselden) {
                    i
                } else if mahrumiyet.is_some_and(|m| m.islem == "kaldirma") {
                    // Okunmuş kaldırma evrakı, ekleyeni bilinmiyor: ayrı (talepsiz) zincir.
                    talepsiz(&mut z, kalem, g)
                } else if adim.starts_with("kaldirma") {
                    // Kaldırma / silme: o kalemin yazısı olan en yeni zincirine (süre sınırı yok); yoksa talepsiz.
                    yazili(&z, kalem, g, i64::MAX / 4).unwrap_or_else(|| talepsiz(&mut z, kalem, g))
                } else {
                    let adaylar: Vec<&'static str> = if haciz_teblig_yazisi_mi(&e.tur) { vec!["banka", "posta_ceki"] } else { vec![kalem] };
                    yazi_hedefi(&z, &adaylar, g, esik.bag_gun, &haric).unwrap_or_else(|| talepsiz(&mut z, kalem, g))
                };
                z[i].yazilar.push(Yazi { evrak_no: e.no, tarih: e.tarih, tur: e.tur.trim().to_string(), adim, aday: false });
                kullanilan.insert(e.no);
            }
            _ => {}
        }
    }
    // 3) Tür adından tanınmayan yazı: kabulden sonraki ilk genel yazı aday olur (önce posta çeki, sonra maaş).
    for kalem in ["posta_ceki", "maas"] {
        // Posta çekinde asıl yazı genel yazıdır: aynı gün "haciz tebliğ yazısı" bağlanmış olsa da aranır. Maaşta yalnız
        // "Haciz Karar Yazısı" yoksa.
        let mut sira: Vec<usize> = (0..z.len())
            .filter(|&i| z[i].kaynak == "portal" && z[i].kalem == kalem && kabul_mu(z[i].karar) && (kalem == "posta_ceki" || z[i].islemler().next().is_none()))
            .collect();
        sira.sort_by_key(|&i| (z[i].karar_tarihi, z[i].talep_no));
        for i in sira {
            let Some(k) = gun(z[i].karar_tarihi) else { continue };
            // Okunmuş genel yazı: konusu bu kalemse KESİN yazıdır (ilk sırada aranır); konusu başkaysa aday olamaz.
            // Okunmamış genel yazı eskisi gibi adaydır.
            let pencere = |e: &&&Evrak| genel_yazi_mi(&e.tur) && !kullanilan.contains(&e.no) && gun(e.tarih).is_some_and(|g| g >= k && (g - k).num_days() <= esik.yazi_arama_gun);
            let kesin = sirali.iter().filter(pencere).find(|e| belgeler.muzekkereler.get(&e.no).is_some_and(|m| m.konu == kalem));
            let aday = kesin.or_else(|| sirali.iter().filter(pencere).find(|e| !belgeler.muzekkereler.contains_key(&e.no)));
            if let Some(e) = aday {
                z[i].yazilar.push(Yazi { evrak_no: e.no, tarih: e.tarih, tur: e.tur.trim().to_string(), adim: "islem", aday: kesin.is_none() });
                kullanilan.insert(e.no);
            }
        }
    }
    // 4) Tebligatlar: banka ve maaş. Önce yazısı olan en yeni zincir; yoksa kabul edilmiş talep; o da yoksa talepsiz.
    let mut teb: Vec<&Tebligat> = tebligatlar.iter().filter(|t| t.gun.is_some()).collect();
    teb.sort_by_key(|t| (t.gun, t.evrak_no));
    for t in teb {
        let kalem = match t.grup.as_str() {
            "Banka" => "banka",
            "Maaş" => "maas",
            _ => continue,
        };
        let g = t.gun.unwrap();
        let i = yazili(&z, kalem, g, esik.bag_gun)
            .or_else(|| kabul_edilmis(&z, &[kalem], g, esik.bag_gun, &HashSet::new()))
            .unwrap_or_else(|| talepsiz(&mut z, kalem, g));
        z[i].tebligatlar.push(TebligatBagi {
            evrak_no: t.evrak_no, gun: t.gun, muhatap: t.muhatap.clone(), barkod: t.barkod.clone(), sonuc: t.sonuc, cevap_no: None, cevap_tarihi: None,
            cevap_sonucu: None, cevap_tutari: None,
        });
    }
    // 5) Cevaplar: banka cevabı barkodla tebligata; ötekiler o kalemin en yeni yazılı / tebligatlı zincirine.
    for (e, kalem, barkod) in cevap_satirlari {
        let Some(g) = gun(e.tarih) else { continue };
        let okunan_cevap = belgeler.banka_cevaplari.get(&e.no).filter(|_| kalem == "banka");
        if let Some(b) = barkod.as_deref() {
            let hedef = z.iter_mut().flat_map(|x| x.tebligatlar.iter_mut()).find(|t| !t.barkod.is_empty() && t.barkod == b && t.cevap_no.is_none());
            if let Some(t) = hedef {
                (t.cevap_no, t.cevap_tarihi) = (Some(e.no), e.tarih);
                if let Some(c) = okunan_cevap {
                    (t.cevap_sonucu, t.cevap_tutari) = (Some(c.sonuc), (!c.tutarlar.is_empty()).then(|| c.tutarlar.iter().sum()));
                }
                continue;
            }
        }
        // Tapu cevabı (okunduysa): tablosundaki taşınmaz, parseli bilinen (talep / tensip / şerh yazısı okunmuş) bir
        // taşınmaz zincirinin parseliyle aynıysa o zincire (cevaptan önce yazısı olan en yenisi). Tablo çözülemediyse ya
        // da eşleşme yoksa sıra kuralı: cevabı eksik en eski zincir.
        let tapu = belgeler.tapu_cevaplari.get(&e.no).filter(|_| kalem == "tasinmaz");
        let parselden = tapu.filter(|t| !t.tasinmazlar.is_empty()).and_then(|t| {
            z.iter()
                .enumerate()
                .filter(|(_, x)| x.kalem == "tasinmaz" && zincir_parselleri(x, belgeler).iter().any(|a| t.tasinmazlar.contains(a)))
                .filter_map(|(i, x)| {
                    let d = x.islemler().filter_map(|y| gun(y.tarih)).filter(|d| *d <= g).max()?;
                    Some(((d, i), i))
                })
                .max_by_key(|(anahtar, _)| *anahtar)
                .map(|(_, i)| i)
        });
        let i = parselden.or_else(|| cevap_hedefi(&z, kalem, g)).unwrap_or_else(|| talepsiz(&mut z, kalem, g));
        let sonuc = okunan_cevap.map(|c| c.sonuc).or_else(|| {
            tapu.and_then(|t| t.yapildi).map(|y| if y { "yapildi" } else { "yapilamadi" })
        });
        z[i].cevaplar.push(Cevap { evrak_no: e.no, tarih: e.tarih, sonuc });
    }
    // 6) Durum ve beklenen süre.
    for x in &mut z {
        let cumleler = kalem_cumleleri(x, belgeler);
        x.konular = cumleler.iter().flat_map(|k| k.konular()).collect();
        // Talep / tensip okunmadıysa konu işlem evrakından: parseller, işveren / PTT müdürlüğü, haczedilen dosya, SGK kaydı.
        if x.konular.is_empty() {
            let mut konular: Vec<String> = Vec::new();
            for y in x.islemler() {
                let bulunan: Vec<String> = match x.kalem {
                    "tasinmaz" => belgeler.serh_yazilari.get(&y.evrak_no).map(|s| s.parseller.iter().map(|p| p.konu()).collect()).unwrap_or_default(),
                    "maas" | "posta_ceki" => belgeler.muzekkereler.get(&y.evrak_no).filter(|m| m.konu == x.kalem).map(|m| vec![m.muhatap.clone()]).unwrap_or_default(),
                    "alacak" => belgeler.alacak_hacizleri.get(&y.evrak_no).map(|a| a.hedefler.clone()).unwrap_or_default(),
                    "sgk" => belgeler.sgk_hacizleri.get(&y.evrak_no).map(|s| vec![s.kisi.clone()]).unwrap_or_default(),
                    _ => Vec::new(),
                };
                for k in bulunan {
                    if !k.is_empty() && !konular.contains(&k) {
                        konular.push(k);
                    }
                }
            }
            x.konular = konular;
        }
        if x.kalem == "banka" {
            let talepten: usize = cumleler.iter().map(|k| k.bankalar.len()).sum();
            let okunan: Vec<&HacizYazisi> = x.islemler().filter_map(|y| belgeler.yazilar.get(&y.evrak_no)).collect();
            x.muhatap_beklenen = if talepten > 0 {
                Some(talepten)
            } else if !okunan.is_empty() && okunan.len() == x.islemler().count() {
                Some(okunan.iter().map(|y| y.muhataplar.len()).sum())
            } else {
                None
            };
        }
        x.islem_sonucu = match x.kalem {
            "arac" => {
                let okunan: Vec<(&Yazi, &Mahrumiyet)> = x.yazilar.iter().filter_map(|y| belgeler.mahrumiyetler.get(&y.evrak_no).map(|m| (y, m))).collect();
                if okunan.is_empty() || okunan.len() < x.yazilar.len() || okunan.iter().any(|(_, m)| m.islem == "belirsiz") {
                    None
                } else {
                    // Plaka başına son işlem (evrakın kendi zamanı, yoksa listedeki tarihi). Hepsi kaldırılmışsa haciz kalkmıştır.
                    let mut sirali: Vec<&(&Yazi, &Mahrumiyet)> = okunan.iter().collect();
                    sirali.sort_by_key(|(y, m)| (m.zaman.or(y.tarih), y.evrak_no));
                    let mut son: HashMap<&str, &'static str> = HashMap::new();
                    for (_, m) in sirali {
                        if m.plakalar.is_empty() {
                            son.insert("", m.islem);
                        }
                        for p in &m.plakalar {
                            son.insert(p.as_str(), m.islem);
                        }
                    }
                    if x.konular.is_empty() {
                        let mut plakalar: Vec<String> = son.keys().filter(|p| !p.is_empty()).map(|p| p.to_string()).collect();
                        plakalar.sort();
                        x.konular = plakalar;
                    }
                    let kalkti = son.values().all(|i| *i == "kaldirma");
                    if !kalkti {
                        x.haciz_gunu = okunan.iter().filter(|(_, m)| m.islem == "ekleme").filter_map(|(y, m)| m.zaman.or(y.tarih)).map(|t| t.date()).min();
                    }
                    // İstenen (tensip okunduysa kabul edilen) plakalardan mahrumiyeti eklenmemiş olan varsa kısmen.
                    let istenen = istenen_cumleler(x, belgeler, &cumleler);
                    let eksik = istenen.iter().filter(|k| !k.plaka.is_empty()).any(|k| son.get(k.plaka.as_str()) != Some(&"ekleme"));
                    Some(if kalkti {
                        "kaldirildi"
                    } else if eksik {
                        "kismen"
                    } else {
                        "uygulandi"
                    })
                }
            }
            "tasinmaz" => {
                let okunan: Vec<&TapuCevabi> = x.cevaplar.iter().filter_map(|c| belgeler.tapu_cevaplari.get(&c.evrak_no)).collect();
                x.haciz_gunu = okunan.iter().filter(|t| t.yapildi == Some(true)).filter_map(|t| t.gun).min();
                let (olumlu, olumsuz) = (okunan.iter().any(|t| t.yapildi == Some(true)), okunan.iter().any(|t| t.yapildi == Some(false)));
                // Parsel düzeyi: bütün cevaplar okunmuş ve tabloları çözülmüşse, istenen (tensip okunduysa kabul edilen)
                // parsellerden olumlu bir cevabın tablosunda OLMAYAN var mı. Yazım farkı yanlış alarm üretmesin diye en az
                // bir parsel eşleşmiş olmalıdır.
                let olumlu_parseller: HashSet<&String> = okunan.iter().filter(|t| t.yapildi == Some(true)).flat_map(|t| t.tasinmazlar.iter()).collect();
                let hepsi_cozuldu = !x.cevaplar.is_empty() && okunan.len() == x.cevaplar.len() && okunan.iter().all(|t| !t.tasinmazlar.is_empty());
                let istenen: Vec<String> = istenen_cumleler(x, belgeler, &cumleler).iter().filter_map(|k| k.tasinmaz_anahtari()).collect();
                let eslesen = istenen.iter().filter(|a| olumlu_parseller.contains(a)).count();
                let eksik_parsel = hepsi_cozuldu && eslesen > 0 && eslesen < istenen.len();
                if olumlu && (olumsuz || eksik_parsel) {
                    Some("kismen")
                } else if olumlu {
                    Some("yapildi")
                } else if !okunan.is_empty() && okunan.iter().all(|t| t.yapildi == Some(false)) {
                    Some("yapilamadi")
                } else {
                    None
                }
            }
            "alacak" => {
                // Ekleme evrakının türü açıktır: haciz günü evrakın günü (okunduysa içindeki zaman).
                x.haciz_gunu = x.islemler().filter_map(|y| belgeler.alacak_hacizleri.get(&y.evrak_no).and_then(|a| a.zaman).or(y.tarih)).map(|t| t.date()).min();
                x.islemler().any(|y| belgeler.alacak_hacizleri.get(&y.evrak_no).is_some_and(|a| a.islem == "ekleme")).then_some("uygulandi")
            }
            "sgk" => {
                x.haciz_gunu = x.islemler().filter_map(|y| belgeler.sgk_hacizleri.get(&y.evrak_no).and_then(|s| s.haciz_gunu).or(gun(y.tarih))).min();
                x.islemler().any(|y| belgeler.sgk_hacizleri.get(&y.evrak_no).is_some_and(|s| s.islem == "ekleme")).then_some("uygulandi")
            }
            "banka" => {
                let sonuclar: Vec<Option<&'static str>> = x.tebligatlar.iter().map(|t| t.cevap_sonucu).chain(x.cevaplar.iter().map(|c| c.sonuc)).collect();
                if sonuclar.iter().any(|s| *s == Some("var")) {
                    Some("hesap_var")
                } else if !x.tebligatlar.is_empty() && x.tebligatlar.iter().all(|t| t.cevap_sonucu == Some("yok")) && x.cevaplar.iter().all(|c| c.sonuc == Some("yok")) {
                    Some("hesap_yok")
                } else {
                    None
                }
            }
            _ => None,
        };
        // Kamu / özel: talep ya da tensip okunduysa oradan (borçlunun çalışma durumu); okunmadıysa dosyadaki sorgudan.
        let kamu = if x.kalem == "maas" && !cumleler.is_empty() { cumleler.iter().any(|k| k.kamu_mu()) } else { kamu_calisani };
        x.kep = x.kalem == "maas" && kamu && x.tebligatlar.is_empty();
        (x.durum, x.bekleme) = durum_hesapla(x, bugun, tatiller, esik);
    }
    z.sort_by_key(|x| (x.ilk_gun(), x.talep_no, x.kalem));
    z
}

/// Zincirin aşaması ve varsa beklenen süre.
fn durum_hesapla(x: &Zincir, bugun: NaiveDate, tatiller: &Tatiller, esik: &Esikler) -> (Durum, Option<Bekleme>) {
    let bekle = |ne: &'static str, baslangic: NaiveDate, son_gun: NaiveDate, kesin: bool| Some(Bekleme { ne, baslangic, son_gun, kesin, gecikti: kesin && bugun > son_gun });
    if x.kaynak == "eski" {
        return (Durum::TalepVar, None);
    }
    if x.kaynak == "portal" {
        match x.karar {
            None => {
                let b = gun(x.talep_tarihi).map(|g| bekle("karar", g, is_gunu_ekle(g, esik.karar_is_gunu, tatiller), true)).unwrap_or(None);
                return (Durum::KararBekleniyor, b);
            }
            Some("ret") => return (Durum::Reddedildi, None),
            _ => {}
        }
    }
    // Son evrak kaldırma ise haciz kalkmıştır.
    let son = x.yazilar.iter().max_by_key(|y| (y.tarih, y.evrak_no));
    if son.is_some_and(|y| y.adim.starts_with("kaldirma")) {
        return (Durum::Kaldirildi, None);
    }
    let ilk_yazi = x.islemler().filter_map(|y| gun(y.tarih)).min();
    let var = x.islemler().next().is_some() || !x.tebligatlar.is_empty() || !x.cevaplar.is_empty();
    if !var {
        // Kısmen kabulde ve kararı okunamayan tensipte kalemin kabul edildiği kesin değil: gecikme sayılmaz.
        let kesin = matches!(x.karar, Some("kabul" | "resen"));
        let b = gun(x.karar_tarihi).map(|g| bekle("islem", g, is_gunu_ekle(g, esik.islem_is_gunu, tatiller), kesin)).unwrap_or(None);
        return (Durum::IslemBekleniyor, b);
    }
    match x.kalem {
        "banka" | "maas" => {
            if x.kep {
                // Kamu işveren: yazı KEP ile gider; cevap yazıdan sayılır.
                if !x.cevaplar.is_empty() {
                    return (Durum::Tamam, None);
                }
                let b = ilk_yazi.map(|g| bekle("cevap", g, g + chrono::Duration::days(esik.cevap_gun), true)).unwrap_or(None);
                return (Durum::CevapBekleniyor, b);
            }
            if x.tebligatlar.is_empty() {
                if !x.cevaplar.is_empty() {
                    return (Durum::Tamam, None);
                }
                let b = ilk_yazi
                    .map(|g| {
                        let son = if x.kalem == "banka" { is_gunu_ekle(g, esik.tebligat_banka_is_gunu, tatiller) } else { g + chrono::Duration::days(esik.tebligat_maas_gun) };
                        bekle("tebligat", g, son, true)
                    })
                    .unwrap_or(None);
                return (Durum::TebligatBekleniyor, b);
            }
            // Bankada talepteki banka sayısından az tebligat çıkmışsa eksik olanlar bekleniyor demektir.
            if x.kalem == "banka" && x.muhatap_beklenen.is_some_and(|n| x.tebligatlar.len() < n) {
                let b = ilk_yazi.or_else(|| x.tebligatlar.iter().filter_map(|t| t.gun).min()).map(|g| bekle("tebligat", g, is_gunu_ekle(g, esik.tebligat_banka_is_gunu, tatiller), true)).unwrap_or(None);
                return (Durum::TebligatBekleniyor, b);
            }
            // Cevabı gelen tebligat tamamdır (PTT durumu eski kalmış olabilir). Maaşta cevap tebligata barkodla bağlanmaz:
            // zincirde bir cevap varsa hepsi cevaplı sayılır.
            let hepsi_cevapli = x.kalem == "maas" && !x.cevaplar.is_empty();
            let acik: Vec<&TebligatBagi> = x.tebligatlar.iter().filter(|t| t.cevap_no.is_none() && !hepsi_cevapli).collect();
            if acik.is_empty() {
                return (Durum::Tamam, None);
            }
            if acik.iter().any(|t| matches!(t.sonuc, TebligSonucu::Iade(_))) {
                return (Durum::TebligatIade, None);
            }
            if acik.iter().any(|t| t.sonuc == TebligSonucu::Yolda) {
                return (Durum::TebligBekleniyor, None);
            }
            // Hepsi tebliğ edildi; cevabı en eski bekleyenden sayılır.
            let ilk_teblig = acik.iter().filter_map(|t| if let TebligSonucu::Edildi(d) = t.sonuc { d.or(t.gun) } else { None }).min();
            let b = ilk_teblig.map(|g| bekle("cevap", g, g + chrono::Duration::days(esik.cevap_gun), true)).unwrap_or(None);
            (Durum::CevapBekleniyor, b)
        }
        "tasinmaz" => {
            if x.islem_sonucu == Some("yapilamadi") {
                return (Durum::Islenemedi, None);
            }
            if x.islem_sonucu == Some("kismen") {
                return (Durum::Kismen, None);
            }
            if !x.cevaplar.is_empty() {
                return (Durum::Tamam, None);
            }
            let b = ilk_yazi.map(|g| bekle("cevap", g, g + chrono::Duration::days(esik.cevap_gun), true)).unwrap_or(None);
            (Durum::CevapBekleniyor, b)
        }
        "posta_ceki" => (Durum::YaziGonderildi, None),
        "arac" => match x.islem_sonucu {
            Some("kaldirildi") => (Durum::Kaldirildi, None),
            Some("uygulandi") => (Durum::Tamam, None),
            Some("kismen") => (Durum::Kismen, None),
            _ => (Durum::IslemYapildi, None),
        },
        // Alacak ve SGK: ekleme evrakının türü açıktır ("… Haciz Ekleme Evrakı / Raporu"); evrak varsa haciz uygulanmıştır.
        // (Alacakta silme evrakı son evraksa yukarıda "kaldırıldı" dönmüştür.)
        "alacak" | "sgk" if x.islemler().next().is_some() => (Durum::Tamam, None),
        _ => (Durum::IslemYapildi, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EK: &str = "Kararla İlişkili Tensip - Genel Haciz Talebi-";

    fn an(s: &str) -> Option<NaiveDateTime> {
        NaiveDateTime::parse_from_str(s, "%d.%m.%Y %H:%M").ok()
    }

    fn g(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%d.%m.%Y").unwrap()
    }

    fn e(no: i32, tarih: &str, tur: &str, aciklama: &str, ekler: &[&str]) -> Evrak {
        Evrak { no, tarih: an(tarih), tur: tur.into(), aciklama: aciklama.into(), ekler: ekler.iter().map(|x| x.to_string()).collect() }
    }

    fn t(no: i32, gun: &str, grup: &str, muhatap: &str, barkod: &str, sonuc: TebligSonucu) -> Tebligat {
        Tebligat { evrak_no: no, gun: Some(g(gun)), grup: grup.into(), muhatap: muhatap.into(), barkod: barkod.into(), sonuc }
    }

    fn kur(evraklar: &[Evrak], teb: &[Tebligat], kamu: bool, bugun: &str) -> Vec<Zincir> {
        zincir_kur(evraklar, teb, &HashSet::new(), &Belgeler::default(), kamu, g(bugun), &Tatiller::new(), &Esikler::default())
    }

    fn talep_kabul(no: i32, gun: &str, kalemler: &str) -> Vec<Evrak> {
        vec![
            e(no, &format!("{gun} 09:00"), "Avukat Portal Haciz Talebi", kalemler, &[]),
            e(no + 1, &format!("{gun} 15:00"), "Tensip zaptı", "Karar/Kabul", &[&format!("{EK}{kalemler}")]),
        ]
    }

    #[test]
    fn teblig_sonuclari() {
        let d = Some(g("12.11.2026"));
        assert_eq!(teblig_sonucu(true, "E-Tebligat: tebliğ edildi (süre 5 gün sonra başlar)", d, "Elektronik Tebligat[3. Taraf X BANKASI]"), TebligSonucu::Edildi(d));
        assert_eq!(teblig_sonucu(true, "", None, "Elektronik Tebligat[3. Taraf X]"), TebligSonucu::Yolda);
        assert_eq!(teblig_sonucu(false, "TESLİM EDİLDİ", d, ""), TebligSonucu::Edildi(d));
        assert_eq!(teblig_sonucu(false, "İADE", d, ""), TebligSonucu::Iade(d));
        assert_eq!(teblig_sonucu(false, "KAYIT YOK", None, ""), TebligSonucu::Yolda);
        assert_eq!(teblig_sonucu(false, "DAĞITIMDA", None, ""), TebligSonucu::Yolda);
        // UYAP'ın evrak açıklamasına yazdığı mazbata sonucu PTT durumunun önündedir.
        assert_eq!(teblig_sonucu(false, "DAĞITIMDA", d, "Tebligat[X] Tebliğ Edilemedi"), TebligSonucu::Iade(d));
        assert_eq!(teblig_sonucu(false, "", d, "Tebligat[X] Tebliğ Edildi"), TebligSonucu::Edildi(d));
    }

    #[test]
    fn is_gunu_sayimi() {
        // 20.11.2026 Cuma + 3 iş günü = 25.11 Çarşamba; tatil araya girerse bir gün kayar.
        assert_eq!(is_gunu_ekle(g("20.11.2026"), 3, &Tatiller::new()), g("25.11.2026"));
        assert_eq!(is_gunu_ekle(g("20.11.2026"), 3, &Tatiller::from([g("24.11.2026")])), g("26.11.2026"));
        assert_eq!(is_gunu_ekle(g("20.11.2026"), 0, &Tatiller::new()), g("20.11.2026"));
    }

    /// Gerçek sıra (banka): talep → aynı gün kabul → haciz tebliğ yazısı → banka başına tebligat → barkodlu cevaplar.
    #[test]
    fn banka_zinciri() {
        let mut ev = talep_kabul(10, "10.11.2026", "Banka Haczi Talebi, ");
        ev.push(e(12, "10.11.2026 16:00", "İcra Daireleri Haciz Tebliğ Yazısı", "", &[]));
        // Yalnız yazı var: tebligat bekleniyor; 3 iş günü (10.11 Salı → 13.11 Cuma) dolunca gecikir.
        let z = kur(&ev, &[], false, "12.11.2026");
        assert_eq!(z.len(), 1);
        assert_eq!((z[0].kalem, z[0].karar, z[0].durum), ("banka", Some("kabul"), Durum::TebligatBekleniyor));
        assert_eq!(z[0].bekleme, Some(Bekleme { ne: "tebligat", baslangic: g("10.11.2026"), son_gun: g("13.11.2026"), kesin: true, gecikti: false }));
        assert!(kur(&ev, &[], false, "16.11.2026")[0].bekleme.as_ref().unwrap().gecikti, "tebligat çıkmadı");
        // Üç bankaya tebligat: biri yolda → tebliğ bekleniyor.
        let d = Some(g("10.11.2026"));
        let mut teb = vec![
            t(13, "10.11.2026", "Banka", "A BANKASI", "111", TebligSonucu::Edildi(d)),
            t(14, "10.11.2026", "Banka", "B BANKASI", "222", TebligSonucu::Edildi(d)),
            t(15, "10.11.2026", "Banka", "C BANKASI", "333", TebligSonucu::Yolda),
        ];
        let z = kur(&ev, &teb, false, "12.11.2026");
        assert_eq!((z[0].tebligatlar.len(), z[0].durum, z[0].bekleme.clone()), (3, Durum::TebligBekleniyor, None));
        // Hepsi tebliğ edildi: cevap 10 gün beklenir (en eski tebliğden).
        teb[2].sonuc = TebligSonucu::Edildi(Some(g("11.11.2026")));
        let z = kur(&ev, &teb, false, "12.11.2026");
        assert_eq!(z[0].durum, Durum::CevapBekleniyor);
        assert_eq!(z[0].bekleme, Some(Bekleme { ne: "cevap", baslangic: g("10.11.2026"), son_gun: g("20.11.2026"), kesin: true, gecikti: false }));
        // İki cevap barkodla bağlanır; üçüncüsü bekleniyor ve süre onun tebliğinden sayılır.
        ev.push(e(20, "12.11.2026 10:00", "89/1 Haciz İhbarnamesi Cevabı", "Kurum Tarafından Gelen Dönüş Yazısı mersule id = 11111111111", &["a.eyp"]));
        teb[0].barkod = "11111111111".into();
        teb[1].barkod = "22222222222".into();
        teb[2].barkod = "33333333333".into();
        ev.push(e(21, "13.11.2026 10:00", "89/1 Haciz İhbarnamesi Cevabı", "Kurum Tarafından Gelen Dönüş Yazısı mersule id = 22222222222", &[]));
        let z = kur(&ev, &teb, false, "23.11.2026");
        assert_eq!((z[0].cevapli(), z[0].tebligatlar[0].cevap_no, z[0].tebligatlar[1].cevap_no, z[0].tebligatlar[2].cevap_no), (2, Some(20), Some(21), None));
        assert_eq!(z[0].bekleme, Some(Bekleme { ne: "cevap", baslangic: g("11.11.2026"), son_gun: g("21.11.2026"), kesin: true, gecikti: true }));
        // Üçüncüsü de gelince tamam; iade dönen tebligat ayrı durumdur.
        ev.push(e(22, "24.11.2026 10:00", "89/1 Haciz İhbarnamesi Cevabı", "mersule id = 33333333333", &[]));
        assert_eq!(kur(&ev, &teb, false, "25.11.2026")[0].durum, Durum::Tamam);
        ev.pop();
        teb[2].sonuc = TebligSonucu::Iade(Some(g("15.11.2026")));
        assert_eq!(kur(&ev, &teb, false, "25.11.2026")[0].durum, Durum::TebligatIade);
    }

    /// Maaş: özel işverende tebligat beklenir (yazıdan 7 gün); kamu çalışanında beklenmez, cevap yazıdan sayılır.
    #[test]
    fn maas_zinciri() {
        let mut ev = talep_kabul(30, "02.11.2026", "Maaş Haczi Talebi, ");
        // Kabul var, yazı yok: işlem bekleniyor (5 iş günü: 02.11 Pazartesi → 09.11 Pazartesi).
        let z = kur(&ev, &[], false, "05.11.2026");
        assert_eq!((z[0].durum, z[0].bekleme.clone()), (Durum::IslemBekleniyor, Some(Bekleme { ne: "islem", baslangic: g("02.11.2026"), son_gun: g("09.11.2026"), kesin: true, gecikti: false })));
        ev.push(e(32, "03.11.2026 11:00", "Haciz Karar Yazısı", "", &[]));
        let z = kur(&ev, &[], false, "12.11.2026");
        assert_eq!(z[0].durum, Durum::TebligatBekleniyor);
        assert_eq!(z[0].bekleme, Some(Bekleme { ne: "tebligat", baslangic: g("03.11.2026"), son_gun: g("10.11.2026"), kesin: true, gecikti: true }));
        // Kamu çalışanı: tebligat beklenmez; cevap bekleniyor.
        let z = kur(&ev, &[], true, "12.11.2026");
        assert_eq!((z[0].kep, z[0].durum), (true, Durum::CevapBekleniyor));
        assert_eq!(z[0].bekleme, Some(Bekleme { ne: "cevap", baslangic: g("03.11.2026"), son_gun: g("13.11.2026"), kesin: true, gecikti: false }));
        // Tebligat üç gün sonra çıktı ve iade döndü.
        let teb = vec![t(33, "06.11.2026", "Maaş", "ÖRNEK İNŞAAT LTD. ŞTİ.", "444", TebligSonucu::Iade(Some(g("11.11.2026"))))];
        let z = kur(&ev, &teb, false, "12.11.2026");
        assert_eq!((z[0].tebligatlar.len(), z[0].durum), (1, Durum::TebligatIade));
        // Tebligatı olan maaş zinciri kamu sayılmaz (tebligat çıkmışsa KEP değildir).
        assert!(!kur(&ev, &teb, true, "12.11.2026")[0].kep);
        // İşveren cevabı ("Maaş Bilgisi Evrakı") gelince tamam.
        ev.push(e(40, "16.11.2026 10:00", "Maaş Bilgisi Evrakı", "", &[]));
        let teb = vec![t(33, "06.11.2026", "Maaş", "ÖRNEK İNŞAAT LTD. ŞTİ.", "444", TebligSonucu::Edildi(Some(g("09.11.2026"))))];
        let z = kur(&ev, &teb, false, "17.11.2026");
        assert_eq!((z[0].cevaplar.len(), z[0].durum), (1, Durum::Tamam));
    }

    /// Gerçek sıra (posta çeki, 11.2026): talep → kabul → dört gün sonra genel yazı ve aynı gün haciz tebliğ yazısı.
    /// Tebligat yoktur (yazı PTT'ye sistemden gider).
    #[test]
    fn posta_ceki_zinciri() {
        let mut ev = vec![
            e(1, "19.11.2026 10:00", "Avukat Portal Haciz Talebi", "Posta Çeki Haczi Talebi, ", &[]),
            e(2, "19.11.2026 10:05", "Tahsilat makbuzu", "", &[]),
            e(3, "20.11.2026 09:00", "Tensip zaptı", "Karar/Kabul", &[&format!("{EK}Posta Çeki Haczi Talebi, ")]),
        ];
        let z = kur(&ev, &[], false, "23.11.2026");
        assert_eq!((z[0].kalem, z[0].durum), ("posta_ceki", Durum::IslemBekleniyor));
        ev.push(e(4, "24.11.2026 11:00", "İcra Dairesi Genel Yazı", "", &[]));
        ev.push(e(5, "24.11.2026 11:01", "İcra Daireleri Haciz Tebliğ Yazısı", "", &[]));
        ev.push(e(6, "27.11.2026 09:00", "Masraf Makbuzu", "", &[]));
        let z = kur(&ev, &[], false, "29.11.2026");
        assert_eq!(z.len(), 1, "haciz tebliğ yazısı banka sanılıp talepsiz zincir açılmamalı");
        let yazilar: Vec<(i32, bool)> = z[0].yazilar.iter().map(|y| (y.evrak_no, y.aday)).collect();
        assert_eq!(yazilar, vec![(5, false), (4, true)], "genel yazı aday, haciz tebliğ yazısı kesin");
        assert_eq!((z[0].durum, z[0].bekleme.clone()), (Durum::YaziGonderildi, None));
        // Aynı dosyada sonradan banka talebi kabul edilirse haciz tebliğ yazısı o talebe gider.
        ev.extend(talep_kabul(10, "01.12.2026", "Banka Haczi Talebi, "));
        ev.push(e(12, "01.12.2026 16:00", "İcra Daireleri Haciz Tebliğ Yazısı", "", &[]));
        let z = kur(&ev, &[], false, "02.12.2026");
        assert_eq!(z.iter().map(|x| (x.kalem, x.yazilar.len())).collect::<Vec<_>>(), vec![("posta_ceki", 2), ("banka", 1)]);
    }

    #[test]
    fn karar_ve_ret() {
        let ev = vec![e(1, "20.11.2026 10:00", "Avukat Portal Haciz Talebi", "Araç Haczi Talebi, Gayrimenkul Haczi Talebi, ", &[])];
        // Karar yok: 3 iş günü (20.11 Cuma → 25.11 Çarşamba).
        let z = kur(&ev, &[], false, "24.11.2026");
        assert_eq!(z.len(), 2);
        assert!(z.iter().all(|x| x.durum == Durum::KararBekleniyor && x.bekleme == Some(Bekleme { ne: "karar", baslangic: g("20.11.2026"), son_gun: g("25.11.2026"), kesin: true, gecikti: false })));
        assert!(kur(&ev, &[], false, "26.11.2026")[0].bekleme.as_ref().unwrap().gecikti);
        // Ret: zincir biter.
        let mut ret = ev.clone();
        ret.push(e(2, "23.11.2026 10:00", "Tensip zaptı", "Karar/Red", &[&format!("{EK}Araç Haczi Talebi, Gayrimenkul Haczi Talebi, ")]));
        assert!(kur(&ret, &[], false, "30.12.2026").iter().all(|x| x.durum == Durum::Reddedildi && x.bekleme.is_none()));
        // Kısmen kabul: hangi kalemin kabul edildiği tensip okunmadan bilinmez; işlem gelmezse gecikme sayılmaz.
        let mut kismen = ev.clone();
        kismen.push(e(2, "23.11.2026 10:00", "Tensip zaptı", "Karar/ Kısmen Kabul", &[&format!("{EK}Araç Haczi Talebi, Gayrimenkul Haczi Talebi, ")]));
        kismen.push(e(3, "23.11.2026 11:00", "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", &[]));
        let z = kur(&kismen, &[], false, "30.12.2026");
        let ozet: Vec<(&str, Durum, bool)> = z.iter().map(|x| (x.kalem, x.durum, x.bekleme.as_ref().is_some_and(|b| b.gecikti))).collect();
        assert_eq!(ozet, vec![("arac", Durum::IslemYapildi, false), ("tasinmaz", Durum::IslemBekleniyor, false)]);
    }

    /// Talebe bağlanamayan işlem (dairenin kendi işlemi, eski tür talep) görünür kalır; taşınmazda yazı → cevap; alacakta
    /// silme evrakı haczi kaldırır.
    #[test]
    fn talepsiz_ve_oteki_turler() {
        let ev = vec![
            e(1, "05.01.2026 10:00", "Genel Haciz Talebi", "", &[]),
            e(2, "06.01.2026 10:00", "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", &[]),
            e(3, "06.01.2026 10:01", "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", &[]),
            e(4, "06.01.2026 10:05", "Taşınmaz Şerh Ekleme Yazısı", "", &[]),
            e(5, "06.01.2026 10:10", "İcra Daireleri Haciz Tebliğ Yazısı", "", &[]),
            e(6, "08.01.2026 09:00", "Taşınmaz Şerh Ekleme Cevap Evrakı", "", &[]),
            e(7, "09.01.2026 09:00", "Dosya Alacağına Haciz Ekleme Evrakı", "", &[]),
            e(8, "10.03.2026 09:00", "Dosya Alacağına Haciz Silme Evrakı", "", &[]),
            e(9, "11.03.2026 09:00", "Tebliğ Mazbatası", "", &[]),
        ];
        let teb = vec![
            t(20, "06.01.2026", "Banka", "A BANKASI", "55555555555", TebligSonucu::Edildi(Some(g("06.01.2026")))),
            t(21, "06.01.2026", "Ödeme / İcra Emri", "BORÇLU", "66666666666", TebligSonucu::Yolda),
        ];
        let z = kur(&ev, &teb, false, "20.01.2026");
        let ozet: Vec<(&str, &str, usize, usize, Durum)> = z.iter().map(|x| (x.kaynak, x.kalem, x.yazilar.len(), x.tebligatlar.len(), x.durum)).collect();
        assert_eq!(ozet, vec![
            ("eski", "genel", 0, 0, Durum::TalepVar),
            ("talepsiz", "arac", 2, 0, Durum::IslemYapildi),
            ("talepsiz", "banka", 1, 1, Durum::CevapBekleniyor),
            ("talepsiz", "tasinmaz", 1, 0, Durum::Tamam),
            ("talepsiz", "alacak", 2, 0, Durum::Kaldirildi),
        ]);
        // Banka: tebliğ 06.01 → cevap 16.01'e dek; 20.01'de gecikmiş.
        assert_eq!(z[2].bekleme, Some(Bekleme { ne: "cevap", baslangic: g("06.01.2026"), son_gun: g("16.01.2026"), kesin: true, gecikti: true }));
        // Taşınmaz cevabı gelmeseydi: cevap bekleniyor.
        let cevapsiz: Vec<Evrak> = ev.iter().filter(|x| x.no != 6).cloned().collect();
        assert_eq!(kur(&cevapsiz, &teb, false, "20.01.2026").iter().find(|x| x.kalem == "tasinmaz").unwrap().durum, Durum::CevapBekleniyor);
    }

    /// Gerçek sıra (10.2026): aynı gün üç taşınmaz talebi kabul edildi, dört şerh yazısı yazıldı, ertesi gün dört tapu
    /// cevabı geldi. Her talep kendi yazısını ve cevabını almalı; hiçbiri "işlem bekleniyor" kalmamalı.
    #[test]
    fn ayni_gun_cok_talep() {
        let mut ev = Vec::new();
        for (i, no) in [100, 110, 120].into_iter().enumerate() {
            ev.push(e(no, &format!("27.10.2026 09:0{i}"), "Avukat Portal Haciz Talebi", "Gayrimenkul Haczi Talebi, ", &[]));
            ev.push(e(no + 1, &format!("27.10.2026 14:0{i}"), "Tensip zaptı", "Karar/Kabul", &[&format!("{EK}Gayrimenkul Haczi Talebi, ")]));
        }
        for no in [200, 201, 202, 203] {
            ev.push(e(no, "27.10.2026 16:00", "Taşınmaz Şerh Ekleme Yazısı", "", &[]));
        }
        let z = kur(&ev, &[], false, "27.10.2026");
        assert_eq!(z.iter().map(|x| (x.talep_no, x.yazilar.iter().map(|y| y.evrak_no).collect::<Vec<_>>(), x.durum)).collect::<Vec<_>>(), vec![
            (Some(100), vec![200], Durum::CevapBekleniyor),
            (Some(110), vec![201], Durum::CevapBekleniyor),
            (Some(120), vec![202, 203], Durum::CevapBekleniyor),
        ]);
        for no in [300, 301, 302, 303] {
            ev.push(e(no, "28.10.2026 10:00", "Taşınmaz Şerh Ekleme Cevap Evrakı", "", &[]));
        }
        let z = kur(&ev, &[], false, "29.10.2026");
        assert_eq!(z.iter().map(|x| (x.talep_no, x.cevaplar.len(), x.durum)).collect::<Vec<_>>(), vec![
            (Some(100), 1, Durum::Tamam), (Some(110), 1, Durum::Tamam), (Some(120), 2, Durum::Tamam),
        ]);
        // Haciz tebliğ yazısı: yazısı olmayan banka kalemi varsa ona; daha eski posta çeki kalemi beklese de.
        let mut ev = talep_kabul(1, "20.11.2026", "Posta Çeki Haczi Talebi, ");
        ev.extend(talep_kabul(5, "23.11.2026", "Banka Haczi Talebi, "));
        ev.push(e(9, "23.11.2026 16:00", "İcra Daireleri Haciz Tebliğ Yazısı", "", &[]));
        let z = kur(&ev, &[], false, "24.11.2026");
        assert_eq!(z.iter().map(|x| (x.kalem, x.yazilar.len())).collect::<Vec<_>>(), vec![("posta_ceki", 0), ("banka", 1)]);
    }

    /// Okunmuş belgeler zinciri kesinleştirir: kısmen kabulde kalemin kendi kararı ve gerekçesi; eki talebi göstermeyen
    /// tensip talep günüyle bağlanır; maaşta kamu / özel belgeden; bankada talepteki banka sayısı kadar tebligat beklenir.
    #[test]
    fn belge_icerigi_ile() {
        use crate::icra_haciz_belge::{talep_coz, tensip_coz};
        const SON: &str = " İİK. 16. Maddesi uyarınca karar verildi.";
        let kur2 = |ev: &[Evrak], teb: &[Tebligat], b: &Belgeler, bilinmeyen: &[i32], kamu: bool, bugun: &str| {
            zincir_kur(ev, teb, &bilinmeyen.iter().copied().collect(), b, kamu, g(bugun), &Tatiller::new(), &Esikler::default())
        };
        // Kısmen kabul: araç kabul, maaş ret.
        let mut ev = vec![
            e(1, "01.06.2026 10:00", "Avukat Portal Haciz Talebi", "Araç Haczi Talebi, Maaş Haczi Talebi, ", &[]),
            e(2, "01.06.2026 15:00", "Tensip zaptı", "Karar/ Kısmen Kabul", &[&format!("{EK}Araç Haczi Talebi, Maaş Haczi Talebi, ")]),
        ];
        let mut b = Belgeler::default();
        b.tensipler.insert(2, tensip_coz(&format!(
            "Dosya ve 01/06/2026 tarihli talep incelendi. 1-34ABC123 plakalı araca HACİZ konulması talebinin KABULÜNE, \
             2-ÖRNEK A.Ş. ' de Çalışan Özel durumuna göre maaşının 1/4 üne, tazminatlarının tamamına,(Adres:X) haciz konulması talebinin REDDİNE BORÇLU İŞTEN AYRILMIŞTIR{SON}"
        )));
        let z = kur2(&ev, &[], &b, &[], false, "20.06.2026");
        assert_eq!(z.iter().map(|x| (x.kalem, x.karar, x.gerekce.as_str(), x.durum)).collect::<Vec<_>>(), vec![
            ("arac", Some("kabul"), "", Durum::IslemBekleniyor),
            ("maas", Some("ret"), "BORÇLU İŞTEN AYRILMIŞTIR", Durum::Reddedildi),
        ]);
        // Kabul artık kesin: işlem gelmediyse gecikme sayılır (kısmende sayılmıyordu); konu tensipten.
        assert!(z[0].bekleme.as_ref().unwrap().gecikti);
        assert_eq!(z[0].konular, vec!["34ABC123"]);
        // İçerik yokken: iki kalem de "kismen", gecikme yok.
        assert!(kur2(&ev, &[], &Belgeler::default(), &[], false, "20.06.2026").iter().all(|x| x.karar == Some("kismen") && !x.bekleme.as_ref().unwrap().gecikti));

        // Eki talebi göstermeyen tensip (ek adı kaydedilmemiş eski liste): talep günü ve kalemle, yalnız bir talebe bağlanır.
        ev = vec![
            e(10, "02.03.2026 10:00", "Avukat Portal Haciz Talebi", "Banka Haczi Talebi, ", &[]),
            e(11, "02.03.2026 10:05", "Avukat Portal Haciz Talebi", "Banka Haczi Talebi, ", &[]),
            e(12, "03.03.2026 15:00", "Tensip zaptı", "Karar/Red", &[]),
        ];
        let mut b = Belgeler::default();
        b.tensipler.insert(12, tensip_coz(&format!(
            "Dosya ve 02/03/2026 tarihli talep incelendi. 1-ÖRNEK BANKASI ANONİM ŞİRKETİ nın Vadesiz hesap türlerine, doğmuş ve doğacak hak ve alacaklarına haciz konulması için 89/1 haciz ihbarnamesi gönderilmesi talebinin REDDİNE MÜKERRER TALEP{SON}"
        )));
        let z = kur2(&ev, &[], &b, &[12], false, "04.03.2026");
        assert_eq!(z.iter().map(|x| (x.talep_no, x.tensip_no, x.karar, x.gerekce.as_str())).collect::<Vec<_>>(), vec![
            (Some(10), Some(12), Some("ret"), "MÜKERRER TALEP"),
            // İkinci talep bağlanmadı; eki bilinmeyen tensip yüzünden "belirsiz" (yanlış "karar gecikti" yok).
            (Some(11), None, Some("belirsiz"), ""),
        ]);

        // Banka: talepte üç banka; iki tebligat çıktıysa üçüncüsü bekleniyor. Maaş: belge "Kamu" diyorsa tebligat beklenmez.
        ev = talep_kabul(20, "10.11.2026", "Banka Haczi Talebi, Maaş Haczi Talebi, ");
        ev.push(e(22, "10.11.2026 16:00", "İcra Daireleri Haciz Tebliğ Yazısı", "", &[]));
        ev.push(e(23, "10.11.2026 16:05", "Haciz Karar Yazısı", "", &[]));
        let mut b = Belgeler::default();
        b.talepler.insert(20, talep_coz(
            "1-A BANKASI A.Ş.,B BANKASI A.Ş.,C BANKASI A.Ş. nın Vadesiz hesap türlerine, doğmuş ve doğacak hak ve alacaklarına haciz konulması için 89/1 haciz ihbarnamesi gönderilmesini, \
             2-ÖRNEK İL MÜDÜRLÜĞÜ ' de Çalışan Kamu durumuna göre maaşının 1/4 üne, tazminatlarının tamamına,(Adres:X) haciz konulmasını talep ederim.",
        ));
        let d = Some(g("10.11.2026"));
        let teb = vec![t(24, "10.11.2026", "Banka", "A BANKASI A.Ş.", "1", TebligSonucu::Edildi(d)), t(25, "10.11.2026", "Banka", "B BANKASI A.Ş.", "2", TebligSonucu::Edildi(d))];
        let z = kur2(&ev, &teb, &b, &[], false, "12.11.2026");
        let banka = z.iter().find(|x| x.kalem == "banka").unwrap();
        assert_eq!((banka.muhatap_beklenen, banka.tebligatlar.len(), banka.durum, banka.bekleme.as_ref().map(|x| x.ne)), (Some(3), 2, Durum::TebligatBekleniyor, Some("tebligat")));
        assert_eq!(banka.konular, vec!["A BANKASI A.Ş.", "B BANKASI A.Ş.", "C BANKASI A.Ş."]);
        let maas = z.iter().find(|x| x.kalem == "maas").unwrap();
        // Dosyada sorgu yok (kamu_calisani = false) ama talep "Kamu" diyor: KEP.
        assert_eq!((maas.kep, maas.durum, maas.konular.clone()), (true, Durum::CevapBekleniyor, vec!["ÖRNEK İL MÜDÜRLÜĞÜ".to_string()]));
        // Talep okunmadıysa beklenen sayı okunan yazıdan; yazı da okunmadıysa sayı bilinmez ve iki tebligat yeterli sayılır.
        let mut yalniz_yazi = Belgeler::default();
        yalniz_yazi.yazilar.insert(22, HacizYazisi { muhataplar: vec!["A".into(), "B".into(), "C".into(), "D".into()], haciz_gunu: None });
        assert_eq!(kur2(&ev, &teb, &yalniz_yazi, &[], false, "12.11.2026").iter().find(|x| x.kalem == "banka").unwrap().muhatap_beklenen, Some(4));
        let bos = kur2(&ev, &teb, &Belgeler::default(), &[], false, "12.11.2026");
        assert_eq!(bos.iter().find(|x| x.kalem == "banka").map(|x| (x.muhatap_beklenen, x.durum)), Some((None, Durum::CevapBekleniyor)));
    }

    /// Araçta ekleme ile kaldırma aynı evrak türüdür: yalnız okununca ayrılır. Gerçek örnek: 06.01'de eklenmiş, 17.09'da
    /// kaldırılmış. Taşınmazda tapu cevabı olumsuzsa "işlenemedi".
    #[test]
    fn islem_sonucu_belgeden() {
        let kur2 = |ev: &[Evrak], b: &Belgeler| zincir_kur(ev, &[], &HashSet::new(), b, false, g("01.10.2026"), &Tatiller::new(), &Esikler::default());
        let zaman = |s: &str| chrono::NaiveDateTime::parse_from_str(s, "%d.%m.%Y %H:%M").ok();
        let m = |islem: &'static str, plakalar: &[&str], z: &str| Mahrumiyet { islem, plakalar: plakalar.iter().map(|p| p.to_string()).collect(), zaman: zaman(z) };
        let mut ev = talep_kabul(1, "05.01.2026", "Araç Haczi Talebi, ");
        ev.push(e(3, "06.01.2026 10:00", "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", &[]));
        ev.push(e(4, "06.01.2026 10:01", "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", &[]));
        // Okunmadan: yalnız "işlem evrakı var".
        assert_eq!(kur2(&ev, &Belgeler::default())[0].durum, Durum::IslemYapildi);
        // Biri okundu, öteki okunmadı: karar verilmez.
        let mut b = Belgeler::default();
        b.mahrumiyetler.insert(3, m("ekleme", &["34ABC123"], "06.01.2026 10:00"));
        assert_eq!(kur2(&ev, &b)[0].islem_sonucu, None);
        // İkisi de ekleme: haciz uygulandı; plakalar belgeden.
        b.mahrumiyetler.insert(4, m("ekleme", &["20XY456"], "06.01.2026 10:01"));
        let z = kur2(&ev, &b);
        assert_eq!((z[0].durum, z[0].islem_sonucu, z[0].konular.clone()), (Durum::Tamam, Some("uygulandi"), vec!["20XY456".to_string(), "34ABC123".to_string()]));
        // Bir plakanın haczi aylar sonra kaldırıldı: kaldırma evrakı plakadan aynı zincire bağlanır; öteki plaka duruyor →
        // hâlâ uygulanmış.
        ev.push(e(9, "17.09.2026 14:00", "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", &[]));
        b.mahrumiyetler.insert(9, m("kaldirma", &["34ABC123"], "17.09.2026 14:00"));
        let z = kur2(&ev, &b);
        assert_eq!((z.len(), z[0].yazilar.len(), z[0].durum), (1, 3, Durum::Tamam));
        // İkinci plaka da kaldırılınca haciz kalkmıştır.
        ev.push(e(10, "18.09.2026 09:00", "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", &[]));
        b.mahrumiyetler.insert(10, m("kaldirma", &["20XY456"], "18.09.2026 09:00"));
        let z = kur2(&ev, &b);
        assert_eq!((z.len(), z[0].durum, z[0].islem_sonucu), (1, Durum::Kaldirildi, Some("kaldirildi")));
        // Kaldırma evrakı okunmadıysa plakası bilinmez: ayrı (talepsiz) zincir olur ve hüküm verilmez.
        b.mahrumiyetler.remove(&10);
        assert_eq!(kur2(&ev, &b).iter().map(|x| (x.kaynak, x.durum)).collect::<Vec<_>>(), vec![("portal", Durum::Tamam), ("talepsiz", Durum::IslemYapildi)]);
        // Kaldırma evrakı aynı zincirde olsaydı (talepten 30 gün içinde) ve iki plaka da kaldırılsaydı: kaldırıldı.
        let mut ev2 = talep_kabul(1, "05.01.2026", "Araç Haczi Talebi, ");
        ev2.push(e(3, "06.01.2026 10:00", "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", &[]));
        ev2.push(e(5, "20.01.2026 10:00", "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", &[]));
        let mut b2 = Belgeler::default();
        b2.mahrumiyetler.insert(3, m("ekleme", &["34ABC123"], "06.01.2026 10:00"));
        b2.mahrumiyetler.insert(5, m("kaldirma", &["34ABC123"], "20.01.2026 10:00"));
        let z = kur2(&ev2, &b2);
        assert_eq!((z.len(), z[0].durum, z[0].islem_sonucu), (1, Durum::Kaldirildi, Some("kaldirildi")));

        // Taşınmaz: tapu cevabı olumsuz → işlenemedi; olumlu → tamam.
        let mut ev = talep_kabul(1, "27.10.2026", "Gayrimenkul Haczi Talebi, ");
        ev.push(e(3, "27.10.2026 16:00", "Taşınmaz Şerh Ekleme Yazısı", "", &[]));
        ev.push(e(4, "28.10.2026 10:00", "Taşınmaz Şerh Ekleme Cevap Evrakı", "", &[]));
        let mut b = Belgeler::default();
        b.tapu_cevaplari.insert(4, TapuCevabi { yapildi: Some(false), ..Default::default() });
        let z = zincir_kur(&ev, &[], &HashSet::new(), &b, false, g("30.10.2026"), &Tatiller::new(), &Esikler::default());
        assert_eq!((z[0].durum, z[0].islem_sonucu), (Durum::Islenemedi, Some("yapilamadi")));
        b.tapu_cevaplari.insert(4, TapuCevabi { yapildi: Some(true), yevmiye: "12".into(), ..Default::default() });
        let z = zincir_kur(&ev, &[], &HashSet::new(), &b, false, g("30.10.2026"), &Tatiller::new(), &Esikler::default());
        assert_eq!((z[0].durum, z[0].islem_sonucu), (Durum::Tamam, Some("yapildi")));
    }

    /// İşlem evraklarının içeriği (ikinci parça): şerh yazısı parselinden doğru talebe bağlanır; okunan genel yazı
    /// kesinleşir ya da adaylıktan düşer; alacak ve SGK'da ekleme evrakı varsa haciz uygulanmıştır; banka cevabının
    /// sonucu tebligata yazılır; haciz günü işlem evrakından gelir.
    #[test]
    fn islem_evraki_icerigi() {
        use crate::icra_haciz_belge::{talep_coz, AlacakHaczi, Muzekkere, Parsel, SerhYazisi, SgkHaczi};
        let kur2 = |ev: &[Evrak], teb: &[Tebligat], b: &Belgeler, bugun: &str| zincir_kur(ev, teb, &HashSet::new(), b, false, g(bugun), &Tatiller::new(), &Esikler::default());
        let parsel = |mahalle: &str, ada: &str, no: &str| Parsel { il: "DENİZLİ".into(), ilce: "PAMUKKALE".into(), mahalle: mahalle.into(), ada: ada.into(), parsel: no.into(), bagimsiz: String::new() };
        let serh = |p: Vec<Parsel>| SerhYazisi { serh: "İcrai Haciz".into(), gun: None, parseller: p };

        // 1) Aynı gün iki taşınmaz talebi; yazılar ters sırada yazılmış. İçerik yokken sıra kuralı yanlış eşler; şerh
        //    yazısı okununca her yazı kendi parselinin talebine gider.
        let mut ev = Vec::new();
        for (i, no) in [100, 110].into_iter().enumerate() {
            ev.push(e(no, &format!("27.10.2026 09:0{i}"), "Avukat Portal Haciz Talebi", "Gayrimenkul Haczi Talebi, ", &[]));
            ev.push(e(no + 1, &format!("27.10.2026 14:0{i}"), "Tensip zaptı", "Karar/Kabul", &[&format!("{EK}Gayrimenkul Haczi Talebi, ")]));
        }
        ev.push(e(200, "27.10.2026 16:00", "Taşınmaz Şerh Ekleme Yazısı", "", &[]));
        ev.push(e(201, "27.10.2026 16:01", "Taşınmaz Şerh Ekleme Yazısı", "", &[]));
        let mut b = Belgeler::default();
        b.talepler.insert(100, talep_coz("1-DENİZLİ ilindeki, PAMUKKALE ilçesindeki, YENİKÖY mahalle/köyündeki, 1234 numaralı parsele, haciz konulmasını talep ederim."));
        b.talepler.insert(110, talep_coz("1-DENİZLİ ilindeki, PAMUKKALE ilçesindeki, ÖRNEK mahalle/köyündeki, 105/7 numaralı parsele, haciz konulmasını talep ederim."));
        let yazilar = |z: &[Zincir]| z.iter().map(|x| (x.talep_no, x.yazilar.iter().map(|y| y.evrak_no).collect::<Vec<_>>())).collect::<Vec<_>>();
        assert_eq!(yazilar(&kur2(&ev, &[], &b, "28.10.2026")), vec![(Some(100), vec![200]), (Some(110), vec![201])], "içerik yokken sırayla");
        b.serh_yazilari.insert(200, serh(vec![parsel("ÖRNEK", "0105", "7")]));
        assert_eq!(yazilar(&kur2(&ev, &[], &b, "28.10.2026")), vec![(Some(100), vec![201]), (Some(110), vec![200])], "biri okundu: o parselinden, öteki sırayla");
        b.serh_yazilari.insert(201, serh(vec![parsel("YENİ KÖY", "", "1234")]));
        assert_eq!(yazilar(&kur2(&ev, &[], &b, "28.10.2026")), vec![(Some(100), vec![201]), (Some(110), vec![200])], "ikisi de parselden");
        // Talepsiz zincirde (talep yok) konu şerh yazısından.
        let ev2 = vec![e(5, "01.04.2026 10:00", "Taşınmaz Şerh Ekleme Yazısı", "", &[])];
        let mut b2 = Belgeler::default();
        b2.serh_yazilari.insert(5, serh(vec![parsel("ÖRNEK", "105", "7"), parsel("YENİ KÖY", "", "1234")]));
        assert_eq!(kur2(&ev2, &[], &b2, "02.04.2026")[0].konular, vec!["DENİZLİ / PAMUKKALE / ÖRNEK / 105/7", "DENİZLİ / PAMUKKALE / YENİ KÖY / 1234"]);

        // 2) Genel yazı: kabulden sonra iki genel yazı. Okunmamışken ilki adaydır; ilki okunup konusu başka çıkınca
        //    ikincisi aday olur; ikincisi de okunup posta çeki çıkınca kesinleşir (aday değildir), konu PTT müdürlüğüdür.
        let mut ev = talep_kabul(1, "20.11.2026", "Posta Çeki Haczi Talebi, ");
        ev.push(e(4, "23.11.2026 10:00", "İcra Dairesi Genel Yazı", "", &[]));
        ev.push(e(5, "24.11.2026 11:00", "İcra Dairesi Genel Yazı", "", &[]));
        let ozet = |z: &[Zincir]| z[0].yazilar.iter().map(|y| (y.evrak_no, y.aday)).collect::<Vec<_>>();
        let mut b = Belgeler::default();
        assert_eq!(ozet(&kur2(&ev, &[], &b, "25.11.2026")), vec![(4, true)]);
        b.muzekkereler.insert(4, Muzekkere { konu: "diger", muhatap: "ÖRNEK VERGİ DAİRESİ".into(), gun: None });
        assert_eq!(ozet(&kur2(&ev, &[], &b, "25.11.2026")), vec![(5, true)]);
        b.muzekkereler.insert(5, Muzekkere { konu: "posta_ceki", muhatap: "DENİZLİ PTT MÜDÜRLÜĞÜ".into(), gun: None });
        let z = kur2(&ev, &[], &b, "25.11.2026");
        assert_eq!((ozet(&z), z[0].konular.clone(), z[0].durum), (vec![(5, false)], vec!["DENİZLİ PTT MÜDÜRLÜĞÜ".to_string()], Durum::YaziGonderildi));
        // Hiçbiri posta çeki yazısı değilse yazı yoktur: işlem bekleniyor.
        b.muzekkereler.insert(5, Muzekkere { konu: "maas", muhatap: "X".into(), gun: None });
        assert_eq!(kur2(&ev, &[], &b, "25.11.2026")[0].durum, Durum::IslemBekleniyor);

        // 3) Maaş, talepsiz: karar yazısı okununca işveren konudur.
        let ev = vec![e(9, "03.11.2026 11:00", "Haciz Karar Yazısı", "", &[])];
        let mut b = Belgeler::default();
        b.muzekkereler.insert(9, Muzekkere { konu: "maas", muhatap: "ÖRNEK İNŞAAT LTD. ŞTİ.".into(), gun: None });
        assert_eq!(kur2(&ev, &[], &b, "04.11.2026")[0].konular, vec!["ÖRNEK İNŞAAT LTD. ŞTİ."]);

        // 4) Alacak ve SGK: ekleme evrakı varsa haciz uygulanmıştır (okunmadan); okununca hedef ve haciz günü gelir.
        let ev = vec![e(7, "09.01.2026 09:00", "Dosya Alacağına Haciz Ekleme Evrakı", "", &[]), e(8, "12.11.2026 10:30", "SGK Haciz Ekleme Raporu", "", &[])];
        let z = kur2(&ev, &[], &Belgeler::default(), "20.11.2026");
        assert_eq!(z.iter().map(|x| (x.kalem, x.durum, x.islem_sonucu, x.haciz_gunu)).collect::<Vec<_>>(), vec![
            ("alacak", Durum::Tamam, None, Some(g("09.01.2026"))),
            ("sgk", Durum::Tamam, None, Some(g("12.11.2026"))),
        ]);
        let mut b = Belgeler::default();
        b.alacak_hacizleri.insert(7, AlacakHaczi { islem: "ekleme", hedefler: vec!["DENEME 2. İcra Dairesi - 2024/4567".into()], tutar: Some(100_000), zaman: an("08.01.2026 17:30") });
        b.sgk_hacizleri.insert(8, SgkHaczi { islem: "ekleme", kisi: "ÖRNEK LTD. ŞTİ.".into(), haciz_gunu: Some(g("11.11.2026")), kesinti: String::new(), tutar: None });
        let z = kur2(&ev, &[], &b, "20.11.2026");
        assert_eq!(z.iter().map(|x| (x.kalem, x.islem_sonucu, x.haciz_gunu, x.konular.clone())).collect::<Vec<_>>(), vec![
            ("alacak", Some("uygulandi"), Some(g("08.01.2026")), vec!["DENEME 2. İcra Dairesi - 2024/4567".to_string()]),
            ("sgk", Some("uygulandi"), Some(g("11.11.2026")), vec!["ÖRNEK LTD. ŞTİ.".to_string()]),
        ]);

        // 5) Banka cevabının sonucu: barkodla bağlanan cevabın sonucu tebligata yazılır. Biri bile okunmadıysa "hesap
        //    yok" denmez; biri hesap bildiriyorsa "hesap var".
        let mut ev = talep_kabul(10, "10.11.2026", "Banka Haczi Talebi, ");
        ev.push(e(12, "10.11.2026 16:00", "İcra Daireleri Haciz Tebliğ Yazısı", "", &[]));
        ev.push(e(20, "12.11.2026 10:00", "89/1 Haciz İhbarnamesi Cevabı", "mersule id = 11111111111", &[]));
        ev.push(e(21, "13.11.2026 10:00", "89/1 Haciz İhbarnamesi Cevabı", "mersule id = 22222222222", &[]));
        let d = Some(g("10.11.2026"));
        let teb = vec![t(13, "10.11.2026", "Banka", "A BANKASI", "11111111111", TebligSonucu::Edildi(d)), t(14, "10.11.2026", "Banka", "B BANKASI", "22222222222", TebligSonucu::Edildi(d))];
        let cevap = |sonuc: &'static str, tutarlar: &[i64]| crate::banka_cevabi::BankaCevabi { sonuc, tutarlar: tutarlar.to_vec(), onceki_haciz: false, dayanak: String::new() };
        let mut b = Belgeler::default();
        assert_eq!(kur2(&ev, &teb, &b, "14.11.2026")[0].islem_sonucu, None);
        b.banka_cevaplari.insert(20, cevap("yok", &[]));
        let z = kur2(&ev, &teb, &b, "14.11.2026");
        assert_eq!((z[0].durum, z[0].islem_sonucu, z[0].tebligatlar[0].cevap_sonucu, z[0].tebligatlar[1].cevap_sonucu), (Durum::Tamam, None, Some("yok"), None));
        b.banka_cevaplari.insert(21, cevap("var", &[15_000, 5_000]));
        let z = kur2(&ev, &teb, &b, "14.11.2026");
        assert_eq!((z[0].islem_sonucu, z[0].tebligatlar[1].cevap_sonucu, z[0].tebligatlar[1].cevap_tutari), (Some("hesap_var"), Some("var"), Some(20_000)));
        b.banka_cevaplari.insert(21, cevap("yok", &[]));
        assert_eq!(kur2(&ev, &teb, &b, "14.11.2026")[0].islem_sonucu, Some("hesap_yok"));

        // 6) Haciz günü: araçta mahrumiyetin eklendiği an, taşınmazda tapunun işlediği gün.
        let mut ev = talep_kabul(1, "05.01.2026", "Araç Haczi Talebi, Gayrimenkul Haczi Talebi, ");
        ev.push(e(3, "06.01.2026 10:00", "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", &[]));
        ev.push(e(4, "06.01.2026 11:00", "Taşınmaz Şerh Ekleme Yazısı", "", &[]));
        ev.push(e(5, "08.01.2026 09:00", "Taşınmaz Şerh Ekleme Cevap Evrakı", "", &[]));
        let mut b = Belgeler::default();
        assert!(kur2(&ev, &[], &b, "10.01.2026").iter().all(|x| x.haciz_gunu.is_none()), "okunmadan haciz günü yazılmaz");
        b.mahrumiyetler.insert(3, Mahrumiyet { islem: "ekleme", plakalar: vec!["34ABC123".into()], zaman: an("06.01.2026 09:58") });
        b.tapu_cevaplari.insert(5, TapuCevabi { yapildi: Some(true), yevmiye: "1".into(), gun: Some(g("07.01.2026")), tasinmazlar: Vec::new() });
        let z = kur2(&ev, &[], &b, "10.01.2026");
        assert_eq!(z.iter().map(|x| (x.kalem, x.haciz_gunu)).collect::<Vec<_>>(), vec![("arac", Some(g("06.01.2026"))), ("tasinmaz", Some(g("07.01.2026")))]);
    }

    /// Okunan belge KONUSUNA göre bağlanır (bağımsız inceleme bulgusu, 29.11.2026): araçta mahrumiyet evrakı plakasına,
    /// tapu cevabı tablosundaki parsele göre. Sıra kuralı yanlış talebi "uygulandı" / "işlenemedi" gösterebiliyordu.
    /// İstenenin yalnız bir bölümü işlendiyse durum "kısmen"dir.
    #[test]
    fn konuya_gore_baglama_ve_kismen() {
        use crate::icra_haciz_belge::{talep_coz, tensip_coz};
        let kur2 = |ev: &[Evrak], b: &Belgeler| zincir_kur(ev, &[], &HashSet::new(), b, false, g("01.12.2026"), &Tatiller::new(), &Esikler::default());
        let m = |islem: &'static str, plakalar: &[&str], z: &str| Mahrumiyet { islem, plakalar: plakalar.iter().map(|p| p.to_string()).collect(), zaman: an(z) };
        let ozet = |z: &[Zincir]| z.iter().map(|x| (x.talep_no, x.yazilar.iter().map(|y| y.evrak_no).collect::<Vec<_>>(), x.durum, x.islem_sonucu)).collect::<Vec<_>>();

        // 1) İki araç talebi (A: 34ABC123, B: 20XY456); daire yalnız B'nin aracına mahrumiyet koydu.
        let mut ev = talep_kabul(10, "02.11.2026", "Araç Haczi Talebi, ");
        ev.extend(talep_kabul(20, "04.11.2026", "Araç Haczi Talebi, "));
        ev.push(e(30, "05.11.2026 10:00", "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", &[]));
        let mut b = Belgeler::default();
        b.talepler.insert(10, talep_coz("1-34ABC123 plakalı araca HACİZ konulmasını talep ederim."));
        b.talepler.insert(20, talep_coz("1-20XY456 plakalı araca HACİZ konulmasını talep ederim."));
        // Evrak okunmadan sıra kuralı: yazısı olmayan en eski talebe (A) gider.
        assert_eq!(ozet(&kur2(&ev, &b))[0].1, vec![30]);
        b.mahrumiyetler.insert(30, m("ekleme", &["20XY456"], "05.11.2026 10:00"));
        assert_eq!(ozet(&kur2(&ev, &b)), vec![
            (Some(10), vec![], Durum::IslemBekleniyor, None),
            (Some(20), vec![30], Durum::Tamam, Some("uygulandi")),
        ]);
        // Hiçbir talebin istemediği plakaya konmuş mahrumiyet: taleplere bağlanmaz (talepsiz zincir).
        b.mahrumiyetler.insert(30, m("ekleme", &["06ZZ999"], "05.11.2026 10:00"));
        let z = kur2(&ev, &b);
        assert_eq!(z.iter().map(|x| (x.kaynak, x.yazilar.len(), x.durum)).collect::<Vec<_>>(), vec![
            ("portal", 0, Durum::IslemBekleniyor), ("portal", 0, Durum::IslemBekleniyor), ("talepsiz", 1, Durum::Tamam),
        ]);
        // Ekleyeni bilinmeyen kaldırma evrakı da ilgisiz talebe bağlanıp onu "kaldırıldı" göstermez.
        b.mahrumiyetler.insert(30, m("kaldirma", &["34ABC123"], "05.11.2026 10:00"));
        let z = kur2(&ev, &b);
        assert_eq!(z.iter().map(|x| (x.kaynak, x.durum)).collect::<Vec<_>>(), vec![
            ("portal", Durum::IslemBekleniyor), ("portal", Durum::IslemBekleniyor), ("talepsiz", Durum::Kaldirildi),
        ]);

        // 2) Tek talepte iki plaka: yalnız birine mahrumiyet kondu → kısmen; ikisine de → uygulandı. Tensip okunmuş ve
        //    ikinci plakayı reddetmişse beklenen yalnız kabul edilendir → uygulandı.
        let mut ev = talep_kabul(10, "02.11.2026", "Araç Haczi Talebi, ");
        ev.push(e(30, "05.11.2026 10:00", "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", &[]));
        let mut b = Belgeler::default();
        b.talepler.insert(10, talep_coz("1-34ABC123 plakalı araca HACİZ konulmasını, 2-20XY456 plakalı araca HACİZ konulmasını talep ederim."));
        b.mahrumiyetler.insert(30, m("ekleme", &["34ABC123"], "05.11.2026 10:00"));
        assert_eq!(ozet(&kur2(&ev, &b)), vec![(Some(10), vec![30], Durum::Kismen, Some("kismen"))]);
        b.tensipler.insert(11, tensip_coz("Dosya ve 02/11/2026 tarihli talep incelendi. 1-34ABC123 plakalı araca HACİZ konulması talebinin KABULÜNE, 2-20XY456 plakalı araca HACİZ konulması talebinin REDDİNE ARAÇ DEVREDİLMİŞTİR. İİK. 16. Maddesi uyarınca karar verildi."));
        assert_eq!(ozet(&kur2(&ev, &b)), vec![(Some(10), vec![30], Durum::Tamam, Some("uygulandi"))]);
        b.tensipler.clear();
        ev.push(e(31, "06.11.2026 10:00", "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", &[]));
        b.mahrumiyetler.insert(31, m("ekleme", &["20XY456"], "06.11.2026 10:00"));
        assert_eq!(ozet(&kur2(&ev, &b)), vec![(Some(10), vec![30, 31], Durum::Tamam, Some("uygulandi"))]);

        // 3) Taşınmaz: iki talebin birer yazısı var; B'nin cevabı ÖNCE gelir ve olumsuzdur. Cevap tablosundaki parselle
        //    B'ye bağlanır (sıra kuralı A'ya bağlar, A'yı "işlenemedi" gösterirdi).
        let mut ev = Vec::new();
        for (i, no) in [100, 110].into_iter().enumerate() {
            ev.push(e(no, &format!("27.10.2026 09:0{i}"), "Avukat Portal Haciz Talebi", "Gayrimenkul Haczi Talebi, ", &[]));
            ev.push(e(no + 1, &format!("27.10.2026 14:0{i}"), "Tensip zaptı", "Karar/Kabul", &[&format!("{EK}Gayrimenkul Haczi Talebi, ")]));
            ev.push(e(no + 2, &format!("27.10.2026 16:0{i}"), "Taşınmaz Şerh Ekleme Yazısı", "", &[]));
        }
        ev.push(e(300, "28.10.2026 10:00", "Taşınmaz Şerh Ekleme Cevap Evrakı", "", &[]));
        let mut b = Belgeler::default();
        let talep_a = talep_coz("1-DENİZLİ ilindeki, PAMUKKALE ilçesindeki, YENİKÖY mahalle/köyündeki, 1234 numaralı parsele, haciz konulmasını talep ederim.");
        let talep_b = talep_coz("1-DENİZLİ ilindeki, PAMUKKALE ilçesindeki, ÖRNEK mahalle/köyündeki, 105/7 numaralı parsele, haciz konulmasını talep ederim.");
        let (anahtar_a, anahtar_b) = (talep_a.kalemler[0].tasinmaz_anahtari().unwrap(), talep_b.kalemler[0].tasinmaz_anahtari().unwrap());
        b.talepler.insert(100, talep_a);
        b.talepler.insert(110, talep_b);
        let cevap = |yapildi: bool, tasinmazlar: &[&String]| TapuCevabi { yapildi: Some(yapildi), tasinmazlar: tasinmazlar.iter().map(|a| a.to_string()).collect(), ..Default::default() };
        let durumlar = |z: &[Zincir]| z.iter().map(|x| (x.talep_no, x.cevaplar.iter().map(|c| (c.evrak_no, c.sonuc)).collect::<Vec<_>>(), x.durum)).collect::<Vec<_>>();
        // Tablo çözülemediyse sıra kuralı (cevabı eksik en eski zincir: A).
        b.tapu_cevaplari.insert(300, cevap(false, &[]));
        assert_eq!(durumlar(&kur2(&ev, &b)), vec![
            (Some(100), vec![(300, Some("yapilamadi"))], Durum::Islenemedi),
            (Some(110), vec![], Durum::CevapBekleniyor),
        ]);
        b.tapu_cevaplari.insert(300, cevap(false, &[&anahtar_b]));
        assert_eq!(durumlar(&kur2(&ev, &b)), vec![
            (Some(100), vec![], Durum::CevapBekleniyor),
            (Some(110), vec![(300, Some("yapilamadi"))], Durum::Islenemedi),
        ]);

        // 4) Taşınmazda kısmen: aynı zincirde bir cevap olumlu, biri olumsuz; ya da iki parsel istenmiş, olumlu cevabın
        //    tablosunda yalnız biri var.
        ev.push(e(301, "29.10.2026 10:00", "Taşınmaz Şerh Ekleme Cevap Evrakı", "", &[]));
        b.tapu_cevaplari.insert(301, cevap(true, &[&anahtar_b]));
        let z = kur2(&ev, &b);
        assert_eq!((z[1].cevaplar.len(), z[1].durum, z[1].islem_sonucu), (2, Durum::Kismen, Some("kismen")));
        let mut ev = talep_kabul(100, "27.10.2026", "Gayrimenkul Haczi Talebi, ");
        ev.push(e(102, "27.10.2026 16:00", "Taşınmaz Şerh Ekleme Yazısı", "", &[]));
        ev.push(e(300, "28.10.2026 10:00", "Taşınmaz Şerh Ekleme Cevap Evrakı", "", &[]));
        let mut b = Belgeler::default();
        b.talepler.insert(100, talep_coz("1-DENİZLİ ilindeki, PAMUKKALE ilçesindeki, YENİKÖY mahalle/köyündeki, 1234 numaralı parsele, haciz konulmasını, 2-DENİZLİ ilindeki, PAMUKKALE ilçesindeki, ÖRNEK mahalle/köyündeki, 105/7 numaralı parsele, haciz konulmasını talep ederim."));
        b.tapu_cevaplari.insert(300, cevap(true, &[&anahtar_a]));
        let z = kur2(&ev, &b);
        assert_eq!((z[0].durum, z[0].islem_sonucu), (Durum::Kismen, Some("kismen")), "iki parselden biri işlendi");
        b.tapu_cevaplari.insert(300, cevap(true, &[&anahtar_a, &anahtar_b]));
        assert_eq!(kur2(&ev, &b)[0].durum, Durum::Tamam);
        // Cevabın tablosu taleple hiç eşleşmiyorsa (yazım farkı olabilir) "kısmen" denmez: eski davranış.
        b.tapu_cevaplari.insert(300, cevap(true, &[&"baska|yazim||1".to_string()]));
        assert_eq!(kur2(&ev, &b)[0].durum, Durum::Tamam);
    }

    /// Eski kayıt: tensibin ek adı kaydedilmemiş (şema 0032 öncesi). Karar "belirsiz" sayılır; "karar gecikti" denmez,
    /// yazı bağlanır, işlem gelmezse de gecikme sayılmaz.
    #[test]
    fn eki_bilinmeyen_tensip() {
        let ev = vec![
            e(1, "02.03.2026 10:00", "Avukat Portal Haciz Talebi", "Banka Haczi Talebi, ", &[]),
            e(2, "02.03.2026 15:00", "Tensip zaptı", "Karar/Kabul", &[]),
            e(3, "02.03.2026 16:00", "İcra Daireleri Haciz Tebliğ Yazısı", "", &[]),
        ];
        // Ek bilgisi "yok" denmemişse tensip eşleşmez: karar bekleniyor ve gecikmiş görünür (yanlış alarm).
        let z = kur(&ev[..2], &[], false, "20.03.2026");
        assert_eq!((z[0].durum, z[0].bekleme.as_ref().unwrap().gecikti), (Durum::KararBekleniyor, true));
        let bilinmeyen: HashSet<i32> = [2].into_iter().collect();
        let z = zincir_kur(&ev[..2], &[], &bilinmeyen, &Belgeler::default(), false, g("20.03.2026"), &Tatiller::new(), &Esikler::default());
        assert_eq!((z[0].karar, z[0].tensip_no, z[0].durum), (Some("belirsiz"), None, Durum::IslemBekleniyor));
        assert_eq!(z[0].bekleme.as_ref().map(|b| (b.ne, b.kesin, b.gecikti)), Some(("islem", false, false)));
        let z = zincir_kur(&ev, &[], &bilinmeyen, &Belgeler::default(), false, g("20.03.2026"), &Tatiller::new(), &Esikler::default());
        assert_eq!((z.len(), z[0].yazilar.len(), z[0].durum), (1, 1, Durum::TebligatBekleniyor));
        // Talepten önceki ya da çok sonraki tensip sayılmaz.
        let once: HashSet<i32> = [9].into_iter().collect();
        let mut ev2 = ev[..1].to_vec();
        ev2.push(e(9, "01.03.2026 15:00", "Tensip zaptı", "Karar/Kabul", &[]));
        assert_eq!(zincir_kur(&ev2, &[], &once, &Belgeler::default(), false, g("03.03.2026"), &Tatiller::new(), &Esikler::default())[0].durum, Durum::KararBekleniyor);
    }

    /// Yazı listede yok ama tebligat var (canlı veride maaşta 14 talebin 4'ü): tebligat kabul edilmiş talebe bağlanır.
    /// Eski bir talebin yazısı yeni talebe, yeni tebligat eski yazıya bağlanmaz.
    #[test]
    fn baglama_sinirlari() {
        let mut ev = talep_kabul(1, "01.06.2026", "Maaş Haczi Talebi, ");
        let teb = vec![t(5, "02.06.2026", "Maaş", "ÖRNEK A.Ş.", "777", TebligSonucu::Yolda)];
        let z = kur(&ev, &teb, false, "03.06.2026");
        assert_eq!((z.len(), z[0].yazilar.len(), z[0].tebligatlar.len(), z[0].durum), (1, 0, 1, Durum::TebligBekleniyor));
        // 30 günden eski kabule bağlanmaz: talepsiz zincir açılır.
        ev.push(e(9, "20.08.2026 10:00", "Haciz Karar Yazısı", "", &[]));
        let z = kur(&ev, &teb, false, "21.08.2026");
        assert_eq!(z.iter().map(|x| (x.kaynak, x.yazilar.len())).collect::<Vec<_>>(), vec![("portal", 0), ("talepsiz", 1)]);
        // İki banka talebi: her yazı ve tebligat kendi talebine.
        let mut iki = talep_kabul(10, "01.09.2026", "Banka Haczi Talebi, ");
        iki.push(e(12, "01.09.2026 16:00", "İcra Daireleri Haciz Tebliğ Yazısı", "", &[]));
        iki.extend(talep_kabul(20, "15.09.2026", "Banka Haczi Talebi, "));
        iki.push(e(22, "15.09.2026 16:00", "İcra Daireleri Banka Haciz Yazısı", "", &[]));
        let teb = vec![
            t(13, "01.09.2026", "Banka", "A BANKASI", "1", TebligSonucu::Yolda),
            t(23, "15.09.2026", "Banka", "A BANKASI", "2", TebligSonucu::Yolda),
            t(24, "16.09.2026", "Banka", "B BANKASI", "3", TebligSonucu::Yolda),
        ];
        let z = kur(&iki, &teb, false, "17.09.2026");
        assert_eq!(z.iter().map(|x| (x.talep_no, x.yazilar[0].evrak_no, x.tebligatlar.len())).collect::<Vec<_>>(), vec![(Some(10), 12, 1), (Some(20), 22, 2)]);
    }
}
