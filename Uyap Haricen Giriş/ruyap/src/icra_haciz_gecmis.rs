//! Araç ve taşınmazın haciz geçmişi (29.11.2026, kullanıcı kararı). Dosya kartının Haciz sekmesinde her araç ve taşınmaz
//! tek karttır: borçlu sorgusunun gösterdiği haciz şerhlerimiz ve dosyanın haciz adımları o varlığın geçmişi olarak
//! yazılır. Aynı varlığa sonra yeniden haciz konmuşsa eski haciz "düşmüş" sayılmaz (grup `yenilendi`); düşme uyarısı
//! yalnız en son haczi taşır. İleride çıkacak dosya raporunda eski haczin "düştü" yazması yanıltır.
//!
//! Kaynaklar: borçlunun son başarılı araç / tapu sorgusu (`sorgu_arac` + haciz mahrumiyetlerimiz, `sorgu_tasinmaz` +
//! haciz şerhlerimiz) ve dosyanın haciz zincirleri. Zincir varlığa konusundan (plaka, ada / parsel) bağlanır; konusu
//! okunmamışsa haciz gününün sorgudaki bir haciz şerhimizin gününe yakınlığından ([`ARAC_YAKINLIK_GUN`],
//! [`TASINMAZ_YAKINLIK_GUN`]). Yalnız büro veritabanı; UYAP'a istek atmaz.

use std::collections::HashMap;

use chrono::NaiveDate;
use postgres::GenericClient;
use serde_json::{json, Value};

use crate::icra_haciz_belge::tasinmaz_anahtari;
use crate::icra_haciz_liste::{gy, haciz_son_gunu, UZERE_GUN};
use crate::icra_haciz_varlik::{parsel_konu_anahtari, plaka_anahtari};

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// Araçta mahrumiyetin eklendiği gün ile haciz belgesindeki gün arasındaki en büyük fark (aynı haciz sayılır).
pub const ARAC_YAKINLIK_GUN: i64 = 7;
/// Taşınmazda şerhin tapuya işlendiği gün ile yazı / cevap günü arasındaki en büyük fark (aynı haciz sayılır).
pub const TASINMAZ_YAKINLIK_GUN: i64 = 30;

/// Son sorgudaki bir araç ya da taşınmaz ve haciz şerhlerimizin günleri.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VarlikHaczi {
    /// arac | tasinmaz
    pub tur: &'static str,
    pub dosya: i64,
    /// `dosya_taraf.id` (borçlu)
    pub bag: i64,
    pub sorgu: i64,
    /// `sorgu_arac.id` | `sorgu_tasinmaz.id`
    pub kayit: i64,
    pub sorgu_gunu: Option<NaiveDate>,
    /// Zincir konusuyla eşleşme anahtarı (açık plaka / parsel); plaka maskeliyse boş.
    pub es: String,
    pub konu: String,
    /// Sorgudaki haciz şerhlerimizin günleri (artan, tekrarsız).
    pub gunler: Vec<NaiveDate>,
    /// Aynı dosyanın yakalama şerhi var: haciz düşmez.
    pub korumali: bool,
}

impl VarlikHaczi {
    fn yakinlik(&self) -> i64 {
        if self.tur == "arac" {
            ARAC_YAKINLIK_GUN
        } else {
            TASINMAZ_YAKINLIK_GUN
        }
    }
}

/// Bir zincirin varlığa bağlanması için gereken bilgisi (`icra_haciz_liste::zincir_bilgisi`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ZincirBilgi {
    pub id: i64,
    pub dosya: i64,
    pub kalem: String,
    pub konular: Vec<String>,
    /// Haciz günü (belge okunmadıysa yaklaşık: cevap ya da yazı günü).
    pub gun: Option<NaiveDate>,
    /// Zincirin ilk adımının günü.
    pub ilk: Option<NaiveDate>,
    /// Haciz uygulandı (tamam | kısmen).
    pub uygulandi: bool,
}

