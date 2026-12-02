//! Haciz belgelerinin indirilmesi: "Haciz durumunu UYAP'tan al" (29.11.2026; plan `Desktop\süreçler\haciz talebi
//! takibi.md`, 3. aşama).
//!
//! Haciz zinciri ([`crate::icra_haciz_zincir`]) evrak LİSTESİNDEN kurulur; bazı adımlar ancak belgenin içi okununca
//! kesinleşir (kısmen kabulde hangi kalem, araçta ekleme mi kaldırma mı, tapu işledi mi, genel yazı haciz yazısı mı).
//! Bu modül:
//!   • hangi belgenin indirileceğine karar verir ([`hedef_belgeler`]; saf),
//!   • başlamadan önce kaç istek atılacağını söyler ([`tahmin`]; yalnız veritabanı),
//!   • tebligat güncellemesinin dosya adımına eklenir ([`dosya_belgeleri`]): evrak listesi tebligatlar için zaten
//!     alınmıştır, ikinci kez İSTENMEZ.
//!
//! UYAP'ı yormamak (planın kuralları; kullanıcının birinci önceliği):
//!   • evrak listesi dosya başına 1 istek (tebligatlarla ORTAK); belge indirilecekse dosya başına 1 hazırlık isteği
//!     ("Tüm Evrakı İndir" ile aynı); belge başına 1 istek;
//!   • belge yalnız GEREKİYORSA indirilir (aşağıdaki tablo) ve BİR KEZ: okunan belge `haciz_belge` kaydıyla
//!     işaretlidir; indirilip çözülemeyen de ("okunamadi"; okuyucu sürümü artınca bir kez daha denenir);
//!   • büyük taranmış cevaplar kendiliğinden indirilmez: banka cevabı yalnız kullanıcı isterse; maaş bilgisi evrakının
//!     okuyucusu yoktur (taranmış belge);
//!   • UYAP belgeyi vermezse (HTTP hatası, boş yanıt, belge yerine oturum sayfası / hata metni) içerik KAYDEDİLMEZ; yalnız
//!     DENEME sayılır (`haciz_belge` tur = "alinamadi"). Belge sonraki çalıştırmada bir kez daha denenir; iki kez
//!     alınamayan belge 30 gün istenmez (yoksa kalıcı olarak alınamayan belge her çalıştırmada yeniden istenirdi);
//!   • devre kesiciler: bir dosyada art arda [`BELGE_RET_SINIRI`] belge alınamazsa o dosyanın kalan belgeleri bu
//!     çalıştırmada istenmez; art arda [`DOSYA_RET_SINIRI`] dosyada hiçbir belge alınamazsa iş durur (UYAP belge
//!     sunmuyor ya da oturum düşmüş).
//!
//! Hangi belge ne zaman indirilir:
//!
//! | Belge | Ne zaman |
//! |---|---|
//! | Portal haciz talebi | tensibi okunmayacaksa (tek kalemli kabul, kararı henüz yok); tensip okunacaksa GEREKMEZ: kalem cümleleri tensipte aynen yazılıdır (tensip serbest metinliyse ya da okunamadıysa sonraki turda indirilir) |
//! | Tensip zaptı | ret / kısmen kabul; çok kalemli talep; talebe bağlanamamış haciz tensibi (ek adı bilinen kayıtta) |
//! | Taşıt mahrumiyet evrakı | her zaman (ekleme ile kaldırma aynı evrak türüdür) |
//! | Tapu şerh cevabı | her zaman (işlendi / işlenemedi, haciz günü) |
//! | Genel yazı (aday) | talebin kabulü kesinse (haciz yazısı mı, değil mi); kısmen kabulde tensip okunduktan sonra |
//! | Şerh yazısı (portal talebine bağlı) | yazıdan önceki 30 günde kabul edilmiş birden çok taşınmaz talebi varsa (yazı hangi talebin) |
//! | KONU belgeleri: portal talebi OLMAYAN zincirin şerh yazısı, banka haciz yazısı, haciz karar yazısı, alacak haczi evrakı, SGK raporu | yalnız "konuları da oku" seçilirse (haczin uygulanıp uygulanmadığı bunlarsız da bellidir; yalnız hangi parsel / dosya / işveren olduğunu söylerler) |
//! | Banka cevabı | yalnız "banka cevaplarını da oku" seçilirse |
//!
//! Gerçek veride (29.11.2026 yedeği; evrak listesi kayıtlı 1.166 açık dosya) okunmamış belge: zorunlu ≈ 3.900 (talep 120,
//! mahrumiyet 2.753, tapu cevabı 994 …), konu belgeleri ≈ 4.100, banka cevabı 7.965. Bu yüzden son ikisi varsayılan
//! olarak KAPALIDIR.
//!
//! Belirsiz olan indirilmez ve tahmine SAYILMAZ ("en az" sözü doğru kalsın): ek adı kaydedilmemiş (eski biçimli kayıt)
//! tensip, liste yeniden alınınca ek adıyla değerlendirilir; kararı belli olmayan talebin aday yazısı, tensip okunup
//! karar belli olunca (aynı dosyada sonraki turda) indirilir.

use std::collections::{HashMap, HashSet};

use chrono::{NaiveDate, NaiveDateTime};
use postgres::GenericClient;
use serde_json::{json, Value};

use crate::evrak_toplu;
use crate::icra_guncelle::{ag_hatasi_mi, vt, Mod, Tarama, TaramaInner, Uyap, YazilanDosya, ISTEK_ARASI_SN};
use crate::icra_haciz_evrak::{siniflandir, Evrak, Sinif};
use crate::icra_haciz_kayit as hk;
use crate::icra_haciz_zincir::{Esikler, Zincir};
use crate::icra_kayit as kayit;
use crate::icra_tebligat as teb;

/// Bir dosyada art arda bu kadar belge alınamazsa (HTTP hatası, boş yanıt, belge yerine başka içerik) o dosyanın kalan
/// belgeleri bu çalıştırmada istenmez.
pub const BELGE_RET_SINIRI: usize = 5;
/// Art arda bu kadar dosyada hiçbir belge alınamazsa iş durur (evrak listeleri geldiği hâlde UYAP belge vermiyor).
pub const DOSYA_RET_SINIRI: usize = 3;
/// Bir dosyada hedefler en çok bu kadar kez yeniden hesaplanır (okunan belge yeni ihtiyaç doğurabilir: ilk genel yazı
/// haciz yazısı değilse sıradaki aday olur).
const TUR_SINIRI: usize = 3;

/// İndirilecek belge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hedef {
    pub evrak_no: i32,
    /// Kayıt türü ([`hk::belge_turu`] kodu).
    pub tur: &'static str,
    /// İsteğe bağlı grup: `Some("konu")` | `Some("banka_cevabi")`; zorunlu belgede `None`.
    pub grup: Option<&'static str>,
}

/// Kullanıcının seçenekleri (ikisi de varsayılan kapalı: UYAP'a en az istek).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Secenek {
    /// Banka cevapları da okunsun (büyük belgeler).
    pub banka_cevabi: bool,
    /// Portal talebi olmayan hacizlerin konu belgeleri de okunsun (hangi parsel / dosya / işveren).
    pub konu: bool,
    /// Takibi kesinleşmemiş görünen ama UYAP kesinleşmesi hiç okunmamış dosyalarda kesinleşme UYAP'ta denetlensin.
    pub kesinlesme: bool,
}

impl Secenek {
    /// Her şey açık (tahminde isteğe bağlı grupları saymak için).
    pub const HEPSI: Secenek = Secenek { banka_cevabi: true, konu: true, kesinlesme: false };

    fn secili(self, grup: Option<&'static str>) -> bool {
        match grup {
            Some("konu") => self.konu,
            Some("banka_cevabi") => self.banka_cevabi,
            _ => true,
        }
    }
}

/// Belge türleri: indirme sırası ve arayüzdeki adları.
pub const TURLER: [(&str, &str); 10] = [
    ("talep", "haciz talebi"),
    ("tensip", "tensip zaptı"),
    ("mahrumiyet", "taşıt mahrumiyet evrakı"),
    ("tapu_cevap", "tapu cevabı"),
    ("muzekkere", "haciz müzekkeresi / genel yazı"),
    ("serh_yazisi", "şerh yazısı"),
    ("yazi", "banka haciz yazısı"),
    ("alacak", "alacak haczi evrakı"),
    ("sgk", "SGK haciz raporu"),
    ("banka_cevap", "banka cevabı"),
];

fn tur_adi(tur: &str) -> &'static str {
    TURLER.iter().find(|(k, _)| *k == tur).map_or("belge", |(_, ad)| ad)
}

fn tur_sirasi(tur: &str) -> usize {
    TURLER.iter().position(|(k, _)| *k == tur).unwrap_or(TURLER.len())
}

