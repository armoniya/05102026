//! Toplu sorgu sırası (28.11.2026; plan `Desktop\süreçler\sorgu haciz satış sekmeleri.md`, 2. aşama).
//!
//! Sorgu sekmesi UYAP'a istek atmaz; sorgulama sekmenin içinden, "Sorgula…" ile yapılır:
//!   1. Plan ([`planla`]): süzgeçteki (ya da seçili) borçlular için seçilen türlerden hangilerinin sorulacağı. Taze
//!      sonucu olan, zaten sırada bekleyen ve o borçluda yapılamayan (kurumda Firma; kurumda il isteyen İcra Dosyası)
//!      türler atlanır. Dosyanın bugünkü ücretsiz hakkına sığmayan sorgular sonraki günlere ayrılır. İstek ve süre
//!      tahmini başlamadan önce gösterilir.
//!   2. Sıraya alma ([`siraya_al`]): kalemler `sorgu_sirasi` tablosuna yazılır (kalıcı).
//!   3. Çalıştırma ([`calistir`], `Mod::Sorgu`): dosya dosya, tek dosya sorgusunun adımlarıyla
//!      (`borclu_sorgu::sorgu_adimi`: kesinleşme → hak → sorgu → kayıt). Hak biten dosyanın kalanı sırada bekler;
//!      ücretli sorguya girilmez. Bugün hakkı bittiği bilinen dosyaya hiç istek atılmaz ([`bekleyen_dosyalar`]).
//!   4. Sonuç ([`sonuclari_isle`]): her kalem kapanır (yapıldı / atlandı / hata) ya da sırada bekler.
//!
//! Sıra: dosyalar sıraya giriş sırasıyla (listedeki sıra). Dosyanın içinde TÜR önceliklidir
//! (`icra_sorgu_liste::ONCELIK`: hak harcamayan ve en çok işe yarayan önce): önce bütün borçluların SGK'sı, sonra
//! araçları, tapuları … Böylece günlük beş hak en değerli sorgulara gider. Her dosya ayrı sorgulanır (kullanıcı
//! kararı: aynı kişi başka dosyada sorgulanmış olsa da haciz her dosyadan ayrı uygulanır).
//!
//! Hak kuralı: her tür en az bir kalan hak ister (SGK harcamaz, ama hak bitmişken o da sorulmaz: ücretli sorguya
//! düşme olasılığı sınanmadı). SGK dışındaki türler bir hak sayılır (TAKBİS yalnız taşınmaz bulunca düşürür; plan en
//! kötü durumu sayar).
//!
//! Uçlar (`/__cu__/veri/…`, `icra_api::dagit`):
//!   GET  sorgu_plani       ?<süzgeçler>&turler=a,b&eksik=1&secim=<borçlu bağları> — tahmin
//!   POST sorgu_plani       {sorgu_sirala ile aynı gövde} — tahmin (arayüz bunu kullanır)
//!   POST sorgu_sirala      {suzgec: {…}, turler: […], eksik: bool, secim: […]} — sıraya alır
//!   GET  sorgu_sirasi      — bekleyenlerin özeti ve bugünkü çalıştırmanın tahmini
//!   POST sorgu_sira_bosalt — bekleyenleri sıradan çıkarır (yapılmış sorgular silinmez)

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use postgres::GenericClient;
use serde_json::{json, Value};

use crate::borclu_sorgu::{AdimSonucu, SorguIstegi};
use crate::icra_guncelle::{ag_hatasi_mi, guncel_kimlik, mola, uyap_reddi, vt, Tarama, Uyap, YazilanDosya, ISTEK_ARASI_SN, MOLA_HER_DOSYA, MOLA_SN, SAYFA_BOYU};
use crate::icra_sorgu_liste::{bugunku_haklar, Filtre, Satir, ONCELIK, TURLER};

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// Dosyanın günlük ücretsiz sorgu hakkı (UYAP `ucretsizSorguLimit`). Bugün sorgu yapılmamış dosyada bu varsayılır.
pub const UCRETSIZ_HAK: i64 = 5;
/// Sebebi bilinmeden bu kadar çalıştırmada yapılamayan kalem "hata" olur (sonsuza dek denenmez).
const DENEME_SINIRI: i32 = 3;

/// Türün hak maliyeti: SGK alt sorguları hak harcamaz (canlı 28.11.2026); ötekiler 1 sayılır.
pub fn hak_maliyeti(tur: &str) -> i64 {
    if tur == "sgk" {
        0
    } else {
        1
    }
}

fn tur_bul(k: &str) -> Option<&'static str> {
    TURLER.iter().map(|t| t.0).find(|t| *t == k)
}

fn tur_adi(k: &str) -> &'static str {
    TURLER.iter().find(|t| t.0 == k).map(|t| t.1).unwrap_or("Sorgu")
}

fn oncelik(tur: &str) -> usize {
    ONCELIK.iter().position(|o| *o == tur).unwrap_or(usize::MAX)
}

/// İstenen türler, öncelik sırasıyla ve tekrarsız. Boş ya da geçersizse hata.
pub fn turleri_coz<'a>(istenen: impl Iterator<Item = &'a str>) -> Result<Vec<&'static str>, String> {
    let mut secilen: Vec<&'static str> = Vec::new();
    for k in istenen.map(str::trim).filter(|k| !k.is_empty()) {
        let t = tur_bul(k).ok_or_else(|| format!("Sorgu türü geçersiz: {k}"))?;
        if !secilen.contains(&t) {
            secilen.push(t);
        }
    }
    if secilen.is_empty() {
        return Err("Sorgu türü seçilmedi.".into());
    }
    Ok(ONCELIK.iter().copied().filter(|t| secilen.contains(t)).collect())
}

// ── Plan (saf) ──────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub struct Kalem {
    pub dosya: i64,
    pub bag: i64,
    pub tur: &'static str,
    /// Dosyanın bugünkü hakkına sığıyor mu (sığmayan sonraki günlere kalır).
    pub bugun: bool,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Plan {
    /// Sıraya eklenecek yeni kalemler (listedeki sırayla).
    pub kalemler: Vec<Kalem>,
    /// Sırada zaten bekleyen kalemler (hak dağıtımında önce onlar sayılır).
    pub mevcut: Vec<Kalem>,
    /// Kapsamdaki borçlu satırı.
    pub satir: usize,
    /// Taze sonucu olduğu için sorulmayan (borçlu × tür).
    pub taze: usize,
    /// Zaten sırada bekleyen (borçlu × tür).
    pub sirada: usize,
    /// Kurum borçluda İcra Dosyası (UYAP il ister; toplu sorguda sorulmaz, dosya kartından yapılır).
    pub il_gerekli: usize,
    /// İstek atılmayan borçlular (kullanıcı kararları 29.11.2026): kesinleşmediği kesin bilinen, itirazlı / durdurulmuş /
    /// elle durumlu, pasif.
    pub kesinlesmemis: usize,
    pub durmus: usize,
    pub pasif: usize,
    /// Kesinleşmesi belirsiz borçlular: plana KENDİLİĞİNDEN girer (`denetlenecek`); iş, dosyayı UYAP'tan alırken
    /// kesinleşmeyi orada denetler, kesinleşmişse sorar. Kullanıcı denetimi kapatırsa plana girmezler (`denetlenebilir`).
    pub denetlenecek: usize,
    pub denetlenebilir: usize,
    /// Kapsamın dosyaları: yeni kalemi ya da sırada bekleyen kalemi olan (istek atılabilir) borçluların dosyaları.
    /// "Başlat" yalnız bunları çalıştırır; sıranın geri kalanı "Sıra → Devam et"tedir (02.12.2026: seçili dosyanın
    /// sıradaki kalemleri "yeni sorgu yok" diye başlatılamıyordu).
    pub kapsam_dosyalar: HashSet<i64>,
}

/// Bugünkü hakkın dağıtımı: her dosyada kalemler tür önceliğiyle (eşit türde verilen sırayla) hak alır; hakkı kalmayan
/// dosyanın kalanı bugün çalışmaz. `haklar`: dosyaların bugün bilinen kalan hakkı (yoksa tam hak).
pub fn hak_dagit(kalemler: &mut [Kalem], haklar: &HashMap<i64, i64>) {
    let mut sira: Vec<usize> = (0..kalemler.len()).collect();
    sira.sort_by_key(|&i| (oncelik(kalemler[i].tur), i));
    let mut kalan: HashMap<i64, i64> = HashMap::new();
    for i in sira {
        let dosya = kalemler[i].dosya;
        let h = kalan.entry(dosya).or_insert_with(|| haklar.get(&dosya).copied().unwrap_or(UCRETSIZ_HAK));
        kalemler[i].bugun = *h >= 1;
        if kalemler[i].bugun {
            *h -= hak_maliyeti(kalemler[i].tur);
        }
    }
}

