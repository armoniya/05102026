//! Maaş haczi: borçlunun SGK işverenleri ve bu dosyadaki maaş haczi adımları (30.11.2026; kullanıcı: "SGK 4/a işveren
//! bilgileri var bak orayı inceler misin? Veritabanında işveren bilgileri mevcut").
//!
//! `GET /__cu__/veri/maas_haczi?dosya=` → borçlu başına işverenler (kişi düzeyindeki işveren rehberinden: `isveren`,
//! `borclu_isveren`; bütün dosyaların SGK sorgularından) ve her işveren için:
//!   - bu dosyada o işverene maaş haczi gitmiş mi: haciz adımlarında (`haciz_zincir`, kalem `maas`) talep metninden okunan
//!     işveren (`konular`) ya da tebligat muhatabı aynı işverense "gonderildi"; dosyada maaş adımı var ama işvereni belge
//!     okunmadığı için bilinmiyorsa "belirsiz"; kamu işverende KEP'le giden yazı (tebligat yok) "gonderildi" sayılır;
//!   - UYAP'ın maaş haczi talep cümlesi (talep belgesindeki biçim; `icra_haciz_belge::kalem_cumlesi` aynı biçimi okur).
//! Güncel işveren: işten çıkışı yok ve son prim dönemi son dört ay içinde (UYAP işten çıkış tarihini göndermiyor; dönem
//! ilerlemiyorsa borçlu ayrılmış olabilir). UYAP'a istek atmaz.

use chrono::{Datelike, NaiveDate};
use postgres::GenericClient;
use serde_json::{json, Value};

use crate::icra_haciz_varlik::{isveren_anahtari, isveren_es};

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// "2026/10" → (2026, 10).
pub fn donem_coz(donem: &str) -> Option<(i32, u32)> {
    let (y, a) = donem.trim().split_once('/')?;
    let (y, a): (i32, u32) = (y.trim().parse().ok()?, a.trim().parse().ok()?);
    (1..=12).contains(&a).then_some((y, a))
}

/// Son prim dönemi bugüne en çok `ay` ay uzaksa güncel. Dönemi yoksa (kamu) yalnız işten çıkışa bakılır.
pub fn guncel_mi(donem: &str, cikis: Option<NaiveDate>, bugun: NaiveDate, ay: i32) -> bool {
    if cikis.is_some() {
        return false;
    }
    match donem_coz(donem) {
        Some((y, a)) => (bugun.year() * 12 + bugun.month() as i32) - (y * 12 + a as i32) <= ay,
        None => true,
    }
}

/// UYAP'ın maaş haczi talep cümlesi (talep belgesindeki biçim).
pub fn talep_cumlesi(unvan: &str, adres: &str, kamu: bool) -> String {
    let unvan = unvan.split_whitespace().collect::<Vec<_>>().join(" ");
    let adres = adres.split_whitespace().collect::<Vec<_>>().join(" ");
    if kamu {
        format!("{unvan} ' de Çalışan Kamu durumuna göre maaşının 1/4 üne, tazminatlarının tamamına,(Adres:{adres}) haciz konulmasını")
    } else {
        format!("{unvan} ' de Çalışan Özel durumuna göre maaşının 1/4 üne, tazminatlarının, sosyal hak ve alacaklarının tamamına,(Adres:{adres}) haciz konulmasını")
    }
}

/// Bir maaş zinciri (haciz adımı) özeti.
#[derive(Debug, Clone, Default)]
pub struct MaasZinciri {
    pub talep: Option<NaiveDate>,
    pub karar: String,
    pub durum: String,
    pub kep: bool,
    pub konular: Vec<String>,
    /// (muhatap, tebligat günü, sonuç kodu, sonuç günü, cevaplı, tebligat evrak no)
    pub tebligatlar: Vec<(String, Option<String>, String, Option<String>, bool, i64)>,
}