/// Dosyanın indirilecek belgeleri (kurallar modül açıklamasındaki tabloda). `k`: kayıtlı evrak listesi, o listeden kurulan
/// zincirler, ek adı kaydedilmemiş tensipler (eski biçimli kayıt; indirilmez) ve kalem cümlesi çıkmış tensipler;
/// `okunmus`: belgesi zaten okunmuş (ya da denenip vazgeçilmiş) evrak numaraları. Sıra: tür önceliği (talep, tensip, …),
/// tür içinde yeniden eskiye.
pub(crate) fn hedef_belgeler(k: &hk::Kurulan, okunmus: &HashSet<i32>, secenek: Secenek, bag_gun: i64) -> Vec<Hedef> {
    let (evraklar, zincirler, ek_bilinmeyen): (&[Evrak], &[Zincir], &HashSet<i32>) = (&k.evraklar, &k.zincirler, &k.ek_bilinmeyen);
    let tur_kodu: HashMap<i32, &'static str> = evraklar.iter().filter_map(|e| Some((e.no, hk::belge_turu(&e.tur)?))).collect();
    let tarih: HashMap<i32, Option<NaiveDateTime>> = evraklar.iter().map(|e| (e.no, e.tarih)).collect();
    let mut secilen: Vec<Hedef> = Vec::new();
    // Evrakın türü listeden; okuyucusu olmayan tür (maaş bilgisi evrakı, kaldırma yazıları …) indirilmez.
    let mut ekle = |no: i32, beklenen: Option<&'static str>, grup: Option<&'static str>| {
        let Some(tur) = tur_kodu.get(&no).copied().filter(|t| beklenen.is_none_or(|b| b == *t)) else { return };
        if secenek.secili(grup) && !okunmus.contains(&no) && !secilen.iter().any(|h| h.evrak_no == no) {
            secilen.push(Hedef { evrak_no: no, tur, grup });
        }
    };
    // Talep başına kalem (zincir) sayısı.
    let mut kalem_sayisi: HashMap<i32, usize> = HashMap::new();
    for z in zincirler.iter().filter(|z| z.kaynak == "portal") {
        *kalem_sayisi.entry(z.talep_no.unwrap_or(0)).or_default() += 1;
    }
    // Bir şerh yazısının bağlanabileceği taşınmaz talebi sayısı: yazıdan önceki `bag_gun` günde kabul edilmiş olanlar.
    // Birden çoksa yazının hangi talebe ait olduğu ancak okununca belli olur.
    let tasinmaz_adayi = |yazi_gunu: Option<NaiveDate>| {
        zincirler
            .iter()
            .filter(|o| o.kaynak == "portal" && o.kalem == "tasinmaz" && !matches!(o.karar, None | Some("ret")))
            .filter(|o| match (yazi_gunu, o.karar_tarihi.map(|t| t.date())) {
                (Some(g), Some(karar)) => karar <= g && (g - karar).num_days() <= bag_gun,
                _ => true,
            })
            .count()
    };
    for z in zincirler {
        let portal = z.kaynak == "portal";
        if portal {
            let cok_kalemli = kalem_sayisi.get(&z.talep_no.unwrap_or(0)).copied().unwrap_or(0) > 1;
            let tensip = z.tensip_no.filter(|_| cok_kalemli || matches!(z.karar, Some("ret" | "kismen")));
            // Talep: tensip okunacaksa gerekmez (kalem cümleleri tensipte aynen yazılı; 1 istek az). Tensip denenmiş ama
            // kalem cümlesi çıkmamışsa (serbest metin, okunamadı, alınamadı) kalemler talepten okunur.
            let talep_gerekli = match tensip {
                None => true,
                Some(n) => okunmus.contains(&n) && !k.kalemli_tensipler.contains(&n),
            };
            if let Some(n) = z.talep_no.filter(|_| talep_gerekli) {
                ekle(n, Some("talep"), None);
            }
            if let Some(n) = tensip {
                ekle(n, Some("tensip"), None);
            }
        }
        // Aday yazı: talebin kabulü kesinse okunur. Kısmen kabulde kalemin kabul edilip edilmediği tensip okununca belli
        // olur (tensip bu turda indirilir; aday sonraki turda değerlendirilir); "belirsiz" kararda hiç.
        let kabul_kesin = matches!(z.karar, Some("kabul" | "resen")) || (z.karar == Some("kismen") && z.tensip_no.is_some_and(|n| okunmus.contains(&n)));
        for y in &z.yazilar {
            // Gerekli mi ve hangi grupta (None: zorunlu).
            let gerek: Option<Option<&'static str>> = match tur_kodu.get(&y.evrak_no).copied() {
                Some("mahrumiyet") => Some(None),
                Some("muzekkere") if y.aday => kabul_kesin.then_some(None),
                // Portal talebine bağlı şerh yazısı: konu talepten bilinir; yalnız hangi yazının hangi talebe ait olduğu
                // belirsizse (yazıdan önceki günlerde kabul edilmiş birden çok taşınmaz talebi).
                Some("serh_yazisi") if portal => (tasinmaz_adayi(y.tarih.map(|t| t.date())) > 1).then_some(None),
                // Portal talebi olmayan zincir: konu yalnız bu belgelerden öğrenilir (isteğe bağlı).
                Some("serh_yazisi" | "muzekkere" | "yazi" | "alacak" | "sgk") if !portal => Some(Some("konu")),
                _ => None,
            };
            if let Some(grup) = gerek {
                ekle(y.evrak_no, None, grup);
            }
        }
        match z.kalem {
            "tasinmaz" => z.cevaplar.iter().for_each(|c| ekle(c.evrak_no, Some("tapu_cevap"), None)),
            "banka" => {
                z.tebligatlar.iter().filter_map(|t| t.cevap_no).chain(z.cevaplar.iter().map(|c| c.evrak_no)).for_each(|n| ekle(n, Some("banka_cevap"), Some("banka_cevabi")));
            }
            _ => {}
        }
    }
    // Talebe bağlanamamış tensip: kararı bulunamayan (ya da "belirsiz") bir portal talebinden sonraki `bag_gun` gün
    // içindeyse ve eki başka türde bir talebi göstermiyorsa okunur (metnindeki "… tarihli talep" ile bağlanır).
    let bagli: HashSet<i32> = zincirler.iter().filter_map(|z| z.tensip_no).collect();
    let kararsiz: Vec<NaiveDate> = zincirler
        .iter()
        .filter(|z| z.kaynak == "portal" && matches!(z.karar, None | Some("belirsiz")))
        .filter_map(|z| z.talep_tarihi.map(|t| t.date()))
        .collect();
    if !kararsiz.is_empty() {
        for e in evraklar.iter().filter(|e| !bagli.contains(&e.no) && !ek_bilinmeyen.contains(&e.no)) {
            let Some(g) = e.tarih.map(|t| t.date()) else { continue };
            let aday = matches!(siniflandir(&e.tur, &e.aciklama, &e.ekler), Some(Sinif::Tensip { haciz, ref talep_turu, .. }) if haciz || talep_turu.is_empty());
            if aday && kararsiz.iter().any(|t| g >= *t && (g - *t).num_days() <= bag_gun) {
                ekle(e.no, Some("tensip"), None);
            }
        }
    }
    secilen.sort_by_key(|h| (tur_sirasi(h.tur), std::cmp::Reverse(tarih.get(&h.evrak_no).copied().flatten()), std::cmp::Reverse(h.evrak_no)));
    secilen
}

/// Bir dosyanın indirilecek belgeleri, KAYITLI evrak listesinden (evrak kimlikleri taze listeden eşlenir).
pub fn dosya_hedefleri<C: GenericClient>(c: &mut C, dosya: i64, secenek: Secenek, bugun: NaiveDate) -> Result<Vec<Hedef>, String> {
    let kurulan = hk::zincirleri_kur(c, Some(vec![dosya]), bugun)?;
    let Some(k) = kurulan.get(&dosya) else { return Ok(Vec::new()) };
    let okunmus = hk::okunmus_evraklar(c, dosya)?;
    Ok(hedef_belgeler(k, &okunmus, secenek, Esikler::default().bag_gun))
}

/// "Haciz durumunu UYAP'tan al" başlamadan önceki tahmin (uç: `haciz_istek`): yalnız veritabanına bakar. Tebligat işinin
/// tahminine ([`crate::icra_guncelle::tebligat_tahmini`]: dosyayı bulma + dosya başına evrak listesi + PTT) şunları ekler:
///   • `belge`: KAYITLI evrak listelerine göre indirilecek belge sayısı; `turler`: türe göre dağılımı;
///   • `hazirlik`: belge indirilecek dosya sayısı (dosya başına 1 hazırlık isteği);
///   • `listesiz`: evrak listesi hiç alınmamış dosya (belge sayısı liste alınınca belli olur);
///   • `banka_cevabi` / `konu`: okunmamış banka cevabı ve konu belgesi sayısı (seçenekleri kapalıyken `belge`ye dahil DEĞİL);
///   • `istek` / `sure_sn`: EN AZ değerler (yeni gelen evrak ve yeni tebligat zarfları önceden bilinemez).
///
/// Kullanıcı kararları 29.11.2026: takibi itirazlı, durdurulmuş ya da kesinleşmemiş dosyaya istek atılmaz
/// (`icra_sorgu_liste::dosya_kapsami`; Sorgu sekmesiyle aynı kural). Belge sayıları KESİNLEŞMİŞ dosyalar içindir.
///   • `secilen`: verilen dosya sayısı; `dosya`: evrak listesi alınacak (kesinleşmiş) dosya;
///   • `kapsam_disi`: {toplam, kesinlesmemis, durmus, diger}: kesinleşmiş olmayan bütün seçili dosyalar;
///   • `denetlenebilir`: bunlardan UYAP kesinleşmesi hiç okunmamış olanlar; `secenek.kesinlesme` açıksa hepsi
///     `denetlenecek`tir: UYAP'ta bulunur ve kesinleşmeleri okunur (dosya başına 1 istek, `istek`e dahil). Kesinleşmiş
///     çıkan dosyanın evrak listesi ve belgeleri ayrıca istenir (sayısı önceden bilinemez);
///   • `islenecek`: UYAP'a istek atılacak dosya = `dosya` + `denetlenecek`.
pub fn tahmin<C: GenericClient>(c: &mut C, secilen: &[i64], secenek: Secenek, bugun: NaiveDate) -> Result<Value, String> {
    let kapsam = crate::icra_sorgu_liste::dosya_kapsami(c, secilen, bugun)?;
    let dosyalar: &[i64] = &kapsam.kapsamda;
    let denetlenecek: &[i64] = if secenek.kesinlesme { &kapsam.denetlenebilir } else { &[] };
    let islenecek: Vec<i64> = dosyalar.iter().chain(denetlenecek.iter()).copied().collect();
    // Bulma ve dosya başına bir istek (kesinleşmişte evrak listesi, denetlenecekte kesinleşen borçlular) hepsi için.
    let mut v = crate::icra_guncelle::tebligat_tahmini(c, &islenecek)?;
    let kurulan = hk::zincirleri_kur(c, Some(dosyalar.to_vec()), bugun)?;
    let okunmus = hk::okunmus_toplu(c, dosyalar)?;
    let (bos, bag_gun) = (HashSet::new(), Esikler::default().bag_gun);
    let (mut belge, mut hazirlik, mut banka_cevabi, mut konu) = (0i64, 0i64, 0i64, 0i64);
    let mut adetler: HashMap<&'static str, i64> = HashMap::new();
    for (d, k) in &kurulan {
        let hepsi = hedef_belgeler(k, okunmus.get(d).unwrap_or(&bos), Secenek::HEPSI, bag_gun);
        banka_cevabi += hepsi.iter().filter(|h| h.grup == Some("banka_cevabi")).count() as i64;
        konu += hepsi.iter().filter(|h| h.grup == Some("konu")).count() as i64;
        let secili: Vec<&Hedef> = hepsi.iter().filter(|h| secenek.secili(h.grup)).collect();
        if !secili.is_empty() {
            hazirlik += 1;
        }
        belge += secili.len() as i64;
        for h in secili {
            *adetler.entry(h.tur).or_default() += 1;
        }
    }
    let dosya = dosyalar.len() as i64;
    let ek = hazirlik + belge;
    let istek = v["istek"].as_i64().unwrap_or(0) + ek;
    let sure_sn = v["sure_sn"].as_i64().unwrap_or(0) + (ek as f64 * ISTEK_ARASI_SN).round() as i64;
    let turler: Vec<Value> = TURLER.iter().filter_map(|(kod, ad)| adetler.get(kod).map(|n| json!({"tur": kod, "ad": ad, "adet": n}))).collect();
    let ekler = json!({
        "listeli": kurulan.len(), "listesiz": (dosya - kurulan.len() as i64).max(0), "hazirlik": hazirlik, "belge": belge, "turler": turler,
        "banka_cevabi": banka_cevabi, "banka_cevabi_secili": secenek.banka_cevabi, "konu": konu, "konu_secili": secenek.konu,
        "istek": istek, "sure_sn": sure_sn, "secilen": secilen.len(), "kapsam_disi": kapsam.json(),
        "dosya": dosya, "islenecek": islenecek.len(), "denetlenebilir": kapsam.denetlenebilir.len(),
        "denetlenecek": denetlenecek.len(), "kesinlesme_secili": secenek.kesinlesme,
    });
    if let (Some(a), Value::Object(b)) = (v.as_object_mut(), ekler) {
        a.extend(b);
    }
    Ok(v)
}

/// UYAP'ın verdiği içerik bir belge mi: PDF (imza ilk 1 KB içinde; başında önek olabilir), UDF / paket (zip), düz XML
/// UDF, görüntü, RTF. Oturum sayfası (HTML), hata metni ve JSON belge DEĞİLDİR: içerik olarak kaydedilmez, deneme
/// sayılır ([`hk::belge_alinamadi_kaydet`]).
pub fn belge_mi(bayt: &[u8]) -> bool {
    const IMZALAR: [&[u8]; 7] = [b"PK\x03\x04", b"II*\0", b"MM\0*", &[0xFF, 0xD8, 0xFF], &[0x89, b'P', b'N', b'G'], b"GIF8", b"{\\rtf"];
    if IMZALAR.iter().any(|i| bayt.starts_with(i)) {
        return true;
    }
    let bas = &bayt[..bayt.len().min(1024)];
    if bas.windows(4).any(|w| w == b"%PDF") {
        return true;
    }
    let k = String::from_utf8_lossy(bas).to_lowercase();
    !k.contains("<html") && !k.contains("<!doctype") && (k.contains("<template") || k.contains("<content"))
}

/// Taze evrak listesinden: evrak numarası → (evrak kimliği, ekler: (ad, kimlik)). Düzleştirilmiş listedeki ek satırlarının
/// numarası sayı değildir ("12-ek1"); yalnız asıl evraklar girer.
pub(crate) fn kimlik_haritasi(evraklar: &[Value]) -> HashMap<i32, (String, Vec<(String, String)>)> {
    evraklar
        .iter()
        .filter_map(|e| {
            let no = kayit::birim_evrak_no(e)?;
            let ekler = e
                .get("ekEvrakListesi")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter(|k| k.is_object()).map(|k| (teb::metin(k, "ekTuru").trim().to_string(), teb::metin(k, "evrakId"))).collect())
                .unwrap_or_default();
            Some((no, (teb::metin(e, "evrakId"), ekler)))
        })
        .collect()
}

/// İndirilecek belgenin UYAP kimliği: evrakın kendisi; banka cevabında cevabı taşıyan ek
/// ([`crate::banka_cevabi::cevap_belgesi`]: `.pdf` / `.eyp` eki; yoksa ana evrak).
fn belge_kimligi(h: &Hedef, harita: &HashMap<i32, (String, Vec<(String, String)>)>) -> Option<String> {
    let (ana, ekler) = harita.get(&h.evrak_no)?;
    let kimlik = if h.tur == "banka_cevap" {
        let adlar: Vec<&str> = ekler.iter().map(|(ad, _)| ad.as_str()).collect();
        match crate::banka_cevabi::cevap_belgesi(&adlar) {
            Some(i) => ekler[i].1.clone(),
            None => ana.clone(),
        }
    } else {
        ana.clone()
    };
    (!kimlik.is_empty()).then_some(kimlik)
}