/// Süzgeçteki satırlar için sorgu planı. `turler` öncelik sırasında olmalı ([`turleri_coz`]). `yalniz_eksik`: tazelik
/// süresi içinde sonucu olan tür sorulmaz; değilse yalnız BUGÜN sorgulanmış olan sorulmaz (aynı gün ikinci sorgu yalnız
/// dosya kartından, iki tıkla). `mevcut`: sırada zaten bekleyen kalemler; bugünkü hak önce onlara ayrılır.
///
/// İstek atılmayan borçlular (`Satir::engel`) plana girmez. Kesinleşmesi belirsiz borçlular (`Satir::denetlenecek`)
/// `denetle` açıkken (varsayılan) plana girer: sorgu adımı önce kesinleşmeyi UYAP'ta denetler
/// (`borclu_sorgu::sorgu_adimi`, dosya başına 1 istek; sonucu Kesinleştirme sekmesindeki değere de yazar), kesinleşmişse
/// sorar, değilse başka istek atmaz.
pub fn planla(satirlar: &[Satir], turler: &[&'static str], yalniz_eksik: bool, tazelik: i64, mevcut: Vec<Kalem>, haklar: &HashMap<i64, i64>, denetle: bool) -> Plan {
    use crate::icra_sorgu_liste::Disi;
    let mut p = Plan { satir: satirlar.len(), ..Plan::default() };
    for s in satirlar {
        match s.engel {
            None => {}
            Some(n) => {
                match n {
                    Disi::Durmus => p.durmus += 1,
                    Disi::Pasif => p.pasif += 1,
                    _ => p.kesinlesmemis += 1,
                }
                continue;
            }
        }
        if s.denetlenecek {
            if !denetle {
                p.denetlenebilir += 1;
                continue;
            }
            p.denetlenecek += 1;
        }
        for &tur in turler {
            if tur == "firma" && s.kurum {
                continue;
            }
            if tur == "icra_dosyasi" && s.kurum {
                p.il_gerekli += 1;
                continue;
            }
            if s.sirada.contains_key(tur) {
                p.sirada += 1;
                p.kapsam_dosyalar.insert(s.dosya);
                continue;
            }
            if let Some(h) = s.sorgu.get(tur).filter(|h| h.durum != "engel") {
                if h.gun <= if yalniz_eksik { tazelik } else { 0 } {
                    p.taze += 1;
                    continue;
                }
            }
            p.kalemler.push(Kalem { dosya: s.dosya, bag: s.bag, tur, bugun: false });
            p.kapsam_dosyalar.insert(s.dosya);
        }
    }
    let n = mevcut.len();
    let mut hepsi = mevcut;
    hepsi.append(&mut p.kalemler);
    hak_dagit(&mut hepsi, haklar);
    p.kalemler = hepsi.split_off(n);
    p.mevcut = hepsi;
    p
}

/// Bugün çalışacak kalemler için en az istek ve süre (araç / tapu ayrıntı istekleri hariç: sayısı bulunan varlığa
/// bağlıdır). Dosya başına: ilk hak okuması (1) + her hak harcayan sorgu için sorgu ve ardından hak okuması (2) + SGK'da
/// alt sorgular ve sonundaki hak okuması + gerekiyorsa kesinleşen borçlular (1). Kesinleşen borçlu listesi, dosyanın
/// sıradaki borçlularından birinin bile kesinleşmesi ya da UYAP kimliği kayıtlı değilse okunur (`hazir`:
/// [`hazir_borclular`]; bugüne sığmayan kalemin borçlusu da sayılır, sorgu adımı dosyanın bekleyen bütün kalemlerini
/// alır). Döner: (istek, saniye, dosya).
pub fn istek_tahmini<'a>(kalemler: impl Iterator<Item = &'a Kalem>, sgk_alt: usize, acik_dosya: usize, hazir: &HashSet<i64>) -> (usize, u64, usize) {
    let mut dosya_istek: HashMap<i64, usize> = HashMap::new();
    let mut liste_gerekli: HashSet<i64> = HashSet::new();
    for k in kalemler {
        if !hazir.contains(&k.bag) {
            liste_gerekli.insert(k.dosya);
        }
        if k.bugun {
            *dosya_istek.entry(k.dosya).or_insert(1) += if k.tur == "sgk" { sgk_alt + 1 } else { 2 };
        }
    }
    for (dosya, istek) in dosya_istek.iter_mut() {
        if liste_gerekli.contains(dosya) {
            *istek += 1;
        }
    }
    let n = dosya_istek.len();
    // Dosyaları UYAP'ta bulma (`icra_guncelle::secili_kayitlar`): tek tek aramak ya da açık dosya listesini bir kez
    // almak, hangisi azsa.
    let liste = acik_dosya.div_ceil(SAYFA_BOYU).max(1);
    let bulma = if n > liste { liste } else { n };
    let istek = bulma + dosya_istek.values().sum::<usize>();
    let sure = (istek as f64 * ISTEK_ARASI_SN) as u64 + (n / MOLA_HER_DOSYA) as u64 * MOLA_SN;
    (istek, sure, n)
}

/// Kalemlerin hepsinin bitmesi için gereken en az gün (bugün dahil): dosya başına günde `UCRETSIZ_HAK` hak.
pub fn gun_tahmini<'a>(kalemler: impl Iterator<Item = &'a Kalem>) -> i64 {
    let mut kalan: HashMap<i64, i64> = HashMap::new();
    let mut var = false;
    for k in kalemler {
        var = true;
        let e = kalan.entry(k.dosya).or_insert(0);
        if !k.bugun {
            // Hak harcamayan tür de olsa bugün çalışmadıysa en az bir gün daha gerekir.
            *e += hak_maliyeti(k.tur).max(1);
        }
    }
    if !var {
        return 0;
    }
    1 + kalan.values().map(|n| (n + UCRETSIZ_HAK - 1) / UCRETSIZ_HAK).max().unwrap_or(0)
}

// ── Veritabanı ──────────────────────────────────────────────────────────────────────────────────

/// Sırada bekleyen kalemler, sıraya giriş sırasıyla (`bugun` işareti dağıtılmamış).
fn sira_kalemleri<C: GenericClient>(c: &mut C) -> Result<Vec<Kalem>, String> {
    Ok(c.query("SELECT dosya_id, borclu_id, tur FROM sorgu_sirasi WHERE durum = 'bekliyor' ORDER BY eklenme, id", &[])
        .map_err(hata)?
        .iter()
        .filter_map(|r| tur_bul(&r.get::<_, String>(2)).map(|tur| Kalem { dosya: r.get(0), bag: r.get(1), tur, bugun: false }))
        .collect())
}

fn haklar_oku<C: GenericClient>(c: &mut C, bugun: NaiveDate) -> Result<HashMap<i64, i64>, String> {
    Ok(bugunku_haklar(c, None, bugun)?.into_iter().map(|(d, h)| (d, i64::from(h))).collect())
}

/// Sırada bekleyen kalemler, bugünkü hak dağıtılmış olarak.
pub fn sira_plani<C: GenericClient>(c: &mut C, bugun: NaiveDate) -> Result<Vec<Kalem>, String> {
    let mut k = sira_kalemleri(c)?;
    hak_dagit(&mut k, &haklar_oku(c, bugun)?);
    Ok(k)
}

/// İstek: süzgeç, seçim (borçlu bağları; boşsa süzgeçteki bütün satırlar), türler, "yalnız eksik ve eskiyenler".
pub struct Istek {
    pub filtre: Filtre,
    pub secim: Vec<i64>,
    pub turler: Vec<&'static str>,
    pub yalniz_eksik: bool,
    /// Tür alt sekmesinden ("Banka sorgula…"): (tür, o listenin süzgeci). Kapsam o listede görünen borçlulardır ve
    /// yalnız o tür sorulur.
    pub alt: Option<(&'static str, HashMap<String, String>)>,
    /// Kesinleşmesi belirsiz borçlular da sıraya alınsın (iş kesinleşmeyi UYAP'ta denetler). Varsayılan AÇIK.
    pub kesinlesme_denetle: bool,
    /// Toplu SGK sorgusunun alt sorguları (kullanıcı 13.12.2026: "alt sorgu kalemleri de seçilsin"). None: kayıtlı seçim.
    pub sgk_alt: Option<Vec<String>>,
}

/// `buro_ayar` anahtarı: toplu sorguda SGK'nın hangi alt sorguları yapılır (`["ssk_calisan", …]`). Sıraya alırken
/// yazılır; sıra çalışırken okunur (sıra kalemi alt sorgu tutmaz: son seçim bütün bekleyen SGK kalemlerine uygulanır).
pub const SGK_ALT_AYAR: &str = "toplu_sorgu_sgk_alt";

/// Geçerli alt sorgu kodları (ALT_SORGULAR sırasıyla, tekrarsız).
pub fn sgk_alt_coz(v: &Value) -> Option<Vec<String>> {
    let a = v.as_array()?;
    Some(crate::sorgu_sgk::ALT_SORGULAR.iter().map(|x| x.0).filter(|k| a.iter().any(|y| y.as_str() == Some(*k))).map(String::from).collect())
}

/// Kayıtlı toplu SGK alt sorgu seçimi; kayıt yoksa (ya da boşsa) hepsi.
pub fn toplu_sgk_alt<C: GenericClient>(c: &mut C) -> Result<Vec<String>, String> {
    let v = c.query_opt("SELECT deger FROM buro_ayar WHERE anahtar = $1", &[&SGK_ALT_AYAR]).map_err(hata)?.map(|r| r.get::<_, Value>(0));
    Ok(v.as_ref().and_then(sgk_alt_coz).filter(|a| !a.is_empty())
        .unwrap_or_else(|| crate::sorgu_sgk::ALT_SORGULAR.iter().map(|a| a.0.to_string()).collect()))
}

impl Istek {
    /// GET `sorgu_plani` sorgu dizgisinden.
    pub fn sorgudan(q: &HashMap<String, String>) -> Result<Istek, String> {
        let secim: Vec<i64> = q
            .get("secim")
            .map(String::as_str)
            .unwrap_or("")
            .split(',')
            .filter(|x| !x.trim().is_empty())
            .map(|x| x.trim().parse::<i64>().map_err(|_| "Seçim geçersiz.".to_string()))
            .collect::<Result<_, _>>()?;
        Ok(Istek {
            filtre: Filtre::oku(q),
            secim,
            turler: turleri_coz(q.get("turler").map(String::as_str).unwrap_or("").split(','))?,
            yalniz_eksik: q.get("eksik").is_none_or(|e| e != "0"),
            alt: None,
            kesinlesme_denetle: q.get("kesinlesme_denetle").is_none_or(|e| e != "0"),
            sgk_alt: None,
        })
    }

    /// POST `sorgu_sirala` gövdesinden: `{suzgec: {anahtar: değer}, turler: […], eksik: bool, secim: […]}`. Tür alt
    /// sekmesinden `{alt: "<tür>", suzgec: {o listenin süzgeci}, eksik}` gelir: türler verilse de yalnız o tür sorulur.
    pub fn govdeden(g: &Value) -> Result<Istek, String> {
        let mut q: HashMap<String, String> = HashMap::new();
        if let Some(o) = g["suzgec"].as_object() {
            for (k, v) in o {
                if let Some(s) = v.as_str() {
                    q.insert(k.clone(), s.to_string());
                }
            }
        }
        let secim: Vec<i64> = match &g["secim"] {
            Value::Null => Vec::new(),
            Value::Array(a) => a.iter().map(|x| x.as_i64().filter(|n| *n > 0)).collect::<Option<_>>().ok_or("Seçim geçersiz.")?,
            _ => return Err("Seçim liste olmalı.".into()),
        };
        let yalniz_eksik = g["eksik"].as_bool().unwrap_or(true);
        let kesinlesme_denetle = g["kesinlesme_denetle"].as_bool().unwrap_or(true);
        let sgk_alt = sgk_alt_coz(&g["sgk_alt"]);
        if let Some(alt) = g["alt"].as_str().filter(|a| !a.is_empty()) {
            let tur = tur_bul(alt).ok_or_else(|| format!("Sorgu türü geçersiz: {alt}"))?;
            // Ana listede yalnız dosya listesi süzgeci geçerlidir; ötekiler alt sekmenin kendi süzgeçleridir.
            let ana: HashMap<String, String> = q.iter().filter(|(k, _)| k.as_str() == "liste").map(|(k, v)| (k.clone(), v.clone())).collect();
            return Ok(Istek { filtre: Filtre::oku(&ana), secim, turler: vec![tur], yalniz_eksik, alt: Some((tur, q)), kesinlesme_denetle, sgk_alt: Self::sgk_denetle(tur == "sgk", sgk_alt)? });
        }
        let turler = g["turler"].as_array().ok_or("Sorgu türü seçilmedi.")?;
        let adlar: Vec<&str> = turler.iter().map(|x| x.as_str().ok_or("Sorgu türü geçersiz.")).collect::<Result<_, _>>()?;
        let turler = turleri_coz(adlar.into_iter())?;
        let sgk_alt = Self::sgk_denetle(turler.contains(&"sgk"), sgk_alt)?;
        Ok(Istek { filtre: Filtre::oku(&q), secim, turler, yalniz_eksik, alt: None, kesinlesme_denetle, sgk_alt })
    }