/// Zincirin bağlı olduğu varlıklar (`v` içindeki sıraları). Yalnız araç ve taşınmaz zincirleri bağlanır.
pub fn bagla(z: &ZincirBilgi, v: &[VarlikHaczi]) -> Vec<usize> {
    let tur = match z.kalem.as_str() {
        "arac" => "arac",
        "tasinmaz" => "tasinmaz",
        _ => return Vec::new(),
    };
    let adaylar = v.iter().enumerate().filter(|(_, x)| x.tur == tur && x.dosya == z.dosya);
    if !z.konular.is_empty() {
        let anahtarlar: Vec<String> =
            z.konular.iter().filter_map(|k| if tur == "arac" { Some(plaka_anahtari(k)) } else { parsel_konu_anahtari(k) }).filter(|a| !a.is_empty()).collect();
        return adaylar.filter(|(_, x)| !x.es.is_empty() && anahtarlar.contains(&x.es)).map(|(i, _)| i).collect();
    }
    let Some(g) = z.gun else { return Vec::new() };
    adaylar.filter(|(_, x)| x.gunler.iter().any(|d| (*d - g).num_days().abs() <= x.yakinlik())).map(|(i, _)| i).collect()
}

/// Yerini aynı varlıktaki daha yeni bir haczimizin aldığı uygulanmış zincirler: zincir → o yeni haczin günü. Zincir
/// birden çok varlığa bağlıysa hepsinde yenilenmiş olmalıdır. Yeni haczin kendisinin sonra düşmüş olması önemli değildir
/// (düşme uyarısını o taşır).
pub fn yenilenenler(zincirler: &[ZincirBilgi], v: &[VarlikHaczi]) -> HashMap<i64, NaiveDate> {
    let baglar: Vec<Vec<usize>> = zincirler.iter().map(|z| bagla(z, v)).collect();
    let mut out = HashMap::new();
    for (i, z) in zincirler.iter().enumerate() {
        let (true, Some(g)) = (z.uygulandi, z.gun) else { continue };
        if baglar[i].is_empty() {
            continue;
        }
        let mut yeni: Option<NaiveDate> = None;
        let mut hepsi = true;
        for &vi in &baglar[i] {
            let x = &v[vi];
            let sonra = |d: &NaiveDate| (*d - g).num_days() > x.yakinlik();
            let sorgudan = x.gunler.iter().copied().filter(sonra).max();
            let zincirden = zincirler
                .iter()
                .enumerate()
                .filter(|(j, o)| *j != i && o.uygulandi && baglar[*j].contains(&vi))
                .filter_map(|(_, o)| o.gun)
                .filter(sonra)
                .max();
            match sorgudan.max(zincirden) {
                Some(d) => yeni = Some(yeni.map_or(d, |y| y.min(d))),
                None => {
                    hepsi = false;
                    break;
                }
            }
        }
        if let (true, Some(d)) = (hepsi, yeni) {
            out.insert(z.id, d);
        }
    }
    out
}