/// Bu iş haciz belgelerini de indiriyor mu.
pub(crate) fn haciz_isi(g: &TaramaInner) -> bool {
    g.mod_ == Mod::Haciz || (g.mod_ == Mod::Dosya && g.dosya_haciz)
}

/// Bir dosyanın haciz belgeleri. Evrak listesi alınmış ve KAYDEDİLMİŞ olmalıdır (tebligat adımı kaydeder); `evraklar`
/// o taze listedir (evrak kimlikleri için). Zincir kayıtlı veriden kurulur, gereken belgeler indirilip okunur; içerik
/// `haciz_belge`ye yazılır (belgenin kendisi saklanmaz). Zincir, işin sonundaki hesapta yenilenir.
///
/// `ardisik`: art arda ağ hatası sayacı (tebligat adımıyla ortak). `dosya_ret`: art arda, hiçbir belgesi alınamayan dosya
/// sayısı ([`DOSYA_RET_SINIRI`]).
pub(crate) async fn dosya_belgeleri<U: Uyap>(
    t: &Tarama,
    u: &U,
    (dosya, uyap_id, etiket): &YazilanDosya,
    evraklar: &[Value],
    ardisik: &mut usize,
    dosya_ret: &mut usize,
) -> Result<(), String> {
    let dosya = *dosya;
    let secenek = {
        let g = t.inner.lock().unwrap();
        Secenek { banka_cevabi: g.kapsam.banka_cevabi, konu: g.kapsam.haciz_konu, kesinlesme: g.kapsam.haciz_kesinlesme }
    };
    let bugun = chrono::Local::now().date_naive();
    let harita = kimlik_haritasi(evraklar);
    let mut denenen: HashSet<i32> = HashSet::new();
    let (mut hazir, mut basarili, mut basarisiz, mut art_arda) = (false, 0usize, 0usize, 0usize);
    'turlar: for tur_no in 0..TUR_SINIRI {
        let (hedefler, vazgecilen) = vt(move |c| {
            let hedefler = dosya_hedefleri(c, dosya, secenek, bugun)?;
            Ok((hedefler, if tur_no == 0 { hk::vazgecilen_sayisi(c, dosya)? } else { 0 }))
        })
        .await?;
        if tur_no == 0 {
            let mut g = t.inner.lock().unwrap();
            g.hz_hedef_dosya += 1;
            g.hz_vazgecilen += vazgecilen.max(0) as usize;
        }
        let hedefler: Vec<Hedef> = hedefler.into_iter().filter(|h| denenen.insert(h.evrak_no)).collect();
        if hedefler.is_empty() {
            break;
        }
        let mut kalan = hedefler.len();
        for h in hedefler {
            t.ind.iptal_kontrol()?;
            kalan -= 1;
            // Kayıtlı listede olup taze listede olmayan evrak (silinmiş): atlanır.
            let Some(evrak_id) = belge_kimligi(&h, &harita) else { continue };
            t.mesaj_yaz(format!("{etiket}: {} okunuyor (evrak {})…", tur_adi(h.tur), h.evrak_no));
            if !hazir {
                // Belge görüntüleyicinin hazırlık isteği: dosya başına bir kez.
                if let Err(e) = u.post(evrak_toplu::DOC_VIEWER_HAZIRLIK, json!({"dosyaId": uyap_id})).await {
                    // Bu dosyanın belgeleri bu çalıştırmada istenemedi (deneme sayılmaz; sonra yeniden).
                    t.inner.lock().unwrap().hz_alinamayan += kalan + 1;
                    ag_hatasi_mi(&e, t, etiket, ardisik)?;
                    break 'turlar;
                }
                hazir = true;
            }
            let (no, tur) = (h.evrak_no, h.tur);
            let params = HashMap::from([("evrakId".to_string(), evrak_id), ("dosyaId".to_string(), uyap_id.clone())]);
            match u.indir(evrak_toplu::EVRAK_ICERIK, params).await {
                Ok((st, bayt)) if st < 400 && belge_mi(&bayt) => {
                    (*ardisik, art_arda) = (0, 0);
                    basarili += 1;
                    let yazilan = vt(move |c| hk::belge_kaydet(c, dosya, no, tur, &bayt)).await?;
                    let mut g = t.inner.lock().unwrap();
                    g.hz_belge += 1;
                    if yazilan == "okunamadi" {
                        g.hz_okunamayan += 1;
                        g.uyarilar.push(format!("{etiket} evrak {no}: {} indirildi ama içeriği çözülemedi (yeniden indirilmeyecek)", tur_adi(tur)));
                    } else {
                        g.hz_okunan += 1;
                    }
                }
                Ok((st, bayt)) => {
                    *ardisik = 0;
                    let neden = if st >= 400 {
                        format!("HTTP {st}")
                    } else if bayt.is_empty() {
                        "boş yanıt".to_string()
                    } else {
                        "UYAP belge yerine başka içerik verdi".to_string()
                    };
                    // Deneme sayılır: iki kez alınamayan belge 30 gün yeniden istenmez.
                    let neden2 = neden.clone();
                    let deneme = vt(move |c| hk::belge_alinamadi_kaydet(c, dosya, no, tur, &neden2)).await?;
                    let ek = if deneme >= hk::DENEME_SINIRI { format!("; {deneme}. deneme: {} gün yeniden istenmeyecek", hk::VAZGECME_GUN) } else { String::new() };
                    t.uyari(format!("{etiket} evrak {no}: {} alınamadı ({neden}){ek}", tur_adi(tur)));
                    t.inner.lock().unwrap().hz_alinamayan += 1;
                    (basarisiz, art_arda) = (basarisiz + 1, art_arda + 1);
                    if art_arda >= BELGE_RET_SINIRI {
                        if kalan > 0 {
                            t.uyari(format!("{etiket}: art arda {art_arda} belge alınamadı; bu dosyanın kalan {kalan} belgesi bu çalıştırmada istenmedi"));
                            t.inner.lock().unwrap().hz_alinamayan += kalan;
                        }
                        break 'turlar;
                    }
                }
                Err(e) => {
                    t.inner.lock().unwrap().hz_alinamayan += 1;
                    basarisiz += 1;
                    ag_hatasi_mi(&e, t, etiket, ardisik)?;
                }
            }
        }
    }
    // Evrak listesi geldiği hâlde art arda dosyalarda hiçbir belge alınamıyorsa UYAP belge sunmuyordur: iş durur.
    if basarili > 0 {
        *dosya_ret = 0;
    } else if basarisiz > 0 {
        *dosya_ret += 1;
        if *dosya_ret >= DOSYA_RET_SINIRI {
            return Err(format!(
                "UYAP art arda {dosya_ret} dosyada hiçbir haciz belgesini vermedi. UYAP belge sunmuyor ya da oturum düşmüş olabilir: \
                 daha sonra aynı düğmeyle devam edin (okunan belgeler yeniden indirilmez; {} kez alınamayan belge {} gün istenmez).",
                hk::DENEME_SINIRI,
                hk::VAZGECME_GUN
            ));
        }
    }
    Ok(())
}

/// Rapor satırları (iş haciz belgelerini indirmediyse ya da hiçbir dosyanın belge hesabı yapılamadıysa boş).
/// "Kesinleşmeyi UYAP'ta denetle" (kullanıcı kararı 29.11.2026: iş dosyayı UYAP'tan alırken kesinleşmeyi orada
/// denetleyebilir). Kesinleşmesi UYAP'tan hiç okunmamış dosyalarda (`TaramaInner::hz_denetlenecek`) kesinleşen borçlular
/// okunur (dosya başına 1 istek) ve yalnız kesinleşmiş çıkan dosyalarla sürülür; ötekilere başka istek atılmaz
/// (listelerde "kesinleşmemiş" görünmeyi sürdürürler: kullanıcı kesinleştirmeyi denetler).
pub(crate) async fn kesinlesmeyi_denetle<U: Uyap>(t: &Tarama, u: &U, dosyalar: Vec<YazilanDosya>) -> Result<Vec<YazilanDosya>, String> {
    let denetlenecek = t.inner.lock().unwrap().hz_denetlenecek.clone();
    if denetlenecek.is_empty() {
        return Ok(dosyalar);
    }
    let (adaylar, hazir): (Vec<YazilanDosya>, Vec<YazilanDosya>) = dosyalar.into_iter().partition(|x| denetlenecek.contains(&x.0));
    let idler: Vec<i64> = adaylar.iter().map(|x| x.0).collect();
    crate::icra_kesinlestirme::kesinlesme_oku(t, u, adaylar.clone()).await?;
    let k = vt(move |c| crate::icra_sorgu_liste::dosya_kapsami(c, &idler, chrono::Local::now().date_naive())).await?;
    let gecen: HashSet<i64> = k.kapsamda.iter().copied().collect();
    {
        let mut g = t.inner.lock().unwrap();
        g.hz_denetlenen = adaylar.len();
        g.hz_kesinlesen = gecen.len();
    }
    Ok(hazir.into_iter().chain(adaylar.into_iter().filter(|x| gecen.contains(&x.0))).collect())
}

/// Seçildiği hâlde istek atılmayan dosyaların ve kesinleşme denetiminin rapor satırları.
pub(crate) fn kapsam_satirlari(g: &TaramaInner) -> Vec<String> {
    let mut s = Vec::new();
    if g.hz_kapsam_disi > 0 {
        s.push(format!(
            "İstek atılmayan dosyalar: seçilenlerden {} tanesi ({}). Listelerde görünürler; kesinleştirmeyi denetleyin.",
            g.hz_kapsam_disi, g.hz_kapsam_notu
        ));
    }
    if g.hz_denetlenen > 0 {
        s.push(format!(
            "Kesinleşme denetimi: {} dosyada kesinleşme UYAP'tan okundu; {} dosya kesinleşmiş (haciz durumu alındı), {} dosya kesinleşmemiş (başka istek atılmadı).",
            g.hz_denetlenen,
            g.hz_kesinlesen,
            g.hz_denetlenen - g.hz_kesinlesen
        ));
    }
    s
}

pub(crate) fn rapor_satirlari(g: &TaramaInner) -> Vec<String> {
    if !haciz_isi(g) {
        return Vec::new();
    }
    let mut s = kapsam_satirlari(g);
    if g.hz_hedef_dosya == 0 {
        return s;
    }
    s.push(if g.hz_belge + g.hz_alinamayan == 0 {
        format!("Haciz belgeleri: {} dosyada indirilecek yeni belge yok (gerekenler daha önce okunmuş).", g.hz_hedef_dosya)
    } else {
        format!("Haciz belgeleri: {} belge indirildi, {} belgenin içeriği okundu.", g.hz_belge, g.hz_okunan)
    });
    if g.hz_okunamayan > 0 {
        s.push(format!("⚠️ {} belge indirildi ama içeriği çözülemedi (yeniden indirilmez).", g.hz_okunamayan));
    }
    if g.hz_alinamayan > 0 {
        s.push(format!(
            "⚠️ {} belge UYAP'tan alınamadı (sonraki çalıştırmada yeniden denenir; {} kez alınamayan belge {} gün istenmez).",
            g.hz_alinamayan,
            hk::DENEME_SINIRI,
            hk::VAZGECME_GUN
        ));
    }
    if g.hz_vazgecilen > 0 {
        s.push(format!("{} belge daha önce {} kez alınamadığı için bu sefer istenmedi.", g.hz_vazgecilen, hk::DENEME_SINIRI));
    }
    s
}