    fn sgk_denetle(sgk: bool, a: Option<Vec<String>>) -> Result<Option<Vec<String>>, String> {
        if sgk && a.as_ref().is_some_and(|a| a.is_empty()) {
            return Err("SGK için en az bir alt sorgu seçin.".into());
        }
        Ok(a.filter(|a| !a.is_empty()))
    }
}

fn plan_olustur<C: GenericClient>(c: &mut C, i: &Istek, bugun: NaiveDate) -> Result<(Plan, i64), String> {
    let (mut satirlar, ayar) = crate::icra_sorgu_liste::suzulmus_satirlar(c, &i.filtre, bugun)?;
    if let Some((tur, q)) = &i.alt {
        let baglar = crate::icra_sorgu_tur::suzulen_baglar(c, tur, q, bugun)?;
        satirlar.retain(|s| baglar.contains(&s.bag));
    }
    if !i.secim.is_empty() {
        let secim: HashSet<i64> = i.secim.iter().copied().collect();
        satirlar.retain(|s| secim.contains(&s.bag));
    }
    let mevcut = sira_kalemleri(c)?;
    let haklar = haklar_oku(c, bugun)?;
    Ok((planla(&satirlar, &i.turler, i.yalniz_eksik, ayar.tazelik_gun, mevcut, &haklar, i.kesinlesme_denetle), ayar.tazelik_gun))
}

/// Kalemlerin borçlularından kesinleşmesi UYAP'tan yakın zamanda okunmuş ve UYAP kimliği kayıtlı olanlar: hepsi
/// böyleyse sorgu adımı o dosyada kesinleşen borçlu listesini yeniden okumaz (`borclu_sorgu::sorgu_adimi`).
fn hazir_borclular<'a, C: GenericClient>(c: &mut C, kalemler: impl Iterator<Item = &'a Kalem>) -> Result<HashSet<i64>, String> {
    let baglar: Vec<i64> = kalemler.map(|k| k.bag).collect::<HashSet<_>>().into_iter().collect();
    let kosul = crate::borclu_sorgu::kayitli_kimlik_sql("x");
    Ok(c.query(&format!("SELECT x.id FROM dosya_taraf x WHERE x.id = ANY($1) AND {kosul}"), &[&baglar]).map_err(hata)?.iter().map(|r| r.get(0)).collect())
}


fn acik_dosya_sayisi<C: GenericClient>(c: &mut C) -> Result<usize, String> {
    let n: i64 = c.query_one("SELECT count(*) FROM dosya WHERE yargi_turu = 2 AND durum_kod = 0", &[]).map_err(hata)?.get(0);
    Ok(n.max(0) as usize)
}

fn plan_ozeti<C: GenericClient>(c: &mut C, p: &Plan, i: &Istek, tazelik: i64) -> Result<Value, String> {
    let turler = &i.turler;
    let sgk_alt = match &i.sgk_alt { Some(a) => a.clone(), None => toplu_sgk_alt(c)? };
    let acik = acik_dosya_sayisi(c)?;
    // "Başlat" yalnız kapsamın dosyalarını çalıştırır (o dosyaların sırada zaten bekleyen kalemleri dahil): UYAP yükü
    // onlarla hesaplanır.
    let sirada: Vec<&Kalem> = p.mevcut.iter().filter(|k| p.kapsam_dosyalar.contains(&k.dosya)).collect();
    let calisacak = || sirada.iter().copied().chain(p.kalemler.iter());
    let hazir = hazir_borclular(c, calisacak())?;
    let (istek, sure_sn, dosya_bugun) = istek_tahmini(calisacak(), sgk_alt.len(), acik, &hazir);
    let mut baslat: Vec<i64> = Vec::new();
    for k in calisacak().filter(|k| k.bugun) {
        if !baslat.contains(&k.dosya) {
            baslat.push(k.dosya);
        }
    }
    let bugun_n = p.kalemler.iter().filter(|k| k.bugun).count();
    let adet = |tur: &str| p.kalemler.iter().filter(|k| k.tur == tur).count();
    Ok(json!({
        "satir": p.satir,
        "borclu": p.kalemler.iter().map(|k| k.bag).collect::<HashSet<_>>().len(),
        "dosya": p.kalemler.iter().map(|k| k.dosya).collect::<HashSet<_>>().len(),
        "sorgu": p.kalemler.len(), "bugun": bugun_n, "sonra": p.kalemler.len() - bugun_n,
        "gun": gun_tahmini(p.mevcut.iter().chain(p.kalemler.iter())),
        "taze": p.taze, "sirada": p.sirada, "il_gerekli": p.il_gerekli,
        "kesinlesmemis": p.kesinlesmemis, "durmus": p.durmus, "pasif": p.pasif, "denetlenebilir": p.denetlenebilir, "denetlenecek": p.denetlenecek,
        "sira_bekleyen": p.mevcut.len(), "sira_bugun": sirada.iter().filter(|k| k.bugun).count(),
        "sira_sonra": sirada.iter().filter(|k| !k.bugun).count(), "baslat_dosyalar": baslat,
        "istek": istek, "sure_sn": sure_sn, "dosya_bugun": dosya_bugun, "tazelik_gun": tazelik,
        "turler": turler.iter().map(|t| json!({"kod": t, "adet": adet(t), "hak": hak_maliyeti(t)})).collect::<Vec<_>>(),
        "sgk_alt": sgk_alt.len(), "sgk_alt_secili": sgk_alt,
        "sgk_altlari": crate::sorgu_sgk::ALT_SORGULAR.iter().map(|a| json!({"kod": a.0, "ad": a.2})).collect::<Vec<_>>(),
        "ucretsiz_hak": UCRETSIZ_HAK, "istek_arasi_sn": ISTEK_ARASI_SN,
    }))
}

/// Başlatmadan önce tahmin: kaç sorgu, kaçı bugün / sonra, kaç istek, ne kadar süre.
pub fn plan_json<C: GenericClient>(c: &mut C, q: &HashMap<String, String>, bugun: NaiveDate) -> Result<Value, String> {
    let i = Istek::sorgudan(q)?;
    let (p, tazelik) = plan_olustur(c, &i, bugun)?;
    plan_ozeti(c, &p, &i, tazelik)
}

/// POST `sorgu_plani`: `sorgu_sirala` ile aynı gövde (seçim uzun olabildiği için arayüz bunu kullanır).
pub fn plan_govdeden<C: GenericClient>(c: &mut C, g: &Value, bugun: NaiveDate) -> Result<Value, String> {
    let i = Istek::govdeden(g)?;
    let (p, tazelik) = plan_olustur(c, &i, bugun)?;
    plan_ozeti(c, &p, &i, tazelik)
}

/// Planı sıraya yazar; döner: plan özeti + `eklenen`.
pub fn siraya_al(c: &mut postgres::Client, g: &Value, bugun: NaiveDate) -> Result<Value, String> {
    let i = Istek::govdeden(g)?;
    let (p, tazelik) = plan_olustur(c, &i, bugun)?;
    let ekleyen: String = g["ekleyen"].as_str().unwrap_or("").chars().take(150).collect();
    let mut tx = c.transaction().map_err(hata)?;
    let mut eklenen = 0u64;
    for k in &p.kalemler {
        eklenen += tx
            .execute(
                "INSERT INTO sorgu_sirasi (dosya_id, borclu_id, tur, ekleyen) VALUES ($1, $2, $3, $4)
                 ON CONFLICT (borclu_id, tur) WHERE durum = 'bekliyor' DO NOTHING",
                &[&k.dosya, &k.bag, &k.tur, &ekleyen],
            )
            .map_err(hata)?;
    }
    tx.commit().map_err(hata)?;
    if let Some(a) = &i.sgk_alt {
        c.execute(
            "INSERT INTO buro_ayar (anahtar, deger) VALUES ($1, $2)
             ON CONFLICT (anahtar) DO UPDATE SET deger = EXCLUDED.deger, guncellendi = now()",
            &[&SGK_ALT_AYAR, &json!(a)],
        )
        .map_err(hata)?;
    }
    let mut v = plan_ozeti(c, &p, &i, tazelik)?;
    v["eklenen"] = json!(eklenen);
    Ok(v)
}

/// Sırada bekleyen kalemlerden borçlusuna artık istek atılmayacak olanları "atlandı" diye kapatır: sıraya alındıktan
/// sonra takibi itirazlı / durdurulmuş duruma geçen ya da kesinleşmediği kesin bilinen borçlular (süre işliyor,
/// tebligat sonuçlanmamış, UYAP'ta yakın zamanda kesinleşmediği görülmüş; kural `icra_sorgu_liste::kesinlesme_karari`,
/// kullanıcı kararları 29.11.2026). Çalıştırmanın BAŞINDA çağrılır: o dosyalar UYAP'ta aranmaz bile. Kesinleşmesi
/// belirsiz borçlunun kalemi kapatılmaz: sorgu adımı kesinleşmeyi UYAP'ta denetler. Dönen: kapatılan kalem sayısı.
pub fn kapsam_disi_kalemleri_kapat<C: GenericClient>(c: &mut C, bugun: NaiveDate) -> Result<usize, String> {
    use crate::icra_sorgu_liste::{kesinlesme_karari, Bekleme, Disi, KesinlesmeBilgisi};
    let bekleyen = c
        .query(
            "SELECT q.id, x.uyap_kesinlesti, x.kesinlesme_durumu, x.uyap_kesinlesme_zamani::date, x.kesinlesme_tarihi, x.tebligat_durumu
               FROM sorgu_sirasi q JOIN dosya_taraf x ON x.id = q.borclu_id WHERE q.durum = 'bekliyor' ORDER BY q.id",
            &[],
        )
        .map_err(hata)?;
    let mut n = 0;
    for k in &bekleyen {
        let kb = KesinlesmeBilgisi { uyap: k.get(1), durum: k.get(2), uyap_gunu: k.get(3), tarih: k.get(4), tebligat: k.get(5) };
        let karar = kesinlesme_karari(&kb, bugun);
        let neden = match (karar.engel, karar.bekleme) {
            (None, _) => continue,
            (Some(Disi::Durmus), _) => crate::borclu_sorgu::DURMUS_NEDENI,
            (_, Some(Bekleme::UyaptaGoruldu)) => "UYAP'ta takibi kesinleşmiş görünmüyor",
            (_, Some(Bekleme::SureIsliyor)) => "kesinleşme süresi işliyor",
            (_, Some(Bekleme::Tebligat)) => "ödeme emri tebligatı sonuçlanmamış",
            _ => "takibi kesinleşmemiş",
        };
        n += c
            .execute(
                "UPDATE sorgu_sirasi SET durum = 'atlandi', neden = $2, guncelleme = now() WHERE id = $1 AND durum = 'bekliyor'",
                &[&k.get::<_, i64>(0), &neden],
            )
            .map_err(hata)? as usize;
    }
    Ok(n)
}