/// İşverene ait zincir mi: talep metnindeki işveren ya da tebligat muhatabı aynı işveren.
pub fn isverenin_mi(z: &MaasZinciri, unvan: &str) -> bool {
    let a = isveren_anahtari(unvan);
    z.konular.iter().any(|k| isveren_es(&isveren_anahtari(k), &a)) || z.tebligatlar.iter().any(|t| isveren_es(&isveren_anahtari(&t.0), &a))
}

/// İşveren için durum: (kod, eşleşen zincir sırası). Saf işlev.
///   gonderildi: eşleşen zincir var (en yenisi döner); kamu işverende işvereni belirsiz KEP'li zincir de sayılır.
///   belirsiz: işvereni bilinmeyen (talep metni okunmamış, tebligatı yok) maaş zinciri var.
///   gonderilmedi: yok.
pub fn isveren_durumu(zincirler: &[MaasZinciri], unvan: &str, kamu: bool) -> (&'static str, Option<usize>) {
    if let Some(i) = zincirler.iter().position(|z| isverenin_mi(z, unvan)) {
        return ("gonderildi", Some(i));
    }
    let bilinmeyen = |z: &MaasZinciri| z.konular.is_empty() && z.tebligatlar.is_empty();
    if kamu {
        if let Some(i) = zincirler.iter().position(|z| z.kep && z.konular.is_empty()) {
            return ("gonderildi", Some(i));
        }
    }
    if let Some(i) = zincirler.iter().position(bilinmeyen) {
        return ("belirsiz", Some(i));
    }
    ("gonderilmedi", None)
}

/// Tebligatın aşaması (kullanıcı 30.11.2026: fiziki tebligatta "oluşturuldu → postaya verildi → tebliğ / iade").
/// Saf işlev. `sonuc`: zincirdeki sonuç kodu (edildi / iade / bekliyor / boş).
///   edildi | iade: sonuç belli; e_tebligat: elektronik gönderildi, sonuç bekleniyor;
///   olusturuldu: fiziki, barkod yok ya da PTT'de kayıt yok / yalnız kabul (icra_durum::takip_asamasi_hesapla ile aynı ölçü);
///   postada: PTT'de kabul ötesi hareket var.
pub fn tebligat_asamasi(e_tebligat: bool, barkod: &str, ptt: &str, sonuc: &str) -> &'static str {
    match sonuc {
        "edildi" => return "edildi",
        "iade" => return "iade",
        _ => {}
    }
    if e_tebligat {
        return "e_tebligat";
    }
    let p = crate::icra_tebligat::tr_kucuk(ptt);
    if barkod.trim().is_empty() || p.trim().is_empty() || p.contains("kayit yok") || p.contains("kabul") {
        "olusturuldu"
    } else {
        "postada"
    }
}

fn gun_metni(g: Option<NaiveDate>) -> Option<String> {
    g.map(|x| x.format("%d.%m.%Y").to_string())
}

fn iso_gun(v: &Value) -> Option<String> {
    let m = v.as_str()?;
    NaiveDate::parse_from_str(m.get(..10)?, "%Y-%m-%d").ok().map(|g| g.format("%d.%m.%Y").to_string())
}