/// `Mod::Haciz` bitiş mesajı.
pub(crate) fn bitis_mesaji(g: &TaramaInner) -> String {
    if g.hz_kapsam_disi > 0 && g.kapsam.dosyalar.as_ref().is_some_and(|d| d.is_empty()) {
        return format!("Seçilen {} dosyanın hiçbirine istek atılmadı ({}).", g.hz_kapsam_disi, g.hz_kapsam_notu);
    }
    let mut m = format!(
        "Tamamlandı: {} dosyanın evrak listesi alındı; {} haciz belgesi okundu, {} tebligat yazıldı ({} yeni)",
        g.teb_dosya, g.hz_okunan, g.teb_yazilan, g.teb_yeni
    );
    if g.hz_okunamayan + g.hz_alinamayan > 0 {
        m.push_str(&format!(" ⚠️ {} belge okunamadı / alınamadı (ayrıntı raporda)", g.hz_okunamayan + g.hz_alinamayan));
    }
    if g.hz_denetlenen > 0 {
        m.push_str(&format!("; kesinleşmesi denetlenen {} dosyanın {} tanesi kesinleşmiş", g.hz_denetlenen, g.hz_kesinlesen));
    }
    if g.hz_kapsam_disi > 0 {
        m.push_str(&format!("; {} dosyaya istek atılmadı (kesinleşmemiş / itirazlı / durdurulmuş)", g.hz_kapsam_disi));
    }
    m + "."
}