/// Bekleyen kalemi olan ve BUGÜN çalıştırılabilecek dosyalar (sıraya giriş sırasıyla) ile hakkı bittiği için bugün
/// çalıştırılamayacak dosya sayısı. Bugün hakkı bittiği bilinen dosya listeye girmez: ona istek atılmaz.
pub fn bekleyen_dosyalar<C: GenericClient>(c: &mut C, bugun: NaiveDate) -> Result<(Vec<i64>, usize), String> {
    let k = sira_plani(c, bugun)?;
    let (mut bugunku, mut gorulen, mut hepsi) = (Vec::new(), HashSet::new(), HashSet::new());
    for x in &k {
        hepsi.insert(x.dosya);
        if x.bugun && gorulen.insert(x.dosya) {
            bugunku.push(x.dosya);
        }
    }
    let bekleyen = hepsi.len() - bugunku.len();
    Ok((bugunku, bekleyen))
}

/// Sıranın özeti: bekleyen kalemler, bugünkü çalıştırmanın tahmini ve bugünkü sonuçlar.
pub fn sira_ozeti<C: GenericClient>(c: &mut C, bugun: NaiveDate) -> Result<Value, String> {
    let k = sira_plani(c, bugun)?;
    let acik = acik_dosya_sayisi(c)?;
    let hazir = hazir_borclular(c, k.iter())?;
    let sgk_alt = toplu_sgk_alt(c)?.len();
    let (istek, sure_sn, dosya_bugun) = istek_tahmini(k.iter(), sgk_alt, acik, &hazir);
    let bugun_n = k.iter().filter(|x| x.bugun).count();
    let dosyalar: HashSet<i64> = k.iter().map(|x| x.dosya).collect();
    let r = c
        .query_one(
            "SELECT count(*) FILTER (WHERE durum = 'yapildi'), count(*) FILTER (WHERE durum = 'atlandi'), count(*) FILTER (WHERE durum = 'hata')
               FROM sorgu_sirasi WHERE guncelleme::date = $1",
            &[&bugun],
        )
        .map_err(hata)?;
    let nedenler: Vec<Value> = c
        .query(
            "SELECT durum, neden, count(*) FROM sorgu_sirasi WHERE durum IN ('atlandi', 'hata') AND guncelleme::date = $1 AND neden <> ''
              GROUP BY 1, 2 ORDER BY 3 DESC, 2 LIMIT 8",
            &[&bugun],
        )
        .map_err(hata)?
        .iter()
        .map(|x| json!({"durum": x.get::<_, String>(0), "neden": x.get::<_, String>(1), "adet": x.get::<_, i64>(2)}))
        .collect();
    let turler: Vec<Value> = ONCELIK
        .iter()
        .map(|t| (t, k.iter().filter(|x| x.tur == *t).count()))
        .filter(|(_, n)| *n > 0)
        .map(|(t, n)| json!({"kod": t, "ad": tur_adi(t), "adet": n}))
        .collect();
    Ok(json!({
        "bekleyen": k.len(), "bekleyen_dosya": dosyalar.len(), "bugun": bugun_n, "sonra": k.len() - bugun_n,
        "dosya_bugun": dosya_bugun, "hak_bekleyen_dosya": dosyalar.len() - dosya_bugun, "gun": gun_tahmini(k.iter()),
        "istek": istek, "sure_sn": sure_sn, "istek_arasi_sn": ISTEK_ARASI_SN, "turler": turler,
        "bugun_yapilan": r.get::<_, i64>(0), "bugun_atlanan": r.get::<_, i64>(1), "bugun_hata": r.get::<_, i64>(2), "nedenler": nedenler,
    }))
}

/// Bekleyen kalemleri sıradan çıkarır (yapılmış sorgular silinmez).
pub fn sirayi_bosalt<C: GenericClient>(c: &mut C) -> Result<u64, String> {
    c.execute("UPDATE sorgu_sirasi SET durum = 'iptal', neden = 'sıra boşaltıldı', guncelleme = now() WHERE durum = 'bekliyor'", &[]).map_err(hata)
}

/// Dosyanın bekleyen kalemleri, yapılacakları sırayla: (borçlu bağı, tür). Tür öncelikli; eşit türde sıraya giriş sırası.
pub fn dosya_isleri<C: GenericClient>(c: &mut C, dosya: i64) -> Result<Vec<(i64, String)>, String> {
    let mut out: Vec<(i64, String)> = c
        .query("SELECT borclu_id, tur FROM sorgu_sirasi WHERE dosya_id = $1 AND durum = 'bekliyor' ORDER BY eklenme, id", &[&dosya])
        .map_err(hata)?
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    // Kararlı sıralama: eşit önceliktekiler sıraya giriş sırasını korur.
    out.sort_by_key(|x| oncelik(&x.1));
    Ok(out)
}

/// Çalıştırmanın sonuçları (kalem sayıları).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Sonuc {
    pub yapildi: usize,
    /// Hak bittiği için sırada bekleyen.
    pub hak_bekliyor: usize,
    pub atlandi: usize,
    pub hata: usize,
    /// Yapılamadı; sırada, yeniden denenecek.
    pub yeniden: usize,
    /// İşlenemeden sırada kaldı (bağlantı koptu, durduruldu, UYAP yanıt vermedi).
    pub kaldi: usize,
    /// Tür → (kayıt var, kayıt yok).
    pub turler: HashMap<String, (usize, usize)>,
    /// Atlanma / hata nedeni → adet.
    pub nedenler: HashMap<String, usize>,
    /// Kesinleşen borçlu listesi okunmadan (kayıtlı kesinleşme ve UYAP kimliğiyle) işlenen dosya: dosya başına 1 istek az.
    pub liste_okunmayan: usize,
}

impl Sonuc {
    fn ekle(&mut self, o: Sonuc) {
        self.yapildi += o.yapildi;
        self.hak_bekliyor += o.hak_bekliyor;
        self.atlandi += o.atlandi;
        self.hata += o.hata;
        self.yeniden += o.yeniden;
        self.kaldi += o.kaldi;
        self.liste_okunmayan += o.liste_okunmayan;
        for (k, (v, y)) in o.turler {
            let e = self.turler.entry(k).or_default();
            e.0 += v;
            e.1 += y;
        }
        for (k, n) in o.nedenler {
            *self.nedenler.entry(k).or_default() += n;
        }
    }

    /// Tek satırlık özet (bitiş mesajı).
    pub fn ozet(&self) -> String {
        let mut m = format!("{} sorgu yapıldı", self.yapildi);
        if self.hak_bekliyor > 0 {
            m.push_str(&format!("; {} sorgu hak bittiği için sırada bekliyor", self.hak_bekliyor));
        }
        if self.atlandi > 0 {
            m.push_str(&format!("; {} sorgu atlandı", self.atlandi));
        }
        if self.hata > 0 {
            m.push_str(&format!("; {} sorguda hata", self.hata));
        }
        if self.yeniden + self.kaldi > 0 {
            m.push_str(&format!("; {} sorgu yapılamadı, sırada", self.yeniden + self.kaldi));
        }
        m + "."
    }

    /// Rapor satırları: özet, tür tür sonuçlar, bekleyenler ve nedenler.
    pub fn satirlar(&self) -> Vec<String> {
        let mut out = vec![format!("{} Sorgu sırası: {}", if self.hata + self.yeniden + self.kaldi > 0 { "⚠️" } else { "✔" }, self.ozet())];
        for tur in ONCELIK {
            if let Some((var, yok)) = self.turler.get(tur) {
                out.push(format!("{}: {} sorgu — {var} kayıt var, {yok} kayıt yok", tur_adi(tur), var + yok));
            }
        }
        if self.hak_bekliyor > 0 {
            out.push(format!(
                "Hak bittiği için bekleyen {} sorgu sırada duruyor; yarın “Devam et” ile sürer (ücretli sorguya girilmedi).",
                self.hak_bekliyor
            ));
        }
        let mut nedenler: Vec<(&String, &usize)> = self.nedenler.iter().collect();
        nedenler.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        if !nedenler.is_empty() {
            out.push(format!(
                "Atlanan ve hatalı sorguların nedenleri: {}.",
                nedenler.iter().take(8).map(|(n, a)| format!("{n} ({a})")).collect::<Vec<_>>().join("; ")
            ));
        }
        if self.yeniden + self.kaldi > 0 {
            out.push(format!("{} sorgu bu turda yapılamadı; sırada duruyor, “Devam et” ile yeniden denenir.", self.yeniden + self.kaldi));
        }
        if self.liste_okunmayan > 0 {
            out.push(format!(
                "Kesinleşmesi ve UYAP kimliği kayıtlı {n} dosyada kesinleşen borçlu listesi yeniden okunmadı ({n} istek az).",
                n = self.liste_okunmayan
            ));
        }
        out
    }
}