/// Son araç / tapu sorgularındaki varlıklar (borçlu başına son başarılı sorgu; son sorgu "yok" döndüyse varlık yoktur).
pub fn oku<C: GenericClient>(c: &mut C, dosyalar: &[i64]) -> Result<Vec<VarlikHaczi>, String> {
    if dosyalar.is_empty() {
        return Ok(Vec::new());
    }
    const SON: &str = "WITH son AS (
        SELECT DISTINCT ON (s.borclu_id, s.sorgu_turu) s.id, s.dosya_id, s.borclu_id, s.sorgu_turu, s.durum, s.sorgulama_zamani::date AS gun
          FROM borclu_sorgu s
         WHERE s.dosya_id = ANY($1) AND s.sorgulama_zamani IS NOT NULL AND s.durum IN ('var', 'yok') AND s.sorgu_turu IN ('arac', 'tapu')
         ORDER BY s.borclu_id, s.sorgu_turu, s.sorgulama_zamani DESC, s.id DESC)";
    let gunler = |a: Vec<NaiveDate>, b: Option<NaiveDate>| {
        let mut g: Vec<NaiveDate> = a.into_iter().chain(b).collect();
        g.sort_unstable();
        g.dedup();
        g
    };
    let mut out = Vec::new();
    for r in c
        .query(
            &format!(
                "{SON} SELECT son.dosya_id, son.borclu_id, son.id, son.gun, a.id, a.plaka, a.plaka_maskeli, a.bizim_haciz_tarihi::date,
                        EXISTS (SELECT 1 FROM sorgu_arac_mahrumiyet m WHERE m.arac_id = a.id AND m.bizim AND m.yakalama_korumali),
                        ARRAY(SELECT DISTINCT m.ekleme_zamani::date FROM sorgu_arac_mahrumiyet m
                               WHERE m.arac_id = a.id AND m.bizim AND m.ekleme_zamani IS NOT NULL ORDER BY 1)
                   FROM son JOIN sorgu_arac a ON a.sorgu_id = son.id
                  WHERE son.durum = 'var' AND son.sorgu_turu = 'arac' ORDER BY son.dosya_id, son.borclu_id, a.sira, a.id"
            ),
            &[&dosyalar],
        )
        .map_err(hata)?
    {
        let (plaka, maskeli): (String, String) = (r.get(5), r.get(6));
        let acik = !plaka.trim().is_empty();
        out.push(VarlikHaczi {
            tur: "arac",
            dosya: r.get(0),
            bag: r.get(1),
            sorgu: r.get(2),
            sorgu_gunu: r.get(3),
            kayit: r.get(4),
            es: if acik { plaka_anahtari(&plaka) } else { String::new() },
            konu: if acik { plaka.trim().to_string() } else { maskeli.trim().to_string() },
            gunler: gunler(r.get(9), r.get(7)),
            korumali: r.get(8),
        });
    }
    for r in c
        .query(
            &format!(
                "{SON} SELECT son.dosya_id, son.borclu_id, son.id, son.gun, t.id, t.il, t.ilce, t.mahalle, t.ada, t.parsel,
                        ARRAY(SELECT DISTINCT k.islenme_tarihi::date FROM sorgu_tasinmaz_takyidat k JOIN sorgu_tasinmaz_hisse h ON h.id = k.hisse_kayit_id
                               WHERE h.tasinmaz_kayit_id = t.id AND k.bizim AND k.islenme_tarihi IS NOT NULL ORDER BY 1),
                        (SELECT max(h.bizim_haciz_tarihi)::date FROM sorgu_tasinmaz_hisse h WHERE h.tasinmaz_kayit_id = t.id)
                   FROM son JOIN sorgu_tasinmaz t ON t.sorgu_id = son.id
                  WHERE son.durum = 'var' AND son.sorgu_turu = 'tapu' ORDER BY son.dosya_id, son.borclu_id, t.sira, t.id"
            ),
            &[&dosyalar],
        )
        .map_err(hata)?
    {
        let (il, ilce, mahalle, ada, parsel): (String, String, String, String, String) = (r.get(5), r.get(6), r.get(7), r.get(8), r.get(9));
        let ada_parsel = if ada.trim().is_empty() { parsel.trim().to_string() } else { format!("{}/{}", ada.trim(), parsel.trim()) };
        out.push(VarlikHaczi {
            tur: "tasinmaz",
            dosya: r.get(0),
            bag: r.get(1),
            sorgu: r.get(2),
            sorgu_gunu: r.get(3),
            kayit: r.get(4),
            es: tasinmaz_anahtari(&il, &ilce, &mahalle, &ada, &parsel),
            konu: [il.trim(), ilce.trim(), mahalle.trim(), ada_parsel.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" / "),
            gunler: gunler(r.get(10), r.get(11)),
            korumali: false,
        });
    }
    Ok(out)
}

/// Geçmiş için zincirin kart bilgisi.
#[derive(Debug, Clone, Default)]
pub struct GecmisZinciri {
    pub b: ZincirBilgi,
    /// "Tümü" grubu (yenilenmişse `yenilendi`) ve adı.
    pub grup: &'static str,
    pub etiket: String,
    /// Talep · işlem · sonuç özeti.
    pub ozet: String,
}