/// Gerçek veritabanı üzerinde sahte UYAP ile senaryo; `veritabani::tests::uctan_uca` içinden çağrılır.
#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client) {
    use crate::icra_guncelle::{akis, Kapsam, SahteUyap, ARAMA, DOSYA_AYRINTI};
    use crate::icra_veri::{dosya_kunyesi_kaydet, YargiTuru};
    use std::sync::Arc;
    const ICERIK: &str = "GET view_document_brd.uyap";
    const EK: &str = "Kararla İlişkili Tensip - Genel Haciz Talebi-";
    let sessiz = |_: &str| {};
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let bugun = NaiveDate::from_ymd_opt(2026, 11, 20).unwrap();
    let kunye = |no: &str, did: &str| {
        json!({"dosyaId": did, "dosyaNo": no, "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaTurKod": 35, "dosyaTur": "İcra Dosyası",
               "birimAdi": "Haciz İndirme Denemesi İcra Dairesi", "birimId": 98452, "dosyaAcilisTarihi": "01.10.2026"})
    };
    let taraflar = [json!({"adi": "ÖRNEK BANKASI A.Ş.", "rol": "Alacaklı", "kisiKurum": "Kurum"}), json!({"adi": "İNDİRME DENEME", "rol": "Borçlu", "kisiKurum": "Kişi"})];
    let (h1, _) = dosya_kunyesi_kaydet(c, &kunye("2026/971", "hi-eski-1"), Some(YargiTuru::Icra.kod())).unwrap();
    let (h2, _) = dosya_kunyesi_kaydet(c, &kunye("2026/972", "hi-eski-2"), Some(YargiTuru::Icra.kod())).unwrap();
    // Birer mahrumiyet evrakı olan üç dosya (iş düzeyindeki devre kesici için).
    let ucler: Vec<i64> = (973..=975).map(|n| dosya_kunyesi_kaydet(c, &kunye(&format!("2026/{n}"), &format!("hi-eski-{n}")), Some(YargiTuru::Icra.kod())).unwrap().0).collect();
    // Kapsam (kullanıcı kararı 29.11.2026): alacaklının vekiliyiz ve borçlunun takibi UYAP'ta kesinleşmiş.
    let kapsama_al = |c: &mut postgres::Client, d: i64, uyap: Option<bool>, durum: &str| {
        kayit::dosya_taraf_kaydet(c, d, &taraflar, &sessiz).unwrap();
        c.execute("UPDATE dosya_taraf SET bizim_vekil = true WHERE dosya_id = $1 AND rol = 'alacakli'", &[&d]).unwrap();
        c.execute("UPDATE dosya_taraf SET uyap_kesinlesti = $2, kesinlesme_durumu = $3 WHERE dosya_id = $1 AND rol = 'borclu'", &[&d, &uyap, &durum]).unwrap();
    };
    for d in [h1, h2].into_iter().chain(ucler.iter().copied()) {
        kapsama_al(c, d, Some(true), "kesinlesti");
    }
    // Belgeler: UDF (talep, tensip), UYAP'ın küçük PDF'i (mahrumiyet, tapu cevabı), banka cevabı (yazı tipli PDF).
    let udf = |alan: &str, deger: &str| {
        crate::udf_oku::deneme_udf(&format!(
            "<template format_id=\"1.7\"><content><![CDATA[{alan}]]></content><elements><field fieldName=\"{alan}\" startOffset=\"0\" length=\"{}\"/></elements><data><{alan}><![CDATA[{deger}]]></{alan}></data></template>",
            alan.len()
        ))
    };
    let kaba_pdf = |metin: &str| {
        use std::io::Write as _;
        let mut sikistir = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        sikistir.write_all(format!("BT ({metin}) Tj ET").as_bytes()).unwrap();
        let mut p = b"%PDF-1.4\n1 0 obj\n<< /Length 0 /Filter /FlateDecode >>\nstream\n".to_vec();
        p.extend(sikistir.finish().unwrap());
        p.extend_from_slice(b"\nendstream\nendobj\n");
        p
    };
    let belgeler: HashMap<&'static str, Vec<u8>> = HashMap::from([
        ("e1", udf("talepAciklama", "1-34ABC123 plakalı araca HACİZ konulmasını, 2-DENİZLİ ilindeki, PAMUKKALE ilçesindeki, ÖRNEK mahalle/köyündeki, 1234 numaralı parsele, haciz konulmasını talep ederim.")),
        ("e2", udf("kararAciklama", "Dosya ve 02/11/2026 tarihli talep incelendi. 1-34ABC123 plakalı araca HACİZ konulması talebinin KABULÜNE, 2-DENİZLİ ilindeki, PAMUKKALE ilçesindeki, ÖRNEK mahalle/köyündeki, 1234 numaralı parsele, haciz konulması talebinin KABULÜNE İİK. 16. Maddesi uyarınca karar verildi.")),
        ("e3", kaba_pdf("Plakalar: 34ABC123 UYAP - TNB entegrasyonu kapsaminda mahrumiyet eklenmistir. Tarih: 03/11/2026 10:00")),
        ("e5", kaba_pdf("04/11/2026 Yevmiye No: 4321 Icrai Haciz Tesisi islemi yukaridaki tarih ve yevmiye numarasi ile yapilmistir.")),
        ("e6b", crate::pdf_metin::deneme_pdf(&["Sayin Mudurluk,", "Ilgi yaziniz incelenmis olup borclunun bankamiz nezdinde hak ve alacagi yoktur."])),
        ("e21", kaba_pdf("Plakalar: 35AB123 UYAP - TNB entegrasyonu kapsaminda mahrumiyet eklenmistir. Tarih: 01/10/2026 10:00")),
    ]);
    let belgeler = Arc::new(belgeler);
    let satir = |no: i32, tur: &str, aciklama: &str, zaman: &str, ekler: Value| {
        json!({"birimEvrakNo": no, "evrakId": format!("e{no}"), "tur": tur, "aciklama": aciklama, "tip": "DOSYA", "onaylandigiTarih": zaman, "ekEvrakListesi": ekler})
    };
    let kalemler = "Araç Haczi Talebi, Gayrimenkul Haczi Talebi, ";
    let liste1 = json!({"pageTotal": 1, "tumEvraklar": {"grup": [
        satir(1, "Avukat Portal Haciz Talebi", kalemler, "02/11/2026 09:00", json!([])),
        satir(2, "Tensip zaptı", "Karar/Kabul", "02/11/2026 15:00", json!([{"evrakId": "e2k", "sira": 1, "ekTuru": format!("{EK}{kalemler}")}])),
        satir(3, "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", "03/11/2026 10:00", json!([])),
        satir(4, "Taşınmaz Şerh Ekleme Yazısı", "", "03/11/2026 10:05", json!([])),
        satir(5, "Taşınmaz Şerh Ekleme Cevap Evrakı", "", "05/11/2026 09:00", json!([])),
        satir(6, "89/1 Haciz İhbarnamesi Cevabı", "Kurum Tarafından Gelen Dönüş Yazısı mersule id = 90000000088", "06/11/2026 09:00",
              json!([{"evrakId": "e6a", "sira": 1, "ekTuru": "gelen_kep_gönderisi.eml"}, {"evrakId": "e6b", "sira": 2, "ekTuru": "cevap.pdf"}])),
        satir(7, "Maaş Bilgisi Evrakı", "", "07/11/2026 09:00", json!([])),
    ]}});
    // İkinci dosya: talepsiz altı mahrumiyet evrakı (belge alınamama sınırı için).
    let liste2 = json!({"pageTotal": 1, "tumEvraklar": {"grup": (1..=6).map(|n| satir(20 + n, "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", &format!("0{n}/10/2026 10:00"), json!([]))).collect::<Vec<_>>()}});
    let yanit = move || -> Box<dyn Fn(&str, &Value) -> Result<Option<Value>, String> + Send + Sync> {
        let (liste1, liste2) = (liste1.clone(), liste2.clone());
        Box::new(move |uc: &str, g: &Value| {
            let k = |no: &str, did: &str| {
                // 977 UYAP'ta da durdurulmuş görünür (künye her bulmada dosya durumunu tazeler; durum hesabı oradan okur).
                let durum = if no == "2026/977" { "Açık (Durdurulmuş : İhtiyati Tedbir)" } else { "Açık" };
                json!({"dosyaId": did, "dosyaNo": no, "dosyaDurumKod": 0, "dosyaDurum": durum, "dosyaTurKod": 35, "dosyaTur": "İcra Dosyası",
                       "birimAdi": "Haciz İndirme Denemesi İcra Dairesi", "birimId": 98452})
            };
            // Üç dosyalık seçimde açık dosya listesi alınır (tek tek aramadan ucuz): dosya sırası verilmez.
            let hepsi = || json!([(971..=975).map(|n| k(&format!("2026/{n}"), &format!("u-h{}", n - 970))).collect::<Vec<_>>(), 5]);
            Ok(Some(match (uc, g["dosyaSira"].as_i64()) {
                (ARAMA, Some(971)) => json!([[k("2026/971", "u-h1")], 1]),
                (ARAMA, Some(972)) => json!([[k("2026/972", "u-h2")], 1]),
                (ARAMA, Some(n)) => json!([[k(&format!("2026/{n}"), &format!("u-h{}", n - 970))], 1]),
                (ARAMA, None) => hepsi(),
                (evrak_toplu::EVRAK_LISTESI, _) if g["dosyaId"] == "u-h1" => liste1.clone(),
                (evrak_toplu::EVRAK_LISTESI, _) if g["dosyaId"] == "u-h2" => liste2.clone(),
                (evrak_toplu::EVRAK_LISTESI, _) => {
                    let n: i32 = g["dosyaId"].as_str().and_then(|x| x.strip_prefix("u-h")).and_then(|x| x.parse().ok()).unwrap_or(0);
                    json!({"pageTotal": 1, "tumEvraklar": {"grup": [satir(100 + n, "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", "05/10/2026 10:00", json!([]))]}})
                }
                (evrak_toplu::DOC_VIEWER_HAZIRLIK, _) => json!({}),
                (crate::icra_kesinlestirme::KESINLESEN_LISTESI, _) if g["dosyaId"] == "u-h6" => json!([{"guncelKisiKurumId": 976, "tarafAdi": "İNDİRME DENEME"}]),
                (crate::icra_kesinlestirme::KESINLESEN_LISTESI, _) => json!([]),
                (DOSYA_AYRINTI, _) => json!({}),
                _ => return Err(format!("beklenmeyen istek: {uc} {g}")),
            }))
        })
    };
    // `bozuk`: UYAP belge yerine oturum sayfası verir.
    let calistir6 = |mod_: Mod, dosyalar: Vec<i64>, banka_cevabi: bool, bozuk: bool, tek: Option<i64>, konu: bool, kesinlesme: bool| {
        let kapsam = if tek.is_some() {
            Kapsam { banka_cevabi, ..Default::default() }
        } else {
            Kapsam { dosyalar: Some(dosyalar), banka_cevabi, haciz_konu: konu, haciz_kesinlesme: kesinlesme, ..Default::default() }
        };
        let mut t = Arc::try_unwrap(Tarama::new(mod_, kapsam)).ok().unwrap();
        t.mola_her = 1000;
        {
            let mut g = t.inner.lock().unwrap();
            g.ptt_sorgusu = false;
            if let Some(d) = tek {
                (g.dosya, g.dosya_tebligat, g.dosya_haciz) = (Some(d), true, true);
            }
        }
        let mut u = SahteUyap::yeni(yanit());
        let b = belgeler.clone();
        u.indir_yanit = Box::new(move |p| {
            let kimlik = p.get("evrakId").map(String::as_str).unwrap_or("");
            Ok((200, if bozuk { b"<html>oturum</html>".to_vec() } else { b.get(kimlik).cloned().unwrap_or_else(|| b"<html>yok</html>".to_vec()) }))
        });
        let r = rt.block_on(akis(&t, &u));
        (t, u, r)
    };
    let calistir5 = |mod_: Mod, dosyalar: Vec<i64>, banka_cevabi: bool, bozuk: bool, tek: Option<i64>, konu: bool| calistir6(mod_, dosyalar, banka_cevabi, bozuk, tek, konu, false);
    let calistir = |mod_: Mod, dosyalar: Vec<i64>, banka_cevabi: bool, bozuk: bool, tek: Option<i64>| calistir5(mod_, dosyalar, banka_cevabi, bozuk, tek, false);
    let istekler = |u: &SahteUyap| (u.say(ARAMA), u.say(evrak_toplu::EVRAK_LISTESI), u.say(evrak_toplu::DOC_VIEWER_HAZIRLIK), u.say(ICERIK));
    let indirilenler = |u: &SahteUyap| -> Vec<String> {
        u.cagrilar.lock().unwrap().iter().filter(|(uc, _)| uc == ICERIK).map(|(_, g)| g["evrakId"].as_str().unwrap_or("").to_string()).collect()
    };

    // Tahmin, liste hiç alınmadan: belge sayısı bilinmez (listesiz); en az istek = dosyayı bulma + evrak listesi.
    let t0 = tahmin(c, &[h1], Secenek::default(), bugun).unwrap();
    assert_eq!((&t0["dosya"], &t0["listesiz"], &t0["belge"], &t0["hazirlik"], &t0["istek"]), (&json!(1), &json!(1), &json!(0), &json!(0), &json!(2)), "{t0}");

    // 1) İlk çalıştırma: 1 arama + 1 evrak listesi + 1 hazırlık + 3 belge (çok kalemli tensip, mahrumiyet, tapu cevabı).
    //    Talep (kalem cümleleri tensipte yazılı), şerh yazısı (konu belli), banka cevabı (istenmedi) ve maaş bilgisi
    //    (okuyucusu yok) İNDİRİLMEZ.
    let (t, u, r) = calistir(Mod::Haciz, vec![h1], false, false, None);
    r.unwrap();
    assert_eq!(istekler(&u), (1, 1, 1, 3), "{:?}", u.cagrilar.lock().unwrap());
    assert_eq!(indirilenler(&u), vec!["e2", "e3", "e5"]);
    assert_eq!(u.say(DOSYA_AYRINTI), 0, "haciz durumu takip türü sormaz");
    {
        let g = t.inner.lock().unwrap();
        assert_eq!((g.teb_dosya, g.hz_belge, g.hz_okunan, g.hz_okunamayan, g.hz_alinamayan), (1, 3, 3, 0, 0), "{:?}", g.uyarilar);
        assert!(g.rapor.iter().any(|x| x == "Haciz belgeleri: 3 belge indirildi, 3 belgenin içeriği okundu."), "{:?}", g.rapor);
        assert!(g.rapor.iter().any(|x| x.starts_with("Haciz zinciri:")), "{:?}", g.rapor);
        assert!(bitis_mesaji(&g).starts_with("Tamamlandı: 1 dosyanın evrak listesi alındı; 3 haciz belgesi okundu"));
    }
    assert_eq!(hk::okunmus_evraklar(c, h1).unwrap(), [2, 3, 5].into_iter().collect::<HashSet<i32>>());
    // Her kayıtta okuyucu sürümü durur.
    assert_eq!(c.query_one("SELECT count(*) FROM haciz_belge WHERE dosya_id = $1 AND (icerik->>'surum')::bigint = $2", &[&h1, &hk::OKUYUCU_SURUMU]).unwrap().get::<_, i64>(0), 3);
    // Zincir işin sonunda yenilendi: araç uygulanmış (plaka belgeden), taşınmaz tapuda işlenmiş (haciz günü cevaptan).
    let z = hk::dosya_zincirleri(c, h1, bugun).unwrap();
    let bul = |z: &Value, kalem: &str| z.as_array().unwrap().iter().find(|x| x["kalem"] == kalem).cloned().unwrap();
    let (arac, tasinmaz) = (bul(&z, "arac"), bul(&z, "tasinmaz"));
    assert_eq!((arac["durum"].as_str(), arac["ayrinti"]["islem_sonucu"].as_str(), arac["ayrinti"]["konular"][0].as_str(), arac["ayrinti"]["haciz_gunu"].as_str()),
               (Some("tamam"), Some("uygulandi"), Some("34ABC123"), Some("2026-11-03")));
    assert_eq!((tasinmaz["durum"].as_str(), tasinmaz["ayrinti"]["islem_sonucu"].as_str(), tasinmaz["ayrinti"]["konular"][0].as_str(), tasinmaz["ayrinti"]["haciz_gunu"].as_str()),
               (Some("tamam"), Some("yapildi"), Some("DENİZLİ / PAMUKKALE / ÖRNEK / 1234"), Some("2026-11-04")));

    // Tahmin, liste kayıtlıyken: okunacak belge kalmadı; okunmamış bir banka cevabı var (seçilirse 1 hazırlık + 1 belge).
    let t1 = tahmin(c, &[h1], Secenek::default(), bugun).unwrap();
    assert_eq!((&t1["listesiz"], &t1["belge"], &t1["hazirlik"], &t1["banka_cevabi"], &t1["istek"], &t1["turler"]), (&json!(0), &json!(0), &json!(0), &json!(1), &json!(2), &json!([])), "{t1}");
    let t2 = tahmin(c, &[h1], Secenek { banka_cevabi: true, konu: false, ..Default::default() }, bugun).unwrap();
    assert_eq!((&t2["belge"], &t2["hazirlik"], &t2["istek"], &t2["sure_sn"]), (&json!(1), &json!(1), &json!(4), &json!(14)), "{t2}");
    assert_eq!(t2["turler"], json!([{"tur": "banka_cevap", "ad": "banka cevabı", "adet": 1}]));

    // 2) Yeniden çalıştırma: okunan belge yeniden İNDİRİLMEZ (yalnız arama + evrak listesi).
    let (t, u, r) = calistir(Mod::Haciz, vec![h1], false, false, None);
    r.unwrap();
    assert_eq!(istekler(&u), (1, 1, 0, 0), "{:?}", u.cagrilar.lock().unwrap());
    assert!(t.inner.lock().unwrap().rapor.iter().any(|x| x.starts_with("Haciz belgeleri: 1 dosyada indirilecek yeni belge yok")));

    // 3) Banka cevapları istenince: cevabı taşıyan EK (.pdf) indirilir; sonucu zincire yazılır.
    let (t, u, r) = calistir(Mod::Haciz, vec![h1], true, false, None);
    r.unwrap();
    assert_eq!((istekler(&u), indirilenler(&u)), ((1, 1, 1, 1), vec!["e6b".to_string()]));
    assert_eq!(t.inner.lock().unwrap().hz_okunan, 1);
    let banka = bul(&hk::dosya_zincirleri(c, h1, bugun).unwrap(), "banka");
    assert_eq!(banka["ayrinti"]["cevaplar"][0]["sonuc"].as_str(), Some("yok"));

    // 4) UYAP belge yerine başka içerik verirse: içerik KAYDEDİLMEZ, deneme sayılır. Dosyada art arda beş belge
    //    alınamayınca kalan belge (altıncı) bu çalıştırmada istenmez; iş durmaz.
    let (t, u, r) = calistir(Mod::Haciz, vec![h2], false, true, None);
    r.unwrap();
    assert_eq!((istekler(&u), t.inner.lock().unwrap().hz_alinamayan), ((1, 1, 1, 5), 6));
    assert!(hk::okunmus_evraklar(c, h2).unwrap().is_empty(), "ilk denemeden sonra yeniden denenecek");
    assert!(t.inner.lock().unwrap().rapor.iter().any(|x| x.starts_with("⚠️ 6 belge UYAP'tan alınamadı")), "{:?}", t.inner.lock().unwrap().rapor);

    // 4b) Konu belgeleri: ikinci dosyaya portal talebi olmayan bir alacak haczi evrakı eklenir (kayıtlı listede). Seçenek
    //     kapalıyken tahmine ve indirmeye girmez; açılınca girer.
    c.execute("INSERT INTO evrak (dosya_id, birim_evrak_no, evrak_turu, aciklama, evrak_tarihi, alanlar_zamani) VALUES ($1, 40, 'Dosya Alacağına Haciz Ekleme Evrakı', '', '2026-10-10 10:00', now())", &[&h2]).unwrap();
    let k0 = tahmin(c, &[h2], Secenek::default(), bugun).unwrap();
    let k1 = tahmin(c, &[h2], Secenek { banka_cevabi: false, konu: true, ..Default::default() }, bugun).unwrap();
    assert_eq!((&k0["belge"], &k0["konu"], &k1["belge"], &k1["konu_secili"]), (&json!(6), &json!(1), &json!(7), &json!(true)), "{k0} {k1}");
    assert_eq!(k1["turler"].as_array().unwrap().iter().find(|x| x["tur"] == "alacak").map(|x| x["adet"].clone()), Some(json!(1)));

    // 4c) İkinci kez de alınamayan belgeden VAZGEÇİLİR (30 gün istenmez): kalıcı olarak alınamayan belge her çalıştırmada
    //     yeniden istenmez, iş de aynı yerde takılmaz. Üçüncü çalıştırmada yalnız hiç denenmemiş belge istenir; UYAP bu
    //     kez belgeyi verince kayıt düzelir.
    let (_, u, r) = calistir(Mod::Haciz, vec![h2], false, true, None);
    r.unwrap();
    assert_eq!(istekler(&u), (1, 1, 1, 5));
    assert_eq!(hk::okunmus_evraklar(c, h2).unwrap(), (22..=26).collect::<HashSet<i32>>(), "iki kez alınamayan beş belgeden vazgeçildi");
    let (t, u, r) = calistir(Mod::Haciz, vec![h2], false, false, None);
    r.unwrap();
    assert_eq!((istekler(&u), indirilenler(&u)), ((1, 1, 1, 1), vec!["e21".to_string()]));
    {
        let g = t.inner.lock().unwrap();
        assert_eq!((g.hz_okunan, g.hz_alinamayan, g.hz_vazgecilen), (1, 0, 5), "{:?}", g.rapor);
        assert!(g.rapor.iter().any(|x| x == "5 belge daha önce 2 kez alınamadığı için bu sefer istenmedi."), "{:?}", g.rapor);
    }
    assert_eq!(hk::okunmus_evraklar(c, h2).unwrap(), (21..=26).collect::<HashSet<i32>>());

    // 4d) Evrak listeleri geldiği hâlde art arda üç dosyada hiçbir belge alınamazsa iş durur (UYAP belge sunmuyor).
    let (t, u, r) = calistir(Mod::Haciz, ucler.clone(), false, true, None);
    let hata = r.unwrap_err();
    assert!(hata.contains("art arda 3 dosyada hiçbir haciz belgesini vermedi"), "{hata}");
    assert_eq!((istekler(&u), t.inner.lock().unwrap().hz_alinamayan), ((1, 3, 3, 3), 3), "{:?}", u.cagrilar.lock().unwrap());

    // 5) Tek dosya işi ("haciz": true): aynı adım tek dosya güncellemesine eklenir; okunan belge yine indirilmez.
    let (t, u, r) = calistir(Mod::Dosya, vec![], false, false, Some(h1));
    r.unwrap();
    assert_eq!((u.say(evrak_toplu::EVRAK_LISTESI), u.say(ICERIK)), (1, 0), "tek dosyada da okunan belge yeniden indirilmez");
    assert!(t.inner.lock().unwrap().rapor.iter().any(|x| x.starts_with("Haciz belgeleri: 1 dosyada indirilecek yeni belge yok")), "{:?}", t.inner.lock().unwrap().rapor);

    // 6) Kapsam (kullanıcı kararı 29.11.2026): takibi itirazlı, durdurulmuş ya da kesinleşmemiş dosyaya istek atılmaz.
    //    Üç dosya daha: kesinleşme bekleyen; UYAP'ta kesinleşmiş ama sonradan durdurulmuş; itirazlı.
    let disi: Vec<i64> = (976..=978).map(|n| dosya_kunyesi_kaydet(c, &kunye(&format!("2026/{n}"), &format!("hi-eski-{n}")), Some(YargiTuru::Icra.kod())).unwrap().0).collect();
    for (d, (uyap, durum)) in disi.iter().zip([(None, "kesinlesme_bekliyor"), (Some(true), "durd_ihtiyati_tedbir"), (None, "itiraz")]) {
        kapsama_al(c, *d, uyap, durum);
    }
    // Durum hesabı (`icra_durum`) her işin sonunda yeniden yapılır; sonuç kaynağına bağlıdır: durdurma dosya durumundan,
    // itiraz elle işaretten gelir. Yalnız `kesinlesme_durumu` yazılırsa ilk hesapta silinirdi.
    c.execute("UPDATE dosya SET durum = 'Açık (Durdurulmuş : İhtiyati Tedbir)' WHERE id = $1", &[&disi[1]]).unwrap();
    c.execute("UPDATE dosya_taraf SET itiraz_edildi_mi = true, itiraz_tarihi = '2026-10-08' WHERE dosya_id = $1 AND rol = 'borclu'", &[&disi[2]]).unwrap();
    // Tahmin yalnız kapsamdaki dosyayı sayar; dışarıda kalanları nedenleriyle bildirir.
    let secim: Vec<i64> = std::iter::once(h1).chain(disi.iter().copied()).collect();
    let v = tahmin(c, &secim, Secenek::default(), bugun).unwrap();
    assert_eq!(
        (&v["secilen"], &v["dosya"], &v["bulma"], &v["kapsam_disi"]),
        (&json!(4), &json!(1), &json!(1), &json!({"toplam": 3, "kesinlesmemis": 1, "durmus": 2, "diger": 0})),
        "{v}"
    );
    // Kesinleşme bekleyen dosyanın UYAP kesinleşmesi hiç okunmamış: istenirse UYAP'ta denetlenebilir (varsayılan: hayır).
    assert_eq!((&v["denetlenebilir"], &v["denetlenecek"], &v["islenecek"], &v["kesinlesme_secili"]), (&json!(1), &json!(0), &json!(1), &json!(false)), "{v}");
    // İş: kapsam dışındaki üç dosya UYAP'ta aranmaz bile (yalnız kapsamdaki dosya için 1 arama + 1 evrak listesi).
    let (t, u, r) = calistir(Mod::Haciz, secim, false, false, None);
    r.unwrap();
    assert_eq!(istekler(&u), (1, 1, 0, 0), "{:?}", u.cagrilar.lock().unwrap());
    {
        let g = t.inner.lock().unwrap();
        assert_eq!((g.hz_kapsam_disi, g.teb_dosya), (3, 1));
        let beklenen = "İstek atılmayan dosyalar: seçilenlerden 3 tanesi (takibi kesinleşmemiş 1, itirazlı / durdurulmuş 2). Listelerde görünürler; kesinleştirmeyi denetleyin.";
        assert!(g.rapor.iter().any(|x| x == beklenen), "{:?}", g.rapor);
        assert!(bitis_mesaji(&g).ends_with("; 3 dosyaya istek atılmadı (kesinleşmemiş / itirazlı / durdurulmuş)."), "{}", bitis_mesaji(&g));
    }
    // Seçimin tamamı kapsam dışıysa UYAP'a hiç istek gitmez.
    let (t, u, r) = calistir(Mod::Haciz, disi.clone(), false, false, None);
    r.unwrap();
    assert_eq!(istekler(&u), (0, 0, 0, 0), "{:?}", u.cagrilar.lock().unwrap());
    assert_eq!(
        bitis_mesaji(&t.inner.lock().unwrap()),
        "Seçilen 3 dosyanın hiçbirine istek atılmadı (takibi kesinleşmemiş 1, itirazlı / durdurulmuş 2)."
    );
    // Tek dosya işi: kapsam dışındaki dosyada tebligatlar alınır, haciz belgeleri okunmaz.
    let (t, u, r) = calistir(Mod::Dosya, vec![], false, false, Some(disi[1]));
    r.unwrap();
    assert_eq!((u.say(evrak_toplu::EVRAK_LISTESI), u.say(evrak_toplu::DOC_VIEWER_HAZIRLIK), u.say(ICERIK)), (1, 0, 0), "{:?}", u.cagrilar.lock().unwrap());
    assert!(t.inner.lock().unwrap().rapor.iter().any(|x| x == "Haciz belgeleri okunmadı: dosya haciz kapsamında değil (itirazlı / durdurulmuş 1)."), "{:?}", t.inner.lock().unwrap().rapor);

    // 7) "Kesinleşmeyi UYAP'ta denetle" (kullanıcı kararı 29.11.2026: iş dosyayı UYAP'tan alırken kesinleşmeyi orada
    //    denetleyebilir). UYAP kesinleşmesi hiç okunmamış iki dosya: 976 UYAP'ta kesinleşmiş çıkacak, 979 çıkmayacak.
    const KES: &str = crate::icra_kesinlestirme::KESINLESEN_LISTESI;
    let d979 = dosya_kunyesi_kaydet(c, &kunye("2026/979", "hi-eski-979"), Some(YargiTuru::Icra.kod())).unwrap().0;
    kapsama_al(c, d979, None, "kesinlesme_bekliyor");
    let secim = vec![disi[0], d979, disi[1]];
    let kapali = tahmin(c, &secim, Secenek::default(), bugun).unwrap();
    assert_eq!((&kapali["dosya"], &kapali["denetlenebilir"], &kapali["denetlenecek"], &kapali["istek"]), (&json!(0), &json!(2), &json!(0), &json!(0)), "{kapali}");
    let acik = tahmin(c, &secim, Secenek { kesinlesme: true, ..Default::default() }, bugun).unwrap();
    // İki dosya UYAP'ta bulunur ve kesinleşmeleri okunur; durdurulmuş dosyaya yine istek yok. Evrak listesi ve belgeler
    // ancak kesinleşmiş çıkarsa istenir: tahmine girmez.
    assert_eq!(
        (&acik["dosya"], &acik["denetlenecek"], &acik["islenecek"], &acik["kesinlesme_secili"], &acik["kapsam_disi"]["toplam"]),
        (&json!(0), &json!(2), &json!(2), &json!(true), &json!(3)),
        "{acik}"
    );
    assert_eq!(acik["istek"].as_i64().unwrap(), acik["bulma"].as_i64().unwrap() + 2, "{acik}");
    // Kesinleşmiş çıkan dosya: arama + kesinleşen borçlular + evrak listesi + (belge okunacaksa) hazırlık ve belge.
    let (t, u, r) = calistir6(Mod::Haciz, vec![disi[0], disi[1]], false, false, None, false, true);
    r.unwrap();
    assert_eq!((u.say(ARAMA), u.say(KES), u.say(evrak_toplu::EVRAK_LISTESI)), (1, 1, 1), "{:?}", u.cagrilar.lock().unwrap());
    {
        let g = t.inner.lock().unwrap();
        assert_eq!((g.hz_denetlenen, g.hz_kesinlesen, g.hz_kapsam_disi, g.teb_dosya), (1, 1, 1, 1), "{:?}", g.rapor);
        let beklenen = "Kesinleşme denetimi: 1 dosyada kesinleşme UYAP'tan okundu; 1 dosya kesinleşmiş (haciz durumu alındı), 0 dosya kesinleşmemiş (başka istek atılmadı).";
        assert!(g.rapor.iter().any(|x| x == beklenen), "{:?}", g.rapor);
        assert!(g.rapor.iter().any(|x| x.starts_with("İstek atılmayan dosyalar: seçilenlerden 1 tanesi (itirazlı / durdurulmuş 1)")), "{:?}", g.rapor);
    }
    // Artık UYAP'ta kesinleştiği kayıtlı: sonraki çalıştırmada denetim gerekmez, doğrudan kapsamdadır.
    let k = crate::icra_sorgu_liste::dosya_kapsami(c, &[disi[0]], bugun).unwrap();
    assert_eq!((k.kapsamda.as_slice(), k.denetlenebilir.is_empty()), (&[disi[0]][..], true));
    // Kesinleşmemiş çıkan dosya: arama + kesinleşen borçlular; evrak listesi İSTENMEZ. Sonuç yazılır: bir daha denetlenmez.
    let (t, u, r) = calistir6(Mod::Haciz, vec![d979], false, false, None, false, true);
    r.unwrap();
    assert_eq!((u.say(ARAMA), u.say(KES), u.say(evrak_toplu::EVRAK_LISTESI), u.say(ICERIK)), (1, 1, 0, 0), "{:?}", u.cagrilar.lock().unwrap());
    {
        let g = t.inner.lock().unwrap();
        assert_eq!((g.hz_denetlenen, g.hz_kesinlesen, g.teb_dosya), (1, 0, 0), "{:?}", g.rapor);
        assert!(g.rapor.iter().any(|x| x.contains("0 dosya kesinleşmiş (haciz durumu alındı), 1 dosya kesinleşmemiş (başka istek atılmadı)")), "{:?}", g.rapor);
    }
    let sonra = tahmin(c, &[d979], Secenek { kesinlesme: true, ..Default::default() }, bugun).unwrap();
    assert_eq!((&sonra["denetlenebilir"], &sonra["denetlenecek"], &sonra["istek"], &sonra["kapsam_disi"]["kesinlesmemis"]), (&json!(0), &json!(0), &json!(0), &json!(1)), "{sonra}");
    // Seçenek kapalıyken aynı dosyaya hiç istek atılmaz.
    let (_, u, r) = calistir(Mod::Haciz, vec![d979], false, false, None);
    r.unwrap();
    assert_eq!(u.cagrilar.lock().unwrap().len(), 0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icra_durum::Tatiller;
    use crate::icra_haciz_zincir::{zincir_kur, Belgeler, TebligSonucu, Tebligat};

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

    /// Zincir + hedefler: (evrak no, tür) listesi.
    fn sec(ev: &[Evrak], teb: &[Tebligat], bilinmeyen: &[i32], okunmus: &[i32], banka_cevabi: bool) -> Vec<(i32, &'static str)> {
        sec2(ev, teb, bilinmeyen, okunmus, Secenek { banka_cevabi, konu: false, ..Default::default() })
    }

    fn sec2(ev: &[Evrak], teb: &[Tebligat], bilinmeyen: &[i32], okunmus: &[i32], secenek: Secenek) -> Vec<(i32, &'static str)> {
        sec3(ev, teb, bilinmeyen, okunmus, secenek, &[])
    }

    /// `kalemli`: içeriği okunmuş ve kalem cümlesi çıkmış tensipler.
    fn sec3(ev: &[Evrak], teb: &[Tebligat], bilinmeyen: &[i32], okunmus: &[i32], secenek: Secenek, kalemli: &[i32]) -> Vec<(i32, &'static str)> {
        let ek_bilinmeyen: HashSet<i32> = bilinmeyen.iter().copied().collect();
        let zincirler = zincir_kur(ev, teb, &ek_bilinmeyen, &Belgeler::default(), false, g("01.12.2026"), &Tatiller::new(), &Esikler::default());
        let k = hk::Kurulan { evraklar: ev.to_vec(), ek_bilinmeyen, kalemli_tensipler: kalemli.iter().copied().collect(), zincirler };
        hedef_belgeler(&k, &okunmus.iter().copied().collect(), secenek, Esikler::default().bag_gun).into_iter().map(|h| (h.evrak_no, h.tur)).collect()
    }

    /// Tensip yalnız ret / kısmen / çok kalemli talepte; talep, tensibi okunmayacaksa. Tensip okunacaksa talep gerekmez
    /// (kalem cümleleri tensipte yazılı; 1 istek az); tensipten kalem çıkmadıysa talep sonraki turda. Okunmuş belge
    /// yeniden seçilmez.
    #[test]
    fn talep_ve_tensip_kurallari() {
        let talep = |no: i32, gun: &str, kalemler: &str, karar: &str| {
            vec![
                e(no, &format!("{gun} 09:00"), "Avukat Portal Haciz Talebi", kalemler, &[]),
                e(no + 1, &format!("{gun} 15:00"), "Tensip zaptı", karar, &[&format!("{EK}{kalemler}")]),
            ]
        };
        // Tek kalemli kabul: yalnız talep.
        let ev = talep(10, "02.11.2026", "Araç Haczi Talebi, ", "Karar/Kabul");
        assert_eq!(sec(&ev, &[], &[], &[], false), vec![(10, "talep")]);
        // Ret ve kısmen kabul: TENSİP okunur; talep gerekmez.
        assert_eq!(sec(&talep(10, "02.11.2026", "Araç Haczi Talebi, ", "Karar/Red"), &[], &[], &[], false), vec![(11, "tensip")]);
        // Çok kalemli kabul: tensip (kalem başına karar); talep gerekmez.
        let cok = talep(10, "02.11.2026", "Araç Haczi Talebi, Banka Haczi Talebi, ", "Karar/Kabul");
        let hic = Secenek::default();
        assert_eq!(sec(&cok, &[], &[], &[], false), vec![(11, "tensip")]);
        // Tensip okundu ve kalem cümleleri çıktı: başka belge gerekmez.
        assert_eq!(sec3(&cok, &[], &[], &[11], hic, &[11]), vec![]);
        // Tensip okundu ama kalem çıkmadı (serbest metin / okunamadı): kalemler talepten.
        assert_eq!(sec3(&cok, &[], &[], &[11], hic, &[]), vec![(10, "talep")]);
        assert_eq!(sec3(&cok, &[], &[], &[10, 11], hic, &[]), vec![]);
        // Sıra: tür içinde yeniden eskiye.
        let mut iki = talep(10, "02.11.2026", "Araç Haczi Talebi, ", "Karar/Red");
        iki.extend(talep(20, "09.11.2026", "Banka Haczi Talebi, ", "Karar/ Kısmen Kabul"));
        iki.extend(talep(30, "10.11.2026", "Maaş Haczi Talebi, ", "Karar/Kabul"));
        assert_eq!(sec(&iki, &[], &[], &[], false), vec![(30, "talep"), (21, "tensip"), (11, "tensip")]);
    }

    /// Talebe bağlanamamış tensip: kararsız talepten sonraki 30 gün içindeyse ve eki başka bir talebi göstermiyorsa.
    /// Ek adı kaydedilmemiş (eski biçimli) tensip belirsizdir: indirilmez ve tahmine sayılmaz.
    #[test]
    fn baglanamayan_tensip() {
        let ev = vec![
            e(1, "02.03.2026 10:00", "Avukat Portal Haciz Talebi", "Banka Haczi Talebi, ", &[]),
            // Eki olmayan tensip (taze listede): haciz tensibi olabilir → okunur.
            e(2, "03.03.2026 15:00", "Tensip zaptı", "Karar/Red", &[]),
            // Eki başka türde talebi gösteriyor (kesinleştirme): okunmaz.
            e(3, "04.03.2026 15:00", "Tensip zaptı", "Karar/Kabul", &["Kararla İlişkili Tensip - Genel Haciz Talebi-Takibin Kesinleşmesi"]),
            // Talepten önce ve 30 günden sonra: okunmaz.
            e(4, "01.03.2026 15:00", "Tensip zaptı", "Karar/Kabul", &[]),
            e(5, "20.05.2026 15:00", "Tensip zaptı", "Karar/Kabul", &[]),
        ];
        assert_eq!(sec(&ev, &[], &[], &[], false), vec![(1, "talep"), (2, "tensip")]);
        // Aynı tensibin ek adı kaydedilmemişse (eski kayıt) belirsizdir: seçilmez.
        assert_eq!(sec(&ev, &[], &[2, 4, 5], &[], false), vec![(1, "talep")]);
        // Talebin kararı varsa (tensip ekiyle bağlanmış) başka tensip aranmaz.
        let mut bagli = ev.clone();
        bagli[1] = e(2, "03.03.2026 15:00", "Tensip zaptı", "Karar/Kabul", &[&format!("{EK}Banka Haczi Talebi, ")]);
        assert_eq!(sec(&bagli, &[], &[4, 5], &[], false), vec![(1, "talep")]);
    }

    /// Aday genel yazı yalnız talebin kabulü kesinse okunur: kısmen kabulde önce tensip (bu tur), aday tensip okununca
    /// (sonraki tur); kararı belirsiz talepte hiç.
    #[test]
    fn aday_yazi_kabul_kesinse() {
        let kur = |karar: &str, ek: bool| {
            let kalem = "Posta Çeki Haczi Talebi, ";
            let ekler: Vec<String> = if ek { vec![format!("{EK}{kalem}")] } else { Vec::new() };
            vec![
                e(1, "20.11.2026 09:00", "Avukat Portal Haciz Talebi", kalem, &[]),
                Evrak { no: 2, tarih: an("20.11.2026 15:00"), tur: "Tensip zaptı".into(), aciklama: karar.into(), ekler },
                e(4, "24.11.2026 11:00", "İcra Dairesi Genel Yazı", "", &[]),
            ]
        };
        assert_eq!(sec(&kur("Karar/Kabul", true), &[], &[], &[], false), vec![(1, "talep"), (4, "muzekkere")]);
        // Kısmen kabul: önce tensip; tensip okununca aday da.
        assert_eq!(sec(&kur("Karar/ Kısmen Kabul", true), &[], &[], &[], false), vec![(2, "tensip")]);
        assert_eq!(sec3(&kur("Karar/ Kısmen Kabul", true), &[], &[], &[2], Secenek::default(), &[2]), vec![(4, "muzekkere")]);
        // Tensibin ek adı kaydedilmemiş (karar "belirsiz"): ne tensip ne aday yazı.
        assert_eq!(sec(&kur("Karar/Kabul", false), &[], &[2], &[], false), vec![(1, "talep")]);
        // Ret: aday yok (yazı bağlanmaz); tensip okunur.
        assert_eq!(sec(&kur("Karar/Red", true), &[], &[], &[], false), vec![(2, "tensip")]);
    }

    /// İşlem evrakları: mahrumiyet, tapu cevabı ve aday genel yazı her zaman; portal talebi olmayan zincirin konu
    /// belgeleri ve banka cevabı yalnız istenirse; okuyucusu olmayan tür hiç.
    #[test]
    fn islem_evraki_kurallari() {
        // Portal talebine bağlı işlemler.
        let mut ev = vec![
            e(1, "02.11.2026 09:00", "Avukat Portal Haciz Talebi", "Araç Haczi Talebi, Gayrimenkul Haczi Talebi, Banka Haczi Talebi, Maaş Haczi Talebi, Posta Çeki Haczi Talebi, ", &[]),
            e(2, "02.11.2026 15:00", "Tensip zaptı", "Karar/Kabul", &[&format!("{EK}Araç Haczi Talebi, Gayrimenkul Haczi Talebi, Banka Haczi Talebi, Maaş Haczi Talebi, Posta Çeki Haczi Talebi, ")]),
            e(3, "03.11.2026 10:00", "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", &[]),
            e(4, "03.11.2026 10:05", "Taşınmaz Şerh Ekleme Yazısı", "", &[]),
            e(5, "03.11.2026 10:10", "İcra Daireleri Haciz Tebliğ Yazısı", "", &[]),
            e(6, "03.11.2026 10:15", "Haciz Karar Yazısı", "", &[]),
            e(7, "03.11.2026 10:20", "İcra Dairesi Genel Yazı", "", &[]),
            e(8, "05.11.2026 09:00", "Taşınmaz Şerh Ekleme Cevap Evrakı", "", &[]),
            e(9, "06.11.2026 09:00", "89/1 Haciz İhbarnamesi Cevabı", "mersule id = 11111111111", &["cevap.pdf"]),
            e(10, "07.11.2026 09:00", "Maaş Bilgisi Evrakı", "", &[]),
        ];
        let teb = vec![Tebligat { evrak_no: 30, gun: Some(g("03.11.2026")), grup: "Banka".into(), muhatap: "A BANKASI".into(), barkod: "11111111111".into(), sonuc: TebligSonucu::Yolda }];
        // Çok kalemli tensip (talep gerekmez); mahrumiyet, tapu cevabı, aday genel yazı (posta çeki). Şerh yazısı, banka
        // yazısı ve karar yazısı okunmaz (konu talepten / tensipten); maaş bilgisi evrakının okuyucusu yok.
        assert_eq!(sec(&ev, &teb, &[], &[], false), vec![(2, "tensip"), (3, "mahrumiyet"), (8, "tapu_cevap"), (7, "muzekkere")]);
        // Banka cevabı istenirse o da (tebligata barkodla bağlı).
        assert_eq!(sec(&ev, &teb, &[], &[1, 2, 3, 7, 8], true), vec![(9, "banka_cevap")]);
        // Talepsiz işlemler: mahrumiyet her zaman; konu belgeleri (şerh yazısı, banka yazısı, karar yazısı, alacak, SGK)
        // yalnız "konuları da oku" seçilirse; kaldırma / silme evrakının okuyucusu yok.
        ev = vec![
            e(3, "03.11.2026 10:00", "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", &[]),
            e(4, "03.11.2026 10:05", "Taşınmaz Şerh Ekleme Yazısı", "", &[]),
            e(5, "03.11.2026 10:10", "İcra Daireleri Banka Haciz Yazısı", "", &[]),
            e(6, "03.11.2026 10:15", "Haciz Karar Yazısı", "", &[]),
            e(11, "03.11.2026 10:30", "Dosya Alacağına Haciz Ekleme Evrakı", "", &[]),
            e(12, "03.11.2026 10:35", "SGK Haciz Ekleme Raporu", "", &[]),
            e(13, "20.11.2026 10:00", "Dosya Alacağına Haciz Silme Evrakı", "", &[]),
            e(14, "20.11.2026 10:05", "Taşınmaz Şerh Kaldırma Yazısı", "", &[]),
            // Talepsiz genel yazı aday olmaz (kabul edilmiş posta çeki / maaş talebi yok): okunmaz.
            e(15, "21.11.2026 10:00", "İcra Dairesi Genel Yazı", "", &[]),
        ];
        assert_eq!(sec(&ev, &[], &[], &[], false), vec![(3, "mahrumiyet")]);
        assert_eq!(sec2(&ev, &[], &[], &[], Secenek { banka_cevabi: false, konu: true, ..Default::default() }),
                   vec![(3, "mahrumiyet"), (6, "muzekkere"), (4, "serh_yazisi"), (5, "yazi"), (11, "alacak"), (12, "sgk")]);
        // Aynı günlerde iki taşınmaz talebi: şerh yazıları da okunur (hangi yazı hangi talebin); seçenekten bağımsız.
        let mut iki = Vec::new();
        for (i, no) in [100, 110].into_iter().enumerate() {
            iki.push(e(no, &format!("27.10.2026 09:0{i}"), "Avukat Portal Haciz Talebi", "Gayrimenkul Haczi Talebi, ", &[]));
            iki.push(e(no + 1, &format!("27.10.2026 14:0{i}"), "Tensip zaptı", "Karar/Kabul", &[&format!("{EK}Gayrimenkul Haczi Talebi, ")]));
        }
        iki.push(e(200, "27.10.2026 16:00", "Taşınmaz Şerh Ekleme Yazısı", "", &[]));
        iki.push(e(201, "27.10.2026 16:01", "Taşınmaz Şerh Ekleme Yazısı", "", &[]));
        assert_eq!(sec(&iki, &[], &[], &[], false), vec![(110, "talep"), (100, "talep"), (201, "serh_yazisi"), (200, "serh_yazisi")]);
        // Tek taşınmaz talebi: şerh yazısı okunmaz.
        assert_eq!(sec(&iki[..2].iter().cloned().chain([iki[4].clone()]).collect::<Vec<_>>(), &[], &[], &[], false), vec![(100, "talep")]);
        // İki taşınmaz talebi ama yıllar arayla: her yazının tek adayı vardır, okunmaz.
        let mut arali = vec![
            e(100, "10.01.2024 09:00", "Avukat Portal Haciz Talebi", "Gayrimenkul Haczi Talebi, ", &[]),
            e(101, "10.01.2024 14:00", "Tensip zaptı", "Karar/Kabul", &[&format!("{EK}Gayrimenkul Haczi Talebi, ")]),
            e(102, "11.01.2024 10:00", "Taşınmaz Şerh Ekleme Yazısı", "", &[]),
        ];
        arali.extend(iki[2..4].iter().cloned());
        arali.push(iki[5].clone());
        assert_eq!(sec(&arali, &[], &[], &[], false), vec![(110, "talep"), (100, "talep")]);
    }

    /// Gerçek veriyle tahmin: büro veritabanı yedeğinin GEÇİCİ KOPYASI üzerinde çalışır; canlıya bağlanmaz (yöntem: hafıza
    /// notu "buro-db-inceleme"). Bekleyen şemalar KOPYAYA uygulanır. Yalnız sayılar yazdırılır (ad, dosya no yok).
    /// `CU_KOPYA_PG="host=127.0.0.1 port=54555 user=postgres dbname=kopya" cargo test --lib icra_haciz_indir::tests::gercek_kopya_tahmini -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gercek_kopya_tahmini() {
        let url = std::env::var("CU_KOPYA_PG").expect("CU_KOPYA_PG verilmeli");
        assert!(url.contains("dbname=kopya"), "yalnız geçici kopyaya bağlanılır");
        let mut c = postgres::Client::connect(&url, postgres::NoTls).unwrap();
        println!("uygulanan şema sayısı: {}", crate::veritabani::sema_uygula(&mut c).unwrap());
        // Kapsam rolümüze bağlıdır (`dosya_taraf.bizim_vekil`): program bunu ilk açılışta doldurur; kopyada burada.
        println!("rol işaretleri ve dosya bağları: {:?}", crate::icra_bag::gerekirse_geri_doldur(&mut c).map(|o| o.map(|x| x.eklenen)));
        let bugun = chrono::Local::now().date_naive();
        let yaz = |ad: &str, v: &Value| {
            println!("--- {ad}");
            println!(
                "  seçilen {} → kesinleşmiş {} | istek atılmayan {} | UYAP'ta denetlenebilir {} (seçili: {}, denetlenecek {})",
                v["secilen"], v["dosya"], v["kapsam_disi"], v["denetlenebilir"], v["kesinlesme_secili"], v["denetlenecek"]
            );
            println!(
                "  dosya {} | evrak listesi kayıtlı {} | listesiz {} | bulma {} (liste ile: {}) | hazırlık {} | belge {} | okunmamış banka cevabı {} | en az istek {} | süre {} dk | PTT barkod {}",
                v["dosya"], v["listeli"], v["listesiz"], v["bulma"], v["liste_ile"], v["hazirlik"], v["belge"], v["banka_cevabi"], v["istek"], v["sure_sn"].as_i64().unwrap_or(0) / 60, v["ptt"]
            );
            for t in v["turler"].as_array().unwrap() {
                println!("    {:>6} {}", t["adet"], t["ad"].as_str().unwrap_or(""));
            }
        };
        let idler = |c: &mut postgres::Client, sql: &str| -> Vec<i64> { c.query(sql, &[]).unwrap().iter().map(|s| s.get(0)).collect() };
        let acik = idler(&mut c, "SELECT id FROM dosya WHERE yargi_turu = 2 AND durum_kod = 0");
        let listeli = idler(&mut c, "SELECT DISTINCT d.id FROM dosya d JOIN evrak e ON e.dosya_id = d.id WHERE d.yargi_turu = 2 AND d.durum_kod = 0");
        let talepli = idler(&mut c, "SELECT DISTINCT dosya_id FROM evrak WHERE btrim(evrak_turu) = 'Avukat Portal Haciz Talebi'");
        let son90 = idler(&mut c, "SELECT DISTINCT dosya_id FROM evrak WHERE btrim(evrak_turu) = 'Avukat Portal Haciz Talebi' AND evrak_tarihi >= now() - interval '90 days'");
        for (ad, kume) in [
            ("bütün açık icra dosyaları", &acik),
            ("evrak listesi kayıtlı açık dosyalar", &listeli),
            ("portal haciz talebi olan dosyalar", &talepli),
            ("son 90 günde portal haciz talebi olan dosyalar", &son90),
        ] {
            let t0 = std::time::Instant::now();
            let v = tahmin(&mut c, kume, Secenek::default(), bugun).unwrap();
            yaz(&format!("{ad} ({} dosya; hesap {:.1} sn)", kume.len(), t0.elapsed().as_secs_f32()), &v);
        }
        yaz("evrak listesi kayıtlı açık dosyalar + konu belgeleri", &tahmin(&mut c, &listeli, Secenek { banka_cevabi: false, konu: true, ..Default::default() }, bugun).unwrap());
        yaz("evrak listesi kayıtlı açık dosyalar + banka cevapları", &tahmin(&mut c, &listeli, Secenek { banka_cevabi: true, konu: false, ..Default::default() }, bugun).unwrap());
        let v = tahmin(&mut c, &listeli, Secenek::default(), bugun).unwrap();
        println!("--- isteğe bağlı gruplar (evrak listesi kayıtlı açık dosyalar): konu belgesi {} | banka cevabı {}", v["konu"], v["banka_cevabi"]);
        // Haciz adımı (zinciri) olduğu hâlde kapsam dışında kalan dosyalar: kullanıcı kararı gereği bunlara da istek atılmaz.
        let kurulan = hk::zincirleri_kur(&mut c, Some(listeli.clone()), bugun).unwrap();
        let zincirli: Vec<i64> = kurulan.iter().filter(|(_, k)| !k.zincirler.is_empty()).map(|(d, _)| *d).collect();
        for (ad, kume) in [("haciz adımı (zinciri) olan açık dosyalar", &zincirli), ("portal haciz talebi olan dosyalar", &talepli)] {
            let k = crate::icra_sorgu_liste::dosya_kapsami(&mut c, kume, bugun).unwrap();
            println!(
                "--- {ad}: {} | kesinleşmiş {} | istek atılmayan {} ({}) → {:?} | UYAP'ta denetlenebilir {}",
                kume.len(), k.kapsamda.len(), k.disi_toplam(), k.aciklama(), k.disi, k.denetlenebilir.len()
            );
            // "Kesinleşmeyi UYAP'ta denetle" seçilirse bu küme için tahmin
            yaz(&format!("{ad} + kesinleşmeyi UYAP'ta denetle"), &tahmin(&mut c, kume, Secenek { kesinlesme: true, ..Default::default() }, bugun).unwrap());
        }
        // "Kesinleşmemiş" görünen ama haciz adımı olan dosyalar neden öyle görünüyor? (MTS kökeni, ödeme emri tebligatı
        // kaydı, UYAP kesinleşmesinin okunup okunmadığı, borçluların programdaki durumu; işlemi yapılmış haciz var mı.)
        use crate::icra_sorgu_liste::Disi;
        let k = crate::icra_sorgu_liste::dosya_kapsami(&mut c, &zincirli, bugun).unwrap();
        let islemli: HashSet<i64> = kurulan.iter().filter(|(_, x)| x.zincirler.iter().any(|z| z.islem_sonucu.is_some())).map(|(d, _)| *d).collect();
        let mts = crate::icra_api::MTS_KAYNAKLI_SQL;
        let dokum_sql = format!(
            "SELECT {mts},
                    EXISTS (SELECT 1 FROM tebligat_barkod tb WHERE tb.dosya_id = d.id AND tb.tebligat_turu = 'Ödeme Emri'),
                    COALESCE((SELECT bool_or(x.uyap_kesinlesti IS NOT NULL) FROM dosya_taraf x
                               WHERE x.dosya_id = d.id AND x.rol = 'borclu' AND x.uyapta_gorulmedi IS NULL), false),
                    COALESCE((SELECT string_agg(DISTINCT CASE WHEN x.kesinlesme_durumu = '' THEN '(boş)' WHEN x.kesinlesme_durumu LIKE 'durd\\_%' THEN 'durdurulmuş'
                                                              ELSE x.kesinlesme_durumu END, ' + ')
                                FROM dosya_taraf x WHERE x.dosya_id = d.id AND x.rol = 'borclu' AND x.uyapta_gorulmedi IS NULL), '(borçlu yok)'),
                    extract(year FROM d.acilis_tarihi)::int >= 2026, d.id
               FROM dosya d WHERE d.id = ANY($1)"
        );
        for (ad, neden) in [("takibi kesinleşmemiş", Disi::Kesinlesmemis), ("itirazlı / durdurulmuş", Disi::Durmus)] {
            let idler: Vec<i64> = k.neden.iter().filter(|(_, n)| **n == neden).map(|(d, _)| *d).collect();
            let mut say: std::collections::BTreeMap<(bool, bool, bool, String, bool), (usize, usize)> = Default::default();
            for s in c.query(&dokum_sql, &[&idler]).unwrap() {
                let e = say.entry((s.get(0), s.get(1), s.get(2), s.get(3), s.get(4))).or_default();
                e.0 += 1;
                e.1 += islemli.contains(&s.get::<_, i64>(5)) as usize;
            }
            let islemli_n = idler.iter().filter(|d| islemli.contains(d)).count();
            println!("--- haciz adımı olup kapsam dışı ({ad}) {} dosya; işlemi yapılmış haczi olan {}", idler.len(), islemli_n);
            println!("    {:>5} {:>8}  MTS'den  ödeme emri kaydı  UYAP okundu  2026 açılış  borçlu durumları", "dosya", "işlemli");
            let mut satirlar: Vec<_> = say.into_iter().collect();
            satirlar.sort_by(|a, b| b.1 .0.cmp(&a.1 .0));
            for ((m, oe, uy, durum, yeni), (n, i)) in satirlar {
                let e = |b: bool| if b { "evet" } else { "hayır" };
                println!("    {n:>5} {i:>8}  {:<7}  {:<16}  {:<11}  {:<11}  {durum}", e(m), e(oe), e(uy), e(yeni));
            }
        }
    }

    #[test]
    fn belge_tanima_ve_kimlik() {
        assert!(belge_mi(b"%PDF-1.4") && belge_mi(b"PK\x03\x04udf") && belge_mi(&[0xFF, 0xD8, 0xFF, 0xE0]) && belge_mi(b"II*\0tiff"));
        assert!(!belge_mi(b"<html>oturum</html>") && !belge_mi(b"{\"error\":\"x\"}") && !belge_mi(b"") && !belge_mi(b"  <!DOCTYPE html>"));
        // Başında önek olan PDF, düz XML UDF, RTF ve GIF de belgedir; içinde "<content" geçen HTML değildir.
        assert!(belge_mi(b"\xEF\xBB\xBF\n%PDF-1.7") && belge_mi(b"<?xml version=\"1.0\"?><template format_id=\"1.8\"><content>") && belge_mi(b"{\\rtf1") && belge_mi(b"GIF89a"));
        assert!(!belge_mi(b"<html><body><content>x</content></body></html>") && !belge_mi(b"Beklenmeyen bir hata olustu"));
        // Evrak kimliği: evrakın kendisi; banka cevabında cevabı taşıyan ek (.pdf önce, yoksa .eyp); eki olmayan / yalnız
        // e-posta ve HTML ekli cevapta ana evrak. Düzleştirilmiş ek satırları ("7-ek1") haritaya girmez.
        let liste = vec![
            json!({"birimEvrakNo": 5, "evrakId": "e5", "tur": "Tensip zaptı", "ekEvrakListesi": [{"evrakId": "e5k", "sira": 1, "ekTuru": "Kararla İlişkili Tensip"}]}),
            json!({"birimEvrakNo": 7, "evrakId": 70, "tur": "89/1 Haciz İhbarnamesi Cevabı", "ekEvrakListesi": [{"evrakId": "e7a", "sira": 1, "ekTuru": "gelen_kep_gönderisi.eml"}, {"evrakId": "e7b", "sira": 2, "ekTuru": "CEVAP.EYP"}]}),
            json!({"birimEvrakNo": "7-ek1", "evrakId": "e7a", "tur": "89/1 Haciz İhbarnamesi Cevabı (ek)"}),
            json!({"birimEvrakNo": 8, "evrakId": "e8", "tur": "Bankadan Gelen Cevap Yazısı", "ekEvrakListesi": [{"evrakId": "e8a", "sira": 1, "ekTuru": "a.eml"}, {"evrakId": "e8b", "sira": 2, "ekTuru": "govde.html"}]}),
        ];
        let h = kimlik_haritasi(&liste);
        assert_eq!(h.len(), 3);
        let kimlik = |no: i32, tur: &'static str| belge_kimligi(&Hedef { evrak_no: no, tur, grup: None }, &h);
        assert_eq!((kimlik(5, "tensip"), kimlik(7, "banka_cevap"), kimlik(8, "banka_cevap"), kimlik(9, "talep")), (Some("e5".into()), Some("e7b".into()), Some("e8".into()), None));
        assert_eq!((tur_adi("sgk"), tur_adi("uydurma")), ("SGK haciz raporu", "belge"));
    }
}