/// Dosyanın bekleyen kalemlerini çalıştırmanın sonucuna göre kapatır ya da bekletir.
///   • bugün o tür için sonuçlu sorgu kaydı var (bu çalıştırmada ya da gün içinde elle) → yapıldı;
///   • bu çalıştırmada UYAP hata / ret verdi (`basla`dan sonraki kayıt) → hata;
///   • adım yapılamayacağını bildirdi (takibi kesinleşmemiş, alacaklı vekili değiliz …) → atlandı;
///   • dosya ya da borçlu aktif değil → atlandı;
///   • dosyanın hakkı bitti → bekler, `hak_bitti` bugün olur (dosyaya bugün yeniden istek atılmaz);
///   • adım tamamlanamadı (`tamam` değil: bağlantı koptu / durduruldu) ya da UYAP yanıt vermedi → dokunulmaz;
///   • hiçbiri → bekler; `DENEME_SINIRI`. denemede "hata".
///
/// `basla`: adımın başladığı an (veritabanı saatiyle, epoch saniyesi).
pub fn sonuclari_isle<C: GenericClient>(c: &mut C, dosya: i64, basla: f64, adim: &AdimSonucu, tamam: bool, bugun: NaiveDate) -> Result<Sonuc, String> {
    let mut s = Sonuc::default();
    let hak_bitti = adim.hak.is_some_and(|h| h < 1);
    let kalemler = c
        .query(
            "SELECT q.id, q.borclu_id, q.tur, q.deneme, d.islem_durumu, x.islem_durumu
               FROM sorgu_sirasi q JOIN dosya d ON d.id = q.dosya_id JOIN dosya_taraf x ON x.id = q.borclu_id
              WHERE q.dosya_id = $1 AND q.durum = 'bekliyor' ORDER BY q.id",
            &[&dosya],
        )
        .map_err(hata)?;
    for k in &kalemler {
        let (id, bag, tur, deneme): (i64, i64, String, i32) = (k.get(0), k.get(1), k.get(2), k.get(3));
        let kayit = c
            .query_opt(
                "SELECT id, durum, hata_metni FROM borclu_sorgu
                  WHERE borclu_id = $1 AND sorgu_turu = $2 AND sorgulama_zamani::date = $3
                    AND (durum IN ('var', 'yok') OR extract(epoch FROM sorgulama_zamani)::float8 >= $4)
                  ORDER BY sorgulama_zamani DESC, id DESC LIMIT 1",
                &[&bag, &tur, &bugun, &basla],
            )
            .map_err(hata)?;
        let bildirilen = adim.atlanan.iter().find(|a| a.0 == bag && (a.1.is_empty() || a.1 == tur)).map(|a| a.2.clone());
        // (yeni durum, neden, sorgu kaydı, deneme artışı, hak bitti)
        let (durum, neden, sorgu, artis, bitti): (&str, String, Option<i64>, i32, bool) = if let Some(r) = kayit {
            let sonuc: String = r.get(1);
            if sonuc == "var" || sonuc == "yok" {
                s.yapildi += 1;
                let e = s.turler.entry(tur.clone()).or_default();
                if sonuc == "var" {
                    e.0 += 1;
                } else {
                    e.1 += 1;
                }
                ("yapildi", String::new(), Some(r.get(0)), 0, false)
            } else {
                s.hata += 1;
                let m: String = r.get(2);
                let neden = format!("UYAP: {}", if m.trim().is_empty() { sonuc.as_str() } else { m.trim() });
                ("hata", crate::icra_veri::kirp(&neden, 300), Some(r.get(0)), 0, false)
            }
        } else if let Some(neden) = bildirilen {
            s.atlandi += 1;
            ("atlandi", neden, None, 0, false)
        } else if k.get::<_, String>(4) != "aktif" || k.get::<_, String>(5) != "aktif" {
            s.atlandi += 1;
            ("atlandi", "dosya ya da borçlu aktif değil".into(), None, 0, false)
        } else if hak_bitti {
            s.hak_bekliyor += 1;
            ("bekliyor", format!("hak bitti ({})", bugun.format("%d.%m.%Y")), None, 0, true)
        } else if !tamam || adim.okunamadi.is_some() {
            s.kaldi += 1;
            continue;
        } else if deneme + 1 >= DENEME_SINIRI {
            s.hata += 1;
            ("hata", format!("{DENEME_SINIRI} denemede yapılamadı"), None, 1, false)
        } else {
            s.yeniden += 1;
            ("bekliyor", "yapılamadı; yeniden denenecek".into(), None, 1, false)
        };
        if durum == "atlandi" || durum == "hata" {
            *s.nedenler.entry(neden.clone()).or_default() += 1;
        }
        c.execute(
            "UPDATE sorgu_sirasi SET durum = $2, neden = $3, sorgu_id = $4, deneme = deneme + $5, hak_bitti = $6, guncelleme = now() WHERE id = $1",
            &[&id, &durum, &neden, &sorgu, &artis, &bitti.then_some(bugun)],
        )
        .map_err(hata)?;
    }
    s.liste_okunmayan = usize::from(tamam && adim.liste_okunmadi);
    Ok(s)
}

// ── Çalıştırma (Mod::Sorgu) ─────────────────────────────────────────────────────────────────────

/// Sıradaki sorguları dosya dosya yapar. `dosyalar`: UYAP'ta bulunan kayıtlar (`icra_guncelle::akis`). Yarıda kalsa da
/// (durduruldu, bağlantı koptu) o ana kadarki sonuçlar rapora ve bitiş özetine yazılır.
pub(crate) async fn calistir<U: Uyap>(t: &Tarama, u: &U, dosyalar: &[YazilanDosya]) -> Result<(), String> {
    let mut genel = Sonuc::default();
    let sonuc = dongu(t, u, dosyalar, &mut genel).await;
    let mut g = t.inner.lock().unwrap();
    g.rapor.extend(genel.satirlar());
    g.sira_ozeti = format!("Tamamlandı: {}", genel.ozet());
    sonuc
}

async fn dongu<U: Uyap>(t: &Tarama, u: &U, dosyalar: &[YazilanDosya], genel: &mut Sonuc) -> Result<(), String> {
    // Dosyalar sıraya giriş sırasıyla (kapsam `bekleyen_dosyalar` sırasındadır).
    let yer: HashMap<i64, usize> = t.inner.lock().unwrap().kapsam.dosyalar.iter().flatten().enumerate().map(|(i, d)| (*d, i)).collect();
    let mut dosyalar: Vec<&YazilanDosya> = dosyalar.iter().filter(|x| !x.1.is_empty()).collect();
    dosyalar.sort_by_key(|x| yer.get(&x.0).copied().unwrap_or(usize::MAX));
    let idler: Vec<i64> = dosyalar.iter().map(|x| x.0).collect();
    let adetler: HashMap<i64, usize> = vt(move |c| {
        Ok(c.query("SELECT dosya_id, count(*) FROM sorgu_sirasi WHERE durum = 'bekliyor' AND dosya_id = ANY($1) GROUP BY 1", &[&idler])
            .map_err(hata)?
            .iter()
            .map(|r| (r.get(0), r.get::<_, i64>(1) as usize))
            .collect())
    })
    .await?;
    // İlerleme sorgu kalemi sayısıyladır (dosya değil).
    t.asama("sorgu", dosyalar.iter().map(|x| adetler.get(&x.0).copied().unwrap_or(0)).sum());
    let bugun = chrono::Local::now().date_naive();
    let sgk_alt: Vec<String> = vt(|c| toplu_sgk_alt(c)).await?;
    let n = dosyalar.len();
    let (mut islenen, mut ardisik, mut ret) = (0usize, 0usize, 0usize);
    for (sira, (dosya, uyap_id, etiket)) in dosyalar.into_iter().enumerate() {
        if sira > 0 && sira % t.mola_her == 0 {
            mola(t).await?;
        }
        t.ind.iptal_kontrol()?;
        let dosya = *dosya;
        let kalemler = vt(move |c| dosya_isleri(c, dosya)).await?;
        if kalemler.is_empty() {
            continue;
        }
        let basla: f64 = vt(|c| Ok(c.query_one("SELECT extract(epoch FROM now())::float8", &[]).map_err(hata)?.get(0))).await?;
        let mut uid = guncel_kimlik(t, u, dosya, uyap_id).await?;
        t.mesaj_yaz(format!("Sıradaki sorgular: {etiket} ({}/{n} dosya)", sira + 1));
        let istek = SorguIstegi { sgk_alt: sgk_alt.clone(), kalemler, ..Default::default() };
        let adim = crate::borclu_sorgu::sorgu_adimi(t, u, dosya, &mut uid, etiket, &istek).await;
        // Adım yarıda kalsa da (bağlantı koptu, durduruldu) o ana kadar yapılanlar sıraya işlenir.
        let (bilgi, tamam) = match &adim {
            Ok(a) => (a.clone(), true),
            Err(_) => (AdimSonucu::default(), false),
        };
        genel.ekle(vt(move |c| sonuclari_isle(c, dosya, basla, &bilgi, tamam, bugun)).await?);
        islenen += adetler.get(&dosya).copied().unwrap_or(0);
        t.inner.lock().unwrap().i = islenen;
        match adim {
            Ok(a) => {
                ardisik = 0;
                match a.okunamadi {
                    // Oturum düşünce UYAP her isteğe veri yerine giriş sayfası verir: art arda sınırı aşınca durulur.
                    Some(neden) if !crate::icra_kesinlestirme::yetki_reddi_mi(&neden) => uyap_reddi(&neden, &mut ret)?,
                    Some(_) => {}
                    None => ret = 0,
                }
            }
            Err(e) => ag_hatasi_mi(&e, t, etiket, &mut ardisik)?,
        }
    }
    Ok(())
}

// ── Testler ─────────────────────────────────────────────────────────────────────────────────────