/// Varlığın haciz durumu ve geçmişi (en yeni üstte). Saf işlev.
///
/// Haciz kayıtları: sorgudaki her haciz şerhimiz (yakın günlü zincir varsa ona bağlanır) ve şerhe bağlanamayan
/// uygulanmış zincirler. En yenisinin durumu varlığın durumudur: geçerli / düşmek üzere / düştü. Daha yeni bir haczi
/// olan eski kayıt "yenilendi"dir. Uygulanmamış zincirler (talep, karar, işlem bekleyen, ret, kaldırma) kendi
/// durumlarıyla sıraya girer.
pub fn gecmis(v: &VarlikHaczi, zincirler: &[&GecmisZinciri], bugun: NaiveDate) -> (Value, Vec<Value>) {
    struct Kayit<'a> {
        gun: Option<NaiveDate>,
        haciz: bool,
        sorgudan: bool,
        z: Option<&'a GecmisZinciri>,
    }
    let tol = v.yakinlik();
    let mut kayitlar: Vec<Kayit> = Vec::new();
    let mut kullanilan: Vec<i64> = Vec::new();
    for d in &v.gunler {
        // Bu şerhe en yakın uygulanmış zincir.
        let z = zincirler
            .iter()
            .copied()
            .filter(|z| z.b.uygulandi && !kullanilan.contains(&z.b.id))
            .filter_map(|z| z.b.gun.map(|g| ((g - *d).num_days().abs(), z)))
            .filter(|(f, _)| *f <= tol)
            .min_by_key(|(f, z)| (*f, z.b.id))
            .map(|(_, z)| z);
        if let Some(z) = z {
            kullanilan.push(z.b.id);
        }
        kayitlar.push(Kayit { gun: Some(*d), haciz: true, sorgudan: true, z });
    }
    for z in zincirler.iter().copied().filter(|z| !kullanilan.contains(&z.b.id)) {
        kayitlar.push(Kayit { gun: if z.b.uygulandi { z.b.gun.or(z.b.ilk) } else { z.b.ilk.or(z.b.gun) }, haciz: z.b.uygulandi, sorgudan: false, z: Some(z) });
    }
    kayitlar.sort_by(|a, b| b.gun.cmp(&a.gun).then(b.haciz.cmp(&a.haciz)));
    let haciz_gunleri: Vec<NaiveDate> = kayitlar.iter().filter(|k| k.haciz).filter_map(|k| k.gun).collect();
    let son_haciz = haciz_gunleri.iter().copied().max();

    // Haczin kendi durumu (en son haciz): (etiket, metin, ton, grup).
    let durum_hesapla = |g: NaiveDate| -> (String, String, &'static str, &'static str) {
        if v.korumali {
            return ("Geçerli".into(), "Yakalama şerhi var: haciz düşmez".into(), "iyi", "var");
        }
        match haciz_son_gunu(g) {
            Some(son) => {
                let k = (son - bugun).num_days();
                if k < 0 {
                    ("Düştü".into(), format!("Son gün {} geçti ({} gün önce)", gy(son), -k), "kritik", "dustu")
                } else if k <= UZERE_GUN {
                    ("Düşmek üzere".into(), format!("Son gün {} ({k} gün kaldı)", gy(son)), "uyari", "uzere")
                } else {
                    ("Geçerli".into(), format!("Son gün {} ({k} gün kaldı)", gy(son)), "iyi", "var")
                }
            }
            None => ("Geçerli".into(), String::new(), "iyi", "var"),
        }
    };

    let satirlar: Vec<Value> = kayitlar
        .iter()
        .map(|k| {
            let kaynak = match (k.sorgudan, k.z.is_some()) {
                (true, true) => "Sorguda haczimiz; haciz adımları evrakta",
                (true, false) => "Sorguda haczimiz (evrakta adımı bulunamadı)",
                _ => "Evraktaki haciz adımı",
            };
            let ozet = k.z.map(|z| z.ozet.clone()).unwrap_or_default();
            let (durum, metin, ton) = match (k.haciz, k.gun) {
                (true, Some(g)) => match haciz_gunleri.iter().copied().filter(|d| (*d - g).num_days() > tol).min() {
                    Some(yeni) => ("Yenilendi".to_string(), format!("{} günü yeniden haciz konuldu", gy(yeni)), "notr"),
                    None => {
                        let (e, m, t, _) = durum_hesapla(g);
                        (e, m, t)
                    }
                },
                (true, None) => ("Haciz".to_string(), "Haciz günü bilinmiyor".to_string(), "notr"),
                _ => {
                    let z = k.z.expect("zincirsiz kayıt yalnız sorgudan gelir");
                    let ton = match z.grup {
                        "red" => "kritik",
                        "karar" | "islem" => "bekle",
                        _ => "notr",
                    };
                    (z.etiket.clone(), String::new(), ton)
                }
            };
            json!({"gun": k.gun.map(gy).unwrap_or_default(), "kaynak": kaynak, "durum": durum, "metin": metin, "ton": ton, "ozet": ozet,
                   "zincir": k.z.map(|z| z.b.id)})
        })
        .collect();

    let ozet = match son_haciz {
        Some(g) => {
            let (e, m, t, grup) = durum_hesapla(g);
            json!({"grup": grup, "etiket": e, "metin": m, "ton": t, "haciz": gy(g)})
        }
        None if zincirler.iter().any(|z| matches!(z.grup, "karar" | "islem" | "okunmadi")) => {
            json!({"grup": "surecte", "etiket": "Süreçte", "metin": "Haciz adımı sürüyor; sorguda haczimiz yok", "ton": "bekle", "haciz": ""})
        }
        None => json!({"grup": "yok", "etiket": "Haczimiz yok", "metin": "Sorguda haczimiz görünmüyor", "ton": "bilgi", "haciz": ""}),
    };
    (ozet, satirlar)
}