pub fn dosya_maas<C: GenericClient>(c: &mut C, dosya: i64, bugun: NaiveDate) -> Result<Value, String> {
    let zincirler: Vec<MaasZinciri> = c
        .query(
            "SELECT talep_tarihi::date, coalesce(karar, ''), durum, kep, ayrinti FROM haciz_zincir
              WHERE dosya_id = $1 AND kalem = 'maas' ORDER BY coalesce(talep_tarihi::date, ilk_gun) DESC NULLS LAST, id DESC",
            &[&dosya],
        )
        .map_err(hata)?
        .iter()
        .map(|s| {
            let a: Value = s.get(4);
            // İşveren cevabı ("Maaş Bilgisi Evrakı") tebligata barkodla bağlanmaz: zincirde cevap varsa tebligatlar cevaplı
            // (icra_haciz_zincir "hepsi_cevapli" ve icra_haciz_liste ile aynı kural; 13.12.2026).
            let cevap_var = a["cevaplar"].as_array().is_some_and(|c| !c.is_empty());
            MaasZinciri {
                talep: s.get(0),
                karar: s.get(1),
                durum: s.get(2),
                kep: s.get(3),
                konular: a["konular"].as_array().map(|x| x.iter().filter_map(|k| k.as_str().map(String::from)).collect()).unwrap_or_default(),
                tebligatlar: a["tebligatlar"]
                    .as_array()
                    .map(|x| {
                        x.iter()
                            .map(|t| {
                                (t["muhatap"].as_str().unwrap_or("").to_string(), iso_gun(&t["gun"]), t["sonuc"].as_str().unwrap_or("").to_string(),
                                 iso_gun(&t["sonuc_gunu"]), cevap_var || !t["cevap_no"].is_null(), t["no"].as_i64().unwrap_or(0))
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            }
        })
        .collect();
    // Programdan gönderilen maaş haczi talepleri (maas_haczi_gonder; evrak listesi gelene kadar "gönderildi" bilgisi bundan).
    let gonderimler = crate::maas_haczi_gonder::son_gonderimler(c, dosya)?;
    let mut borclular = Vec::new();
    for b in c
        .query(
            &format!(
                "SELECT x.id, x.taraf_id, {} FROM dosya_taraf x JOIN taraf t ON t.id = x.taraf_id
                  WHERE x.dosya_id = $1 AND x.rol = 'borclu' AND x.uyapta_gorulmedi IS NULL ORDER BY x.sira, x.id",
                crate::icra_api::ad_sql("t")
            ),
            &[&dosya],
        )
        .map_err(hata)?
    {
        let (bag, taraf, ad): (i64, i64, String) = (b.get(0), b.get(1), b.get(2));
        let mut isverenler = Vec::new();
        for r in c
            .query(
                "SELECT i.tur, i.unvan, i.vergi_no, i.sicil_no, i.adres, i.il, i.ilce, bi.kapsam, bi.ise_giris, bi.isten_cikis, bi.donem, bi.araci_turu,
                        coalesce(a.unvan, ''), coalesce(a.adres, ''), coalesce(a.sicil_no, ''), coalesce(a.vergi_no, ''), bi.unvan, bi.son_gorulme::date,
                        COALESCE((SELECT c.isveren_tckn FROM sorgu_sgk_calisma c WHERE c.isveren_id = i.id AND c.isveren_tckn <> '' ORDER BY c.id DESC LIMIT 1), '')
                   FROM borclu_isveren bi JOIN isveren i ON i.id = bi.isveren_id LEFT JOIN isveren a ON a.id = bi.asil_isveren_id
                  WHERE bi.taraf_id = $1 ORDER BY bi.isten_cikis NULLS FIRST, bi.son_gorulme DESC, bi.id DESC",
                &[&taraf],
            )
            .map_err(hata)?
        {
            let kamu = r.get::<_, String>(0) == "kamu" || r.get::<_, String>(7) == "4C";
            let unvan: String = r.get(1);
            let adres: String = r.get(4);
            let (il, ilce): (String, String) = (r.get(5), r.get(6));
            let donem: String = r.get(10);
            let cikis: Option<NaiveDate> = r.get(9);
            let guncel = guncel_mi(&donem, cikis, bugun, 4);
            let (mut durum, zi) = isveren_durumu(&zincirler, &unvan, kamu);
            let z = zi.map(|i| &zincirler[i]);
            let a = isveren_anahtari(&unvan);
            let anahtar40: String = a.chars().take(40).collect();
            // Programdan son deneme (bu borçlu + işveren).
            let son = gonderimler.iter().find(|g| g.0 == bag && g.1 == a);
            let program_gunu = son.filter(|g| g.3 == "gonderildi").map(|g| g.2);
            if durum != "gonderildi" && program_gunu.is_some() {
                durum = "gonderildi";
            }
            // İşe yeniden başlama (kullanıcı 30.11.2026): işe giriş, bu işverene giden son talepten sonraysa yeni müzekkere gerekebilir.
            let giris: Option<NaiveDate> = r.get(8);
            let son_talep = [z.and_then(|z| z.talep), program_gunu].into_iter().flatten().max();
            let yeniden = durum == "gonderildi" && matches!((giris, son_talep), (Some(gi), Some(st)) if gi > st);
            if yeniden {
                durum = "yeniden";
            }
            let vkn: String = r.get::<_, String>(2).chars().filter(|c| c.is_ascii_digit()).collect();
            let tc: String = r.get::<_, String>(18).chars().filter(|c| c.is_ascii_digit()).collect();
            let kimlik = if vkn.len() == 10 { "vkn" } else if tc.len() == 11 { "tckn" } else { "" };
            let teb = z.and_then(|z| z.tebligatlar.iter().find(|t| isveren_es(&isveren_anahtari(&t.0), &a)).or(z.tebligatlar.first()));
            let talep_adresi = if adres.trim().is_empty() { [ilce.as_str(), il.as_str()].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" / ") } else { adres.clone() };
            isverenler.push(json!({
                "unvan": unvan, "anahtar": anahtar40, "kamu": kamu, "kapsam": r.get::<_, String>(7), "kimlik": kimlik,
                "program": son.map(|g| json!({"gun": g.2.format("%d.%m.%Y").to_string(), "sonuc": g.3, "mesaj": g.4})),
                "son_talep": gun_metni(son_talep),
                "vergi": r.get::<_, String>(2), "sicil": r.get::<_, String>(3), "adres": adres, "il": il, "ilce": ilce,
                "giris": gun_metni(giris), "cikis": gun_metni(cikis), "donem": donem, "guncel": guncel,
                "araci": r.get::<_, String>(11), "asil_unvan": r.get::<_, String>(12), "asil_adres": r.get::<_, String>(13),
                "asil_sicil": r.get::<_, String>(14), "asil_vergi": r.get::<_, String>(15), "gorev": r.get::<_, String>(16),
                "son_gorulme": gun_metni(r.get(17)),
                "durum": durum,
                "zincir": z.map(|z| json!({"talep": gun_metni(z.talep), "talep_iso": z.talep.map(|t| t.to_string()), "karar": z.karar, "durum_kod": z.durum,
                                            "kep": z.kep, "tebligat_sayi": z.tebligatlar.len()})),
                "tebligat": match teb {
                    Some(t) => {
                        // Tebligat kaydı: e-tebligat mı, barkod ve PTT durumu (aşama için).
                        let k = c
                            .query_opt(
                                "SELECT elektronik_tebligat, barkod, ptt_durumu, son_islem_zamani::date FROM tebligat_barkod
                                  WHERE dosya_id = $1 AND birim_evrak_no = $2",
                                &[&dosya, &(t.5 as i32)],
                            )
                            .map_err(hata)?;
                        let (e_teb, barkod, ptt, ptt_gunu): (bool, String, String, Option<NaiveDate>) =
                            k.map(|k| (k.get(0), k.get(1), k.get(2), k.get(3))).unwrap_or((false, String::new(), String::new(), None));
                        let asama = tebligat_asamasi(e_teb, &barkod, &ptt, &t.2);
                        json!({"muhatap": t.0, "gun": t.1, "sonuc": t.2, "sonuc_gunu": t.3, "cevapli": t.4, "e_tebligat": e_teb, "asama": asama,
                               "barkod": barkod, "ptt": ptt, "ptt_gunu": gun_metni(ptt_gunu)})
                    }
                    None => Value::Null,
                },
                "talep_metni": talep_cumlesi(&unvan, &talep_adresi, kamu),
            }));
        }
        borclular.push(json!({"bag": bag, "ad": ad, "isverenler": isverenler}));
    }
    let bilinmeyen = zincirler.iter().filter(|z| z.konular.is_empty() && z.tebligatlar.is_empty()).count();
    Ok(json!({"borclular": borclular, "maas_adimi": zincirler.len(), "isvereni_bilinmeyen_adim": bilinmeyen}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(y: i32, a: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, a, d).unwrap()
    }

    #[test]
    fn tebligat_asamalari() {
        assert_eq!(tebligat_asamasi(false, "", "", ""), "olusturuldu", "barkod yok");
        assert_eq!(tebligat_asamasi(false, "4000000000002", "KAYIT YOK", "bekliyor"), "olusturuldu");
        assert_eq!(tebligat_asamasi(false, "4000000000002", "Kabul", ""), "olusturuldu");
        assert_eq!(tebligat_asamasi(false, "4000000000002", "DAĞITIMDA", "bekliyor"), "postada");
        assert_eq!(tebligat_asamasi(false, "4000000000002", "TESLİM EDİLDİ", "edildi"), "edildi");
        assert_eq!(tebligat_asamasi(false, "4000000000002", "İADE", "iade"), "iade");
        assert_eq!(tebligat_asamasi(true, "", "", ""), "e_tebligat");
        assert_eq!(tebligat_asamasi(true, "", "E-Tebligat: tebliğ edildi", "edildi"), "edildi");
    }

    #[test]
    fn donem_ve_guncellik() {
        let bugun = g(2026, 11, 30);
        assert!(guncel_mi("2026/10", None, bugun, 4));
        assert!(guncel_mi("2026/07", None, bugun, 4));
        assert!(!guncel_mi("2026/06", None, bugun, 4), "beş ay önce: ayrılmış olabilir");
        assert!(!guncel_mi("2026/10", Some(g(2026, 11, 1)), bugun, 4));
        assert!(guncel_mi("", None, bugun, 4), "kamu: dönem yok");
        assert_eq!(donem_coz("2025/13"), None);
    }

    #[test]
    fn talep_metni_belge_okuyucusuyla_uyumlu() {
        let m = talep_cumlesi("ÖRNEK  GIDA LTD. ŞTİ.", "ÖRNEK MAH. 1 SK. NO:2 DENİZLİ", false);
        assert_eq!(m, "ÖRNEK GIDA LTD. ŞTİ. ' de Çalışan Özel durumuna göre maaşının 1/4 üne, tazminatlarının, sosyal hak ve alacaklarının tamamına,(Adres:ÖRNEK MAH. 1 SK. NO:2 DENİZLİ) haciz konulmasını");
        let k = crate::icra_haciz_belge::kalem_cumlesi(&m);
        assert_eq!((k.kalem, k.kamu_mu()), ("maas", false), "kendi okuyucumuz aynı cümleyi maaş kalemi olarak tanır");
        let k = crate::icra_haciz_belge::kalem_cumlesi(&talep_cumlesi("ÖRNEK İL MÜDÜRLÜĞÜ", "İZMİR", true));
        assert_eq!((k.kalem, k.kamu_mu()), ("maas", true));
    }

    #[test]
    fn isveren_eslesmesi() {
        let z = |konular: &[&str], muhatap: &[&str], kep: bool| MaasZinciri {
            konular: konular.iter().map(|x| x.to_string()).collect(),
            tebligatlar: muhatap.iter().map(|m| (m.to_string(), None, "edildi".into(), None, false, 0)).collect(),
            kep,
            ..Default::default()
        };
        let l = vec![z(&[], &["ESKİ İŞVEREN A.Ş."], false), z(&["ÖRNEK GIDA SAN. VE TİC. LTD. ŞTİ."], &[], false)];
        assert_eq!(isveren_durumu(&l, "ÖRNEK GIDA SANAYİ VE TİCARET LİMİTED ŞİRKETİ", false), ("gonderildi", Some(1)));
        assert_eq!(isveren_durumu(&l, "ESKİ İŞVEREN ANONİM ŞİRKETİ", false), ("gonderildi", Some(0)));
        assert_eq!(isveren_durumu(&l, "YENİ İŞVEREN LTD", false), ("gonderilmedi", None));
        let b = vec![z(&[], &[], false)];
        assert_eq!(isveren_durumu(&b, "YENİ İŞVEREN LTD", false), ("belirsiz", Some(0)));
        let k = vec![z(&[], &[], true)];
        assert_eq!(isveren_durumu(&k, "ÖRNEK İL MÜDÜRLÜĞÜ", true), ("gonderildi", Some(0)), "kamu: KEP'li yazı");
    }
}