/// Gerçek veritabanı + sahte UYAP üzerinde senaryo; `veritabani::tests::uctan_uca` içinden çağrılır.
#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client) {
    use std::sync::atomic::{AtomicI64, Ordering};
    use std::sync::Arc;

    use crate::borclu_sorgu::{BAKIYE, BANKA, BANKA_PARAMS, POSTA_CEKI};
    use crate::icra_guncelle::{Kapsam, Mod, SahteUyap, ARAMA};
    use crate::icra_kayit as kayit;
    use crate::icra_kesinlestirme::KESINLESEN_LISTESI;
    use crate::icra_veri::{dosya_kunyesi_kaydet, YargiTuru};
    let sessiz = |_: &str| {};
    let bugun = chrono::Local::now().date_naive();
    const BIRIM: &str = "Sıra Denemesi İcra Dairesi";
    let kunye = |no: &str| {
        json!({"dosyaId": format!("ss-{no}"), "dosyaNo": no, "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaTurKod": 35,
               "dosyaTur": "İcra Dosyası", "birimAdi": BIRIM, "birimId": 98201, "dosyaAcilisTarihi": "01.03.2026"})
    };
    // İki dosya: birinde iki borçlu (biri UYAP'ta kesinleşmemiş çıkacak), ötekinde tek borçlu.
    let dosya = |c: &mut postgres::Client, no: &str, borclular: &[&str]| -> (i64, Vec<i64>) {
        let (d, _) = dosya_kunyesi_kaydet(c, &kunye(no), Some(YargiTuru::Icra.kod())).unwrap();
        let mut taraflar = vec![json!({"adi": "SIRA BANKASI A.Ş.", "rol": "Alacaklı", "kisiKurum": "Kurum"})];
        taraflar.extend(borclular.iter().map(|ad| json!({"adi": ad, "rol": "Borçlu", "kisiKurum": "Kişi"})));
        kayit::dosya_taraf_kaydet(c, d, &taraflar, &sessiz).unwrap();
        c.execute("UPDATE dosya_taraf SET bizim_vekil = true WHERE dosya_id = $1 AND rol = 'alacakli'", &[&d]).unwrap();
        c.execute(
            "UPDATE dosya_taraf SET kesinlesme_durumu = $2 WHERE dosya_id = $1 AND rol = 'borclu'",
            &[&d, &crate::icra_veri::KesinlesmeDurumu::Kesinlesti.kod()],
        )
        .unwrap();
        let b = c.query("SELECT id FROM dosya_taraf WHERE dosya_id = $1 AND rol = 'borclu' ORDER BY sira, id", &[&d]).unwrap().iter().map(|r| r.get(0)).collect();
        (d, b)
    };
    let (d1, b1) = dosya(c, "2026/801", &["HASAN SIRA", "KESİNLEŞMEMİŞ SIRA"]);
    let (d2, b2) = dosya(c, "2026/802", &["ZEHRA SIRA"]);
    let (hasan, kesinlesmemis, zehra) = (b1[0], b1[1], b2[0]);
    let suzgec = json!({"birim": "Sıra Denemesi"});
    let q: HashMap<String, String> =
        HashMap::from([("birim".to_string(), "Sıra Denemesi".to_string()), ("turler".to_string(), "banka,posta_ceki,sgk".to_string())]);
    let acik: usize = acik_dosya_sayisi(c).unwrap();
    assert!(acik <= SAYFA_BOYU, "deneme veritabanında açık dosya listesi tek sayfadır");

    // Plan: üç borçlu × üç tür = 9 sorgu; hepsi bugünkü hakka sığar (dosya 1'de 4, dosya 2'de 2 hak harcayan sorgu).
    let p = plan_json(c, &q, bugun).unwrap();
    assert_eq!(
        (&p["satir"], &p["sorgu"], &p["bugun"], &p["sonra"], &p["dosya"], &p["taze"], &p["gun"]),
        (&json!(3), &json!(9), &json!(9), &json!(0), &json!(2), &json!(0), &json!(1)),
        "{p}"
    );
    // İstek: dosya 1 → 2 + 2 × (SGK 8 + banka 2 + posta 2) = 26; dosya 2 → 2 + 12 = 14; dosyaları bulma 1 (liste).
    assert_eq!((&p["istek"], &p["dosya_bugun"]), (&json!(41), &json!(2)), "{p}");
    assert!(plan_json(c, &HashMap::from([("turler".to_string(), "olmayan".to_string())]), bugun).is_err());
    assert!(plan_json(c, &HashMap::from([("birim".to_string(), "Sıra Denemesi".to_string())]), bugun).is_err(), "tür seçilmeli");
    // Seçimle: yalnız Zehra.
    let mut q2 = q.clone();
    q2.insert("secim".into(), zehra.to_string());
    assert_eq!(plan_json(c, &q2, bugun).unwrap()["sorgu"], 3);
    let govde = json!({"suzgec": suzgec, "turler": ["banka", "posta_ceki", "sgk"], "secim": [zehra]});
    assert_eq!(plan_govdeden(c, &govde, bugun).unwrap()["sorgu"], 3);

    // Sıraya alma: 9 kalem; ikinci kez aynı istek hiçbir şey eklemez (plan onları "sırada" sayar).
    let v = siraya_al(c, &json!({"suzgec": suzgec, "turler": ["banka", "posta_ceki", "sgk"], "eksik": true}), bugun).unwrap();
    assert_eq!(v["eklenen"], 9, "{v}");
    let v = siraya_al(c, &json!({"suzgec": suzgec, "turler": ["banka", "posta_ceki", "sgk"]}), bugun).unwrap();
    assert_eq!((&v["eklenen"], &v["sirada"], &v["sorgu"], &v["sira_bekleyen"]), (&json!(0), &json!(9), &json!(0), &json!(9)), "{v}");
    // Yeni sorgu yok ama kapsamın kalemleri sırada: "Sıradakileri başlat" yalnız kapsamın dosyalarını çalıştırır
    // (02.12.2026 hatası: kutu "yeni sorgu yok" deyip başlatmıyordu). Tahmin bütün sıra için olanla aynı (kapsam = sıra).
    assert_eq!((&v["sira_bugun"], v["baslat_dosyalar"].as_array().map(Vec::len), &v["istek"]), (&json!(9), Some(2), &json!(41)), "{v}");
    // Tek borçlu seçilince yalnız onun dosyası başlatılır; o dosyanın öteki borçlusunun sıradaki kalemleri de çalışır.
    let p = plan_govdeden(c, &json!({"suzgec": suzgec, "turler": ["banka", "posta_ceki", "sgk"], "secim": [zehra]}), bugun).unwrap();
    assert_eq!((&p["sorgu"], v["baslat_dosyalar"].as_array().map(Vec::len)), (&json!(0), Some(2)), "{p}");
    assert_eq!(p["baslat_dosyalar"].as_array().map(Vec::len), Some(1), "{p}");
    assert!(siraya_al(c, &json!({"suzgec": suzgec, "turler": ["banka", 7]}), bugun).is_err());
    let o = sira_ozeti(c, bugun).unwrap();
    assert_eq!(
        (&o["bekleyen"], &o["bekleyen_dosya"], &o["bugun"], &o["sonra"], &o["istek"]),
        (&json!(9), &json!(2), &json!(9), &json!(0), &json!(41)),
        "{o}"
    );
    // Dosya içinde tür öncelikli: önce iki borçlunun SGK'sı, sonra bankaları, sonra posta çekleri.
    let tur = |x: &str| x.to_string();
    assert_eq!(
        dosya_isleri(c, d1).unwrap(),
        vec![
            (hasan, tur("sgk")),
            (kesinlesmemis, tur("sgk")),
            (hasan, tur("banka")),
            (kesinlesmemis, tur("banka")),
            (hasan, tur("posta_ceki")),
            (kesinlesmemis, tur("posta_ceki"))
        ]
    );
    // Sorgu sekmesi: sıradaki borçlular "Sırada" grubunda, hücrelerinde işaret var.
    let liste = |c: &mut postgres::Client| {
        crate::icra_sorgu_liste::sorgu_listesi(c, &Filtre::oku(&HashMap::from([("birim".to_string(), "Sıra Denemesi".to_string())])), bugun).unwrap()
    };
    let l = liste(c);
    assert_eq!(
        (&l["toplam"], &l["satirlar"][0]["grup"], &l["satirlar"][0]["sorgu"]["banka"]["sirada"], &l["sira_bekleyen"]),
        (&json!(3), &json!("sirada"), &json!(true), &json!(9)),
        "{l}"
    );

    // Sahte UYAP: dosya 1'in hakkı 1 (banka sorulur, posta çeki yarına kalır), dosya 2'nin hakkı 5. Kesinleşen
    // listesinde yalnız Hasan ve Zehra var.
    let haklar: Arc<HashMap<String, AtomicI64>> =
        Arc::new(HashMap::from([("ss-2026/801".to_string(), AtomicI64::new(1)), ("ss-2026/802".to_string(), AtomicI64::new(5))]));
    let h2 = haklar.clone();
    let uyap = SahteUyap::yeni(Box::new(move |uc: &str, g: &Value| -> Result<Option<Value>, String> {
        let did = g["dosyaId"].as_str().unwrap_or("").to_string();
        let hak = h2.get(&did);
        let dus = || {
            if let Some(h) = hak {
                h.fetch_sub(1, Ordering::SeqCst);
            }
        };
        Ok(Some(match uc {
            ARAMA if g.get("dosyaSira").is_none() => json!([[kunye("2026/801"), kunye("2026/802")], 2]),
            ARAMA if g["dosyaSira"] == 801 => json!([[kunye("2026/801")], 1]),
            ARAMA if g["dosyaSira"] == 802 => json!([[kunye("2026/802")], 1]),
            ARAMA => json!([[], 0]),
            KESINLESEN_LISTESI if did == "ss-2026/801" => json!([{"guncelKisiKurumId": 801, "tarafAdi": "HASAN SIRA"}]),
            KESINLESEN_LISTESI => json!([{"guncelKisiKurumId": 802, "tarafAdi": "ZEHRA SIRA"}]),
            // Kesinleşen listesinde çıkmayan borçlu borçlu bazında denetlenir (07.12.2026): UYAP "kesinleşmedi" der.
            crate::icra_guncelle::BORCLU_LISTESI => json!([{"kisiKurumId": 803, "kisiTumDVO": {"adi": "KESİNLEŞMEMİŞ", "soyadi": "SIRA"}}]),
            crate::icra_kesinlestirme::KESINLESME_DENETIMI => json!({"islemSonucu": "", "basarilimi": false}),
            BAKIYE => json!({"sorguKalanIslemSayisi": hak.map(|h| h.load(Ordering::SeqCst)).unwrap_or(0), "ucretsizSorguLimit": 5}),
            BANKA => {
                dus();
                json!({"sorguSonucu": true, "hasData": true, "sorguSonucDVO": [{"bankaAdi": "T.C. ZİRAAT BANKASI A.Ş.", "eftKodu": 10}]})
            }
            POSTA_CEKI => {
                dus();
                json!({"sorguSonucu": false})
            }
            BANKA_PARAMS => json!([[], [], [], []]),
            x if crate::sorgu_sgk::ALT_SORGULAR.iter().any(|a| a.1 == x) => {
                json!({"sorguSonucDVO": {"errorCode": "PRTL_GNL_1-1", "params": ["kayıt bulunmamaktadır."]}})
            }
            _ => return Err(format!("beklenmeyen istek: {uc} {g}")),
        }))
    }));
    let (dosyalar, _) = bekleyen_dosyalar(c, bugun).unwrap();
    assert!(dosyalar.contains(&d1) && dosyalar.contains(&d2));
    let mut t = Arc::try_unwrap(Tarama::new(Mod::Sorgu, Kapsam { dosyalar: Some(vec![d1, d2]), ..Default::default() })).ok().unwrap();
    t.mola_her = 1000;
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    rt.block_on(crate::icra_guncelle::akis(&t, &uyap)).unwrap();
    let (rapor, ozet, yapilan) = {
        let g = t.inner.lock().unwrap();
        (g.rapor.clone(), g.sira_ozeti.clone(), g.sorgu_yapilan)
    };
    // Dosya 1: SGK (hak harcamaz) + banka (1 → 0) yapıldı; posta çeki hak bittiği için bekliyor; kesinleşmemiş borçlunun
    // üç kalemi atlandı. Dosya 2: üçü de yapıldı.
    let durum = |c: &mut postgres::Client, bag: i64, tur: &str| -> (String, String) {
        let r = c.query_one("SELECT durum, neden FROM sorgu_sirasi WHERE borclu_id = $1 AND tur = $2 ORDER BY id DESC LIMIT 1", &[&bag, &tur]).unwrap();
        (r.get(0), r.get(1))
    };
    assert_eq!(durum(c, hasan, "sgk").0, "yapildi", "{rapor:?}");
    assert_eq!(durum(c, hasan, "banka").0, "yapildi", "{rapor:?}");
    let (pd, pn) = durum(c, hasan, "posta_ceki");
    assert!(pd == "bekliyor" && pn.starts_with("hak bitti"), "{pd} {pn} {rapor:?}");
    for tur in ["sgk", "banka", "posta_ceki"] {
        let (d, n) = durum(c, kesinlesmemis, tur);
        assert!(d == "atlandi" && n.contains("kesinleşmiş görünmüyor"), "{tur}: {d} {n}");
        assert_eq!(durum(c, zehra, tur).0, "yapildi", "{tur} {rapor:?}");
    }
    assert_eq!(ozet, "Tamamlandı: 5 sorgu yapıldı; 1 sorgu hak bittiği için sırada bekliyor; 3 sorgu atlandı.", "{rapor:?}");
    assert!(rapor.iter().any(|x| x.starts_with("✔ Sorgu sırası: 5 sorgu yapıldı")), "{rapor:?}");
    assert!(
        rapor.iter().any(|x| x == "Banka: 2 sorgu — 2 kayıt var, 0 kayıt yok") && rapor.iter().any(|x| x == "SGK: 2 sorgu — 0 kayıt var, 2 kayıt yok"),
        "{rapor:?}"
    );
    assert!(rapor.iter().any(|x| x.contains("UYAP'ta takibi kesinleşmiş görünmüyor (3)")), "{rapor:?}");
    assert!(!rapor.iter().any(|x| x.contains("HASAN") || x.contains("ZEHRA")), "toplu sırada sorgu başına satır yazılmaz: {rapor:?}");
    assert_eq!(yapilan, 5);
    // İstek sayıları. Dosya 2 (SGK + banka + posta çeki): kesinleşen 1 + hak 4 (başta, SGK'dan, bankadan, posta çekinden
    // sonra) + 7 SGK alt sorgusu + banka + posta çeki = 14 (tahminle aynı). Hak zinciri olmasa hak 6 kez okunurdu.
    let say = |uc: &str, did: &str| uyap.cagrilar.lock().unwrap().iter().filter(|(u, g)| u == uc && g["dosyaId"] == did).count();
    assert_eq!(
        (say(BAKIYE, "ss-2026/802"), say(KESINLESEN_LISTESI, "ss-2026/802"), say(BANKA, "ss-2026/802"), say(POSTA_CEKI, "ss-2026/802")),
        (4, 1, 1, 1)
    );
    assert_eq!(uyap.cagrilar.lock().unwrap().iter().filter(|(_, g)| g["dosyaId"] == "ss-2026/802").count(), 14);
    // Dosya 1: hak 1 → SGK'dan sonra banka (1 → 0); posta çekine istek atılmaz, hak yeniden okunmaz.
    assert_eq!((say(BAKIYE, "ss-2026/801"), say(BANKA, "ss-2026/801"), say(POSTA_CEKI, "ss-2026/801")), (3, 1, 0));
    assert_eq!(uyap.say(ARAMA), 1, "iki dosya tek liste isteğiyle bulunur");
    // Hakkı biten dosya bugün yeniden çalıştırılacaklar arasında değil; ertesi gün yeniden girer.
    let (dosyalar, hak_bekleyen) = bekleyen_dosyalar(c, bugun).unwrap();
    assert!(!dosyalar.contains(&d1) && !dosyalar.contains(&d2) && hak_bekleyen >= 1, "{dosyalar:?}");
    assert!(bekleyen_dosyalar(c, bugun.succ_opt().unwrap()).unwrap().0.contains(&d1));
    let o = sira_ozeti(c, bugun).unwrap();
    assert_eq!(
        (&o["bekleyen"], &o["bugun"], &o["sonra"], &o["istek"], &o["bugun_yapilan"], &o["bugun_atlanan"], &o["gun"]),
        (&json!(1), &json!(0), &json!(1), &json!(0), &json!(5), &json!(3), &json!(2)),
        "{o}"
    );
    // Bugün yeniden başlatılırsa UYAP'a hiç istek atılmaz.
    let once = uyap.cagrilar.lock().unwrap().len();
    let t2 = Tarama::new(Mod::Sorgu, Kapsam { dosyalar: Some(vec![d1, d2]), ..Default::default() });
    rt.block_on(crate::icra_guncelle::akis(&t2, &uyap)).unwrap();
    assert_eq!(uyap.cagrilar.lock().unwrap().len(), once);
    assert!(t2.inner.lock().unwrap().sira_ozeti.contains("ücretsiz hakkı bitti"), "{}", t2.inner.lock().unwrap().sira_ozeti);
    // Liste: Hasan'ın banka hücresi dolu ve posta çeki hâlâ sırada; kesinleşmemiş borçlu artık kapsamda değil.
    let l = liste(c);
    let h = l["satirlar"].as_array().unwrap().iter().find(|s| s["bag"] == hasan).unwrap().clone();
    assert_eq!(
        (&h["grup"], &h["sorgu"]["banka"]["ozet"], &h["sorgu"]["posta_ceki"]["sirada"], &h["hak"]),
        (&json!("sirada"), &json!("1"), &json!(true), &json!(0)),
        "{h}"
    );
    assert!(h["sorgu"]["posta_ceki"]["sira_neden"].as_str().unwrap().starts_with("hak bitti"));
    // UYAP'ta kesinleşmediği görülen borçlu listede KALIR (kullanıcı kesinleştirmeyi denetlesin; karar 29.11.2026) ama
    // ona artık istek atılmaz: kendi grubundadır; UYAP'ta yeni okunduğu için bir hafta yeniden denetlenmez.
    let km = l["satirlar"].as_array().unwrap().iter().find(|s| s["bag"] == kesinlesmemis).expect("kesinleşmemiş borçlu listede görünür").clone();
    assert_eq!((&km["grup"], &km["engel"], &km["denetlenecek"]), (&json!("kesinlesmemis"), &json!("kesinlesmemis"), &json!(false)), "{km}");
    assert!(km["kesinlesme_metni"].as_str().unwrap().starts_with("UYAP'ta takip kesinleşmemiş (UYAP'tan "), "{km}");
    // Yeni plan: Hasan'ın posta çeki zaten sırada; hakkı bittiği için bugün yeni sorgu sığmaz.
    let p = plan_json(
        c,
        &HashMap::from([
            ("birim".to_string(), "Sıra Denemesi".to_string()),
            ("turler".to_string(), "posta_ceki,arac".to_string()),
            ("secim".to_string(), hasan.to_string()),
        ]),
        bugun,
    )
    .unwrap();
    assert_eq!((&p["sorgu"], &p["bugun"], &p["sonra"], &p["sirada"], &p["istek"]), (&json!(1), &json!(0), &json!(1), &json!(1), &json!(0)), "{p}");
    // Hak yenilenince (ertesi gün) Hasan'ın posta çeki yapılır: adım hakkı bildirir, kalem kapanır.
    haklar["ss-2026/801"].store(5, Ordering::SeqCst);
    assert_eq!(dosya_isleri(c, d1).unwrap(), vec![(hasan, tur("posta_ceki"))]);
    let adim = rt
        .block_on(async {
            let mut uid = "ss-2026/801".to_string();
            let t3 = Tarama::new(Mod::Sorgu, Kapsam::default());
            let istek = SorguIstegi { kalemler: vec![(hasan, tur("posta_ceki"))], ..Default::default() };
            crate::borclu_sorgu::sorgu_adimi(&t3, &uyap, d1, &mut uid, "deneme", &istek).await
        })
        .unwrap();
    assert_eq!((adim.hak, adim.okunamadi.clone(), adim.atlanan.len()), (Some(4), None, 0));
    // Tasarruf (29.11.2026): Hasan'ın kesinleşmesi ve UYAP kimliği ilk gelişte kaydedildi; dosyaya ikinci gelişte
    // kesinleşen borçlu listesi yeniden okunmaz (dosya 1 için hâlâ tek okuma) ve sorgu kayıtlı kimlikle yapılır.
    assert!(adim.liste_okunmadi);
    assert_eq!((say(KESINLESEN_LISTESI, "ss-2026/801"), say(POSTA_CEKI, "ss-2026/801")), (1, 1));
    assert!(uyap.cagrilar.lock().unwrap().iter().any(|(u, g)| u == POSTA_CEKI && g["dosyaId"] == "ss-2026/801" && g["kisiKurumId"] == 801));
    let s = sonuclari_isle(c, d1, 0.0, &adim, true, bugun).unwrap();
    assert_eq!((s.yapildi, s.turler.get("posta_ceki")), (1, Some(&(0, 1))));
    assert_eq!(s.liste_okunmayan, 1);
    assert!(s.satirlar().iter().any(|x| x.contains("1 dosyada kesinleşen borçlu listesi yeniden okunmadı")), "{:?}", s.satirlar());
    assert_eq!(durum(c, hasan, "posta_ceki").0, "yapildi");
    // Kalem kuralları: yapılamayan kalem üçüncü denemede hata olur; yarıda kalan adım denemeyi saymaz.
    c.execute("INSERT INTO sorgu_sirasi (dosya_id, borclu_id, tur) VALUES ($1, $2, 'arac')", &[&d2, &zehra]).unwrap();
    let bos = AdimSonucu::default();
    assert_eq!(sonuclari_isle(c, d2, 0.0, &bos, false, bugun).unwrap().kaldi, 1);
    assert_eq!(sonuclari_isle(c, d2, 0.0, &AdimSonucu { okunamadi: Some("oturum".into()), ..Default::default() }, true, bugun).unwrap().kaldi, 1);
    assert_eq!(c.query_one("SELECT deneme FROM sorgu_sirasi WHERE borclu_id = $1 AND tur = 'arac'", &[&zehra]).unwrap().get::<_, i32>(0), 0);
    assert_eq!(sonuclari_isle(c, d2, 0.0, &bos, true, bugun).unwrap().yeniden, 1);
    assert_eq!(sonuclari_isle(c, d2, 0.0, &bos, true, bugun).unwrap().yeniden, 1);
    let s = sonuclari_isle(c, d2, 0.0, &bos, true, bugun).unwrap();
    assert_eq!((s.hata, durum(c, zehra, "arac")), (1, ("hata".to_string(), "3 denemede yapılamadı".to_string())));
    // Adımın bildirdiği neden ve hak bitişi.
    c.execute("INSERT INTO sorgu_sirasi (dosya_id, borclu_id, tur) VALUES ($1, $2, 'icra_dosyasi'), ($1, $2, 'tapu')", &[&d2, &zehra]).unwrap();
    let bildirim =
        AdimSonucu { hak: Some(0), atlanan: vec![(zehra, "icra_dosyasi".into(), "bu dosyada alacaklı vekili görünmüyoruz".into())], ..Default::default() };
    let s = sonuclari_isle(c, d2, 0.0, &bildirim, true, bugun).unwrap();
    assert_eq!((s.atlandi, s.hak_bekliyor), (1, 1));
    assert_eq!(durum(c, zehra, "icra_dosyasi"), ("atlandi".to_string(), "bu dosyada alacaklı vekili görünmüyoruz".to_string()));
    assert!(durum(c, zehra, "tapu").1.starts_with("hak bitti"));
    // Sırayı boşaltma: bekleyen kalmaz; yapılmış sorgular durur.
    assert!(sirayi_bosalt(c).unwrap() >= 1);
    assert_eq!(durum(c, zehra, "tapu").0, "iptal");
    assert_eq!(dosya_isleri(c, d2).unwrap(), Vec::new());
    assert_eq!(sira_ozeti(c, bugun).unwrap()["bekleyen"], 0);
    assert_eq!(c.query_one("SELECT count(*) FROM borclu_sorgu WHERE borclu_id = $1", &[&hasan]).unwrap().get::<_, i64>(0), 3);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icra_sorgu_liste::{bos_satir, Hucre};

    fn satir(bag: i64, dosya: i64, kurum: bool, hucreler: &[(&'static str, &'static str, i64)]) -> Satir {
        let mut s = bos_satir(bag, dosya);
        s.kurum = kurum;
        s.sorgu = hucreler.iter().map(|(t, d, g)| (*t, Hucre { durum: *d, gun: *g, ..Hucre::default() })).collect();
        s
    }

    #[test]
    fn turler_oncelik_sirasina_girer() {
        assert_eq!(turleri_coz("banka, sgk,banka,arac".split(',')).unwrap(), vec!["sgk", "arac", "banka"]);
        assert!(turleri_coz("".split(',')).is_err());
        assert!(turleri_coz("mernis".split(',')).is_err(), "MERNİS bu sekmenin türü değil");
        assert_eq!((hak_maliyeti("sgk"), hak_maliyeti("tapu")), (0, 1));
    }

    #[test]
    fn istek_atilmayan_borclular() {
        use crate::icra_sorgu_liste::{Bekleme, Disi};
        let bos = HashMap::new();
        // Kesinleşmiş; kesinleşmesi belirsiz (iş UYAP'ta denetler); süresi işleyen; itirazlı; pasif.
        let tam = satir(1, 1, false, &[]);
        let mut belirsiz = satir(2, 2, false, &[]);
        (belirsiz.uyap, belirsiz.denetlenecek) = (false, true);
        belirsiz.kb = Default::default();
        let mut sure = satir(3, 3, false, &[]);
        (sure.uyap, sure.engel, sure.bekleme) = (false, Some(Disi::Kesinlesmemis), Some(Bekleme::SureIsliyor));
        let mut itirazli = satir(4, 4, false, &[]);
        (itirazli.uyap, itirazli.engel) = (false, Some(Disi::Durmus));
        itirazli.kb.durum = "itiraz".into();
        let mut pasif = satir(5, 5, false, &[]);
        (pasif.engel, pasif.islem) = (Some(Disi::Pasif), ("aktif".into(), "pasif".into()));
        let hepsi = [tam, belirsiz, sure, itirazli, pasif];
        // Varsayılan (denetim açık): kesinleşmiş ve belirsiz borçlular plana girer; belirsizde iş önce UYAP'a sorar.
        // Süresi işleyen, itirazlı ve pasif borçlu görünür ama istek atılmaz.
        let p = planla(&hepsi, &["arac", "banka"], true, 30, Vec::new(), &bos, true);
        assert_eq!(p.kalemler.iter().map(|k| k.bag).collect::<HashSet<_>>(), HashSet::from([1, 2]));
        assert_eq!((p.satir, p.kesinlesmemis, p.durmus, p.pasif, p.denetlenecek, p.denetlenebilir), (5, 1, 1, 1, 1, 0));
        // Denetim kapatılırsa belirsiz borçlu plana girmez (yalnız kesinleştiği bilinenler sorgulanır).
        let p = planla(&hepsi, &["arac", "banka"], true, 30, Vec::new(), &bos, false);
        assert_eq!(p.kalemler.iter().map(|k| k.bag).collect::<HashSet<_>>(), HashSet::from([1]));
        assert_eq!((p.kesinlesmemis, p.durmus, p.pasif, p.denetlenecek, p.denetlenebilir), (1, 1, 1, 0, 1));
        assert_eq!(hepsi[1].kesinlesme_metni(), "Kesinleşmesi belirsiz: sorguda önce UYAP'ta denetlenir");
        assert_eq!((hepsi[2].kesinlesme_metni().as_str(), hepsi[3].kesinlesme_metni().as_str(), hepsi[4].kesinlesme_metni().as_str()),
                   ("Süre işliyor", "İtiraz", "Borçlu pasife alınmış"));
    }

    #[test]
    fn plan_tazelik_hak_ve_sira() {
        let tum: Vec<&'static str> = ONCELIK.to_vec();
        let bos: HashMap<i64, i64> = HashMap::new();
        // Dosya 1: iki borçlu, hak 5. Hak dosya içinde TÜR öncelikli dağılır: iki borçlunun SGK'sı (hak harcamaz), sonra
        // iki araç, iki tapu, a'nın bankası. b'nin bankası taze (atlanır), araç sorgusu ret almış (yeniden sorulur).
        let a = satir(1, 1, false, &[]);
        let b = satir(2, 1, false, &[("banka", "yok", 3), ("arac", "engel", 1)]);
        let p = planla(&[a.clone(), b.clone()], &tum, true, 30, Vec::new(), &bos, false);
        assert_eq!((p.kalemler.len(), p.taze, p.satir), (15, 1, 2));
        let bugun: Vec<(i64, &str)> = p.kalemler.iter().filter(|k| k.bugun).map(|k| (k.bag, k.tur)).collect();
        assert_eq!(bugun, vec![(1, "sgk"), (1, "arac"), (1, "tapu"), (1, "banka"), (2, "sgk"), (2, "arac"), (2, "tapu")]);
        // 15 kalemin 13'ü hak harcar; bugün 5'i sığar, kalan 8 sorgu iki gün daha ister → toplam 3 gün.
        assert_eq!(gun_tahmini(p.kalemler.iter()), 3);
        // Tazelik: 30. gün taze, 31. gün eskimiş. "Yalnız eksik" kapalıyken yalnız bugün sorgulanan atlanır.
        let c = satir(3, 2, false, &[("banka", "var", 30), ("arac", "yok", 31), ("tapu", "yok", 0)]);
        let p = planla(&[c.clone()], &["arac", "tapu", "banka"], true, 30, Vec::new(), &bos, false);
        assert_eq!((p.kalemler.iter().map(|k| k.tur).collect::<Vec<_>>(), p.taze), (vec!["arac"], 2));
        let p = planla(&[c], &["arac", "tapu", "banka"], false, 30, Vec::new(), &bos, false);
        assert_eq!((p.kalemler.iter().map(|k| k.tur).collect::<Vec<_>>(), p.taze), (vec!["arac", "banka"], 1));
        // Bugün hakkı 1 kalan dosya; sırada bekleyen kalem; kurum borçlu (Firma yok, İcra Dosyası il ister).
        let mut d = satir(4, 3, true, &[]);
        d.sirada.insert("arac", String::new());
        let p = planla(&[d.clone()], &tum, true, 30, vec![Kalem { dosya: 3, bag: 4, tur: "arac", bugun: false }], &HashMap::from([(3, 1)]), false);
        assert_eq!((p.sirada, p.il_gerekli), (1, 1));
        // Sıradaki araç tek hakkı alır (tür önceliği: SGK, araç …): SGK bugün, tapu ve sonrası sonraya.
        assert_eq!(p.mevcut, vec![Kalem { dosya: 3, bag: 4, tur: "arac", bugun: true }]);
        assert_eq!(
            p.kalemler.iter().map(|k| (k.tur, k.bugun)).collect::<Vec<_>>(),
            vec![("sgk", true), ("tapu", false), ("banka", false), ("sgk_haciz", false), ("posta_ceki", false)]
        );
        // Hakkı bittiği bilinen dosyada SGK da bugün sorulmaz.
        let p = planla(&[satir(5, 4, false, &[])], &["sgk", "banka"], true, 30, Vec::new(), &HashMap::from([(4, 0)]), false);
        assert!(p.kalemler.iter().all(|k| !k.bugun));
        assert_eq!((gun_tahmini(p.kalemler.iter()), gun_tahmini([].iter())), (2, 0));
    }

    #[test]
    fn istek_ve_sure() {
        let k = |dosya, tur, bugun| Kalem { dosya, bag: dosya * 10, tur, bugun };
        let kalemler = vec![k(1, "sgk", true), k(1, "arac", true), k(1, "banka", false), k(2, "tapu", true)];
        // Dosya 1: 2 + SGK (7 + 1) + araç 2 = 12; dosya 2: 2 + 2 = 4; bulma: 2 dosya, liste tek sayfa → 1.
        let yok = HashSet::new();
        assert_eq!(istek_tahmini(kalemler.iter(), 7, 400, &yok), (17, (17.0 * ISTEK_ARASI_SN) as u64, 2));
        // Liste 13 sayfaysa (6.448 açık dosya) iki dosya tek tek aranır.
        assert_eq!(istek_tahmini(kalemler.iter(), 7, 6448, &yok).0, 18);
        assert_eq!(istek_tahmini([].iter(), 7, 400, &yok), (0, 0, 0));
        // Kesinleşmesi ve UYAP kimliği kayıtlı borçlunun dosyasında kesinleşen borçlu listesi okunmaz (dosya başına 1 az).
        assert_eq!(istek_tahmini(kalemler.iter(), 7, 400, &HashSet::from([20])).0, 16);
        assert_eq!(istek_tahmini(kalemler.iter(), 7, 400, &HashSet::from([10, 20])).0, 15);
        // Dosyanın bugüne sığmayan kaleminin borçlusu kayıtlı değilse liste yine okunur (adım bütün kalemleri alır).
        let karisik = vec![k(1, "sgk", true), Kalem { dosya: 1, bag: 11, tur: "banka", bugun: false }];
        assert_eq!(istek_tahmini(karisik.iter(), 7, 400, &HashSet::from([10])).0, 1 + 1 + 8 + 1);
        assert_eq!(istek_tahmini(karisik.iter(), 7, 400, &HashSet::from([10, 11])).0, 1 + 1 + 8);
    }

    #[test]
    fn sonuc_ozeti() {
        let mut s = Sonuc { yapildi: 3, hak_bekliyor: 2, ..Sonuc::default() };
        s.turler.insert("banka".into(), (2, 1));
        let mut o = Sonuc { atlandi: 1, yeniden: 1, ..Sonuc::default() };
        o.nedenler.insert("dosya ya da borçlu aktif değil".into(), 1);
        s.ekle(o);
        assert_eq!(s.ozet(), "3 sorgu yapıldı; 2 sorgu hak bittiği için sırada bekliyor; 1 sorgu atlandı; 1 sorgu yapılamadı, sırada.");
        let satirlar = s.satirlar();
        assert!(satirlar[0].starts_with("⚠️ Sorgu sırası: 3 sorgu yapıldı"));
        assert!(satirlar.contains(&"Banka: 3 sorgu — 2 kayıt var, 1 kayıt yok".to_string()));
        assert!(satirlar.iter().any(|x| x.contains("dosya ya da borçlu aktif değil (1)")));
        assert_eq!(Sonuc::default().satirlar(), vec!["✔ Sorgu sırası: 0 sorgu yapıldı.".to_string()]);
    }
}