// ── Testler ──────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn g(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }
    fn arac(es: &str, gunler: &[&str]) -> VarlikHaczi {
        VarlikHaczi { tur: "arac", dosya: 1, es: plaka_anahtari(es), konu: es.into(), gunler: gunler.iter().map(|x| g(x)).collect(), ..Default::default() }
    }
    fn zincir(id: i64, kalem: &str, konular: &[&str], gun: Option<&str>, uygulandi: bool) -> ZincirBilgi {
        ZincirBilgi { id, dosya: 1, kalem: kalem.into(), konular: konular.iter().map(|x| x.to_string()).collect(), gun: gun.map(g), ilk: gun.map(g), uygulandi }
    }

    #[test]
    fn baglama() {
        let v = vec![
            arac("34 ABC 123", &["2024-03-01", "2025-06-10"]),
            arac("06 XY 99", &["2025-06-12"]),
            VarlikHaczi {
                tur: "tasinmaz",
                dosya: 1,
                es: tasinmaz_anahtari("İZMİR", "KARŞIYAKA", "BAHÇELİEVLER", "120", "7"),
                gunler: vec![g("2025-02-01")],
                ..Default::default()
            },
        ];
        // Konudan: plaka biçimi önemli değil.
        assert_eq!(bagla(&zincir(1, "arac", &["34ABC123"], None, true), &v), vec![0]);
        // Konu okunmamış: günden (7 gün içinde); iki araca aynı yazıyla konmuş haciz ikisine de bağlanır.
        assert_eq!(bagla(&zincir(2, "arac", &[], Some("2025-06-11"), true), &v), vec![0, 1]);
        assert!(bagla(&zincir(3, "arac", &[], Some("2025-07-01"), true), &v).is_empty());
        // Taşınmaz: konu "İL / İLÇE / MAHALLE / ada/parsel"; günde 30 gün pay.
        assert_eq!(bagla(&zincir(4, "tasinmaz", &["İZMİR / KARŞIYAKA / BAHÇELİEVLER / 120/7 (bağımsız bölüm 3)"], None, true), &v), vec![2]);
        assert_eq!(bagla(&zincir(5, "tasinmaz", &[], Some("2025-02-25"), true), &v), vec![2]);
        // Banka zinciri bağlanmaz; başka dosyanın varlığı da.
        assert!(bagla(&zincir(6, "banka", &["ZİRAAT"], Some("2025-06-10"), true), &v).is_empty());
        let mut z = zincir(7, "arac", &["34ABC123"], None, true);
        z.dosya = 2;
        assert!(bagla(&z, &v).is_empty());
    }

    #[test]
    fn yenilenen_hacizler() {
        let v = vec![arac("34ABC123", &["2024-03-01", "2025-06-10"]), arac("06XY99", &["2024-03-01"])];
        let z = vec![
            // Eski haciz: aynı araca 2025'te yeniden konmuş → yenilendi.
            zincir(1, "arac", &["34ABC123"], Some("2024-03-01"), true),
            // Yeni haciz: kendisi yenilenmemiş.
            zincir(2, "arac", &["34ABC123"], Some("2025-06-10"), true),
            // İki araca konmuş eski haciz: biri yenilenmemiş → düşme uyarısı kalır.
            zincir(3, "arac", &[], Some("2024-03-02"), true),
            // Uygulanmamış zincir yenilenmiş sayılmaz.
            zincir(4, "arac", &["34ABC123"], Some("2024-01-01"), false),
        ];
        let y = yenilenenler(&z, &v);
        assert_eq!(y.get(&1), Some(&g("2025-06-10")));
        assert!(!y.contains_key(&2) && !y.contains_key(&3) && !y.contains_key(&4));
        // Sorgu eski kalmışsa yeni zincir de yeniler.
        let v2 = vec![arac("34ABC123", &["2024-03-01"])];
        let z2 = vec![zincir(1, "arac", &["34ABC123"], Some("2024-03-01"), true), zincir(2, "arac", &["34ABC123"], Some("2025-05-01"), true)];
        assert_eq!(yenilenenler(&z2, &v2).get(&1), Some(&g("2025-05-01")));
    }

    #[test]
    fn varlik_gecmisi() {
        let bugun = g("2026-11-29");
        let v = arac("34ABC123", &["2024-03-01", "2026-01-10"]);
        let gz = |b: ZincirBilgi, grup: &'static str, etiket: &str| GecmisZinciri { b, grup, etiket: etiket.into(), ozet: "Talep → Kabul · Mahrumiyet eklendi".into() };
        let z1 = gz(zincir(1, "arac", &["34ABC123"], Some("2024-03-01"), true), "yenilendi", "Yenilendi");
        let z2 = gz(zincir(2, "arac", &["34ABC123"], Some("2026-01-11"), true), "var", "Haciz uygulandı");
        let z3 = gz(zincir(3, "arac", &["34ABC123"], Some("2026-10-01"), false), "karar", "Karar bekleniyor");
        let (ozet, s) = gecmis(&v, &[&z1, &z2, &z3], bugun);
        assert_eq!(ozet["grup"], "uzere", "2026-01-10 haczinin son günü 2027-01-10: 42 gün");
        assert_eq!(s.len(), 3);
        assert_eq!((s[0]["gun"].as_str(), s[0]["durum"].as_str(), s[0]["zincir"].as_i64()), (Some("01.10.2026"), Some("Karar bekleniyor"), Some(3)));
        assert_eq!((s[1]["gun"].as_str(), s[1]["durum"].as_str(), s[1]["zincir"].as_i64()), (Some("10.01.2026"), Some("Düşmek üzere"), Some(2)));
        // Eski haciz düşmüş yazılmaz.
        assert_eq!((s[2]["gun"].as_str(), s[2]["durum"].as_str(), s[2]["ton"].as_str(), s[2]["zincir"].as_i64()), (Some("01.03.2024"), Some("Yenilendi"), Some("notr"), Some(1)));
        // Yeniden konmamışsa son haciz düşmüş görünür.
        let (ozet, s) = gecmis(&arac("34ABC123", &["2024-03-01"]), &[], bugun);
        assert_eq!((ozet["grup"].as_str(), s[0]["durum"].as_str(), s[0]["ton"].as_str()), (Some("dustu"), Some("Düştü"), Some("kritik")));
        // Yakalama şerhi: düşmez.
        let mut k = arac("34ABC123", &["2020-03-01"]);
        k.korumali = true;
        assert_eq!(gecmis(&k, &[], bugun).0["grup"], "var");
        // Haczimiz yok, adım sürüyor.
        assert_eq!(gecmis(&arac("34ABC123", &[]), &[&z3], bugun).0["grup"], "surecte");
        assert_eq!(gecmis(&arac("34ABC123", &[]), &[], bugun).0["grup"], "yok");
    }
}
