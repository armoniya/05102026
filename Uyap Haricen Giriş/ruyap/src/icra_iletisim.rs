//! İletişim notları (30.11.2026; dosya penceresi 3. aşama, plan notu `dosya-penceresi.md`).
//!
//! Dosya penceresinin "Ne oldu" sekmesindeki "İletişim notları" bölümü (eski adı "Görüşme ve dosya notları"). Her büro
//! kullanıcısı not ekler: tarih-saat, görüşme şekli, görüşülen kişi, görüşmeyi yapan, not. Kullanıcı kararı
//! (30.11.2026): not şimdilik silinemez ve düzeltilemez; bu yüzden yalnız iki uç var:
//!   - `GET  iletisim_notlari?dosya=` → `{notlar: [...], kullanicilar: [...], ben: {id, ad}|null}`
//!   - `POST iletisim_notu` `{dosya, zaman: "YYYY-MM-DDTHH:MM", sekil, gorusulen, gorusen, metin, taraf_id?, telefon?, taraf_bag?,
//!      odeme?: {tarih: "YYYY-MM-DD", tutar, sorumlu_id?}, is?: {baslik, son_tarih?, sorumlu_id?, sablon_id?}}`
//!
//! 4. aşama (30.11.2026): nottan iş atanabilir; ödeme sözü ayrı iş listesi kalemidir ("Ödeme Sözü" etiketi, şablon
//! `h-odeme-sozu`, son günü söz günü). Not ve işler tek işlemde yazılır; not yine silinemez / düzeltilemez.
//!
//! 12.12.2026: notta görüşülen numara (`telefon`) saklanır. Görüşülen dosyanın bir tarafıysa (`taraf_bag`, dosya tarafı
//! kimliği) numara o kişinin numaralarına kendiliğinden eklenir (`taraf_telefon`, kaynak "gorusme").
//!
//! Notu yazan, isteği yapan oturumdan alınır (gövdeden değil). UYAP'a istek gitmez.

use chrono::{Local, NaiveDateTime, TimeZone};
use postgres::GenericClient;
use serde_json::{json, Value};

use crate::icra_tebligat as teb;

pub const SEKILLER: &[(&str, &str)] =
    &[("telefon", "Telefon"), ("yuz_yuze", "Yüz yüze"), ("eposta", "E-posta"), ("whatsapp", "WhatsApp"), ("diger", "Diğer")];

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// Oturumdaki hesaptan büro kullanıcısı (id, ad). Hesap yoksa (yerel, oturumsuz istek) `None`.
pub(crate) fn ben<C: GenericClient>(c: &mut C, hesap: Option<&str>) -> Result<Option<(i64, String)>, String> {
    let Some(h) = hesap.map(str::trim).filter(|h| !h.is_empty()) else { return Ok(None) };
    let k = crate::is_api::kisi_getir(c, h)?;
    let ad: String = c.query_one("SELECT ad FROM kullanici WHERE id = $1", &[&k.id]).map_err(hata)?.get(0);
    Ok(Some((k.id, if ad.trim().is_empty() { h.to_string() } else { ad })))
}

pub fn oku<C: GenericClient>(c: &mut C, dosya: i64, hesap: Option<&str>) -> Result<Value, String> {
    let notlar: Vec<Value> = c
        .query(
            "SELECT n.id, to_char(n.zaman, 'DD.MM.YYYY HH24:MI'), to_char(n.zaman, 'YYYY-MM-DD HH24:MI'), n.sekil, n.gorusulen,
                    n.gorusen_ad, n.metin, n.yazan_ad, to_char(n.olusturulma, 'DD.MM.YYYY HH24:MI'),
                    to_char(n.odeme_tarihi, 'DD.MM.YYYY'), n.odeme_tutari::float8, n.odeme_gorev_id, og.durum, og.sonuc,
                    n.gorev_id, g.baslik, g.durum, n.telefon
               FROM iletisim_notu n
               LEFT JOIN gorev og ON og.id = n.odeme_gorev_id
               LEFT JOIN gorev g ON g.id = n.gorev_id
              WHERE n.dosya_id = $1 ORDER BY n.zaman DESC, n.id DESC",
            &[&dosya],
        )
        .map_err(hata)?
        .iter()
        .map(|s| {
            json!({
                "id": s.get::<_, i64>(0), "zaman": s.get::<_, String>(1), "sira": s.get::<_, String>(2),
                "sekil": s.get::<_, String>(3), "gorusulen": s.get::<_, String>(4), "gorusen": s.get::<_, String>(5),
                "metin": s.get::<_, String>(6), "yazan": s.get::<_, String>(7), "yazildi": s.get::<_, String>(8),
                "odeme": s.get::<_, Option<String>>(9).map(|t| json!({
                    "tarih": t, "tutar": s.get::<_, Option<f64>>(10), "gorev_id": s.get::<_, Option<i64>>(11),
                    "durum": s.get::<_, Option<String>>(12), "sonuc": s.get::<_, Option<String>>(13)})),
                "is": s.get::<_, Option<i64>>(14).map(|id| json!({"id": id, "baslik": s.get::<_, Option<String>>(15), "durum": s.get::<_, Option<String>>(16)})),
                "telefon": crate::taraf_telefon::numara_metni(&s.get::<_, String>(17)),
            })
        })
        .collect();
    let kullanicilar: Vec<Value> = crate::is_veri::kullanicilar(c)?
        .into_iter()
        .map(|k| json!({"id": k["id"], "ad": k["ad"]}))
        .collect();
    let ben = ben(c, hesap)?.map(|(id, ad)| json!({"id": id, "ad": ad}));
    let sekiller: Vec<Value> = SEKILLER.iter().map(|(k, a)| json!({"kod": k, "ad": a})).collect();
    Ok(json!({"notlar": notlar, "kullanicilar": kullanicilar, "ben": ben, "sekiller": sekiller}))
}

fn kirp(s: &str, en_cok: usize) -> String {
    s.trim().chars().take(en_cok).collect()
}

/// Tutar: sayı ya da Türkçe yazım ("5.000,50", "5000,5", "5000.50", "5.000").
pub fn tutar_coz(v: &Value) -> Option<f64> {
    if let Some(n) = v.as_f64() {
        return Some(n);
    }
    let m: String = v.as_str()?.trim().replace(['₺', ' '], "").replace("TL", "");
    if m.is_empty() {
        return None;
    }
    let sade = if m.contains(',') {
        m.replace('.', "").replace(',', ".")
    } else if m.matches('.').count() == 1 && m.split('.').nth(1).is_some_and(|k| k.len() <= 2) {
        m
    } else {
        m.replace('.', "")
    };
    sade.parse::<f64>().ok().filter(|x| x.is_finite())
}

pub fn para_metni(x: f64) -> String {
    let kurus = (x * 100.0).round() as i64;
    let tam = (kurus / 100).to_string();
    let mut gruplu = String::new();
    for (i, ch) in tam.chars().enumerate() {
        if i > 0 && (tam.len() - i) % 3 == 0 {
            gruplu.push('.');
        }
        gruplu.push(ch);
    }
    format!("{gruplu},{:02} TL", kurus % 100)
}

fn tarih_coz(v: &Value, ad: &str) -> Result<Option<chrono::NaiveDate>, String> {
    let m = v.as_str().unwrap_or("").trim();
    if m.is_empty() {
        return Ok(None);
    }
    chrono::NaiveDate::parse_from_str(m, "%Y-%m-%d").map(Some).map_err(|_| format!("{ad} okunamadı."))
}

pub fn ekle<C: GenericClient>(c: &mut C, g: &Value, hesap: Option<&str>) -> Result<Value, String> {
    let dosya = teb::tam(g, "dosya").ok_or("'dosya' eksik.")?;
    let metin = teb::metin(g, "metin");
    let metin = metin.trim();
    if metin.is_empty() {
        return Err("Not boş olamaz.".into());
    }
    if metin.chars().count() > 20_000 {
        return Err("Not çok uzun (en çok 20.000 karakter).".into());
    }
    let sekil = teb::metin(g, "sekil");
    let sekil = if sekil.is_empty() { "telefon".to_string() } else { sekil };
    if !SEKILLER.iter().any(|(k, _)| *k == sekil) {
        return Err("Görüşme şekli tanınmadı.".into());
    }
    let zaman_metni = teb::metin(g, "zaman");
    let zaman = NaiveDateTime::parse_from_str(zaman_metni.trim(), "%Y-%m-%dT%H:%M")
        .or_else(|_| NaiveDateTime::parse_from_str(zaman_metni.trim(), "%Y-%m-%d %H:%M"))
        .map_err(|_| "Tarih ve saat okunamadı.".to_string())?;
    let zaman = Local.from_local_datetime(&zaman).earliest().ok_or("Tarih ve saat geçersiz.")?;
    if zaman > Local::now() + chrono::Duration::minutes(5) {
        return Err("Görüşme tarihi ileri bir zaman olamaz.".into());
    }
    let var: bool = c.query_one("SELECT EXISTS (SELECT 1 FROM dosya WHERE id = $1)", &[&dosya]).map_err(hata)?.get(0);
    if !var {
        return Err("Dosya bulunamadı.".into());
    }
    let gorusulen = kirp(&teb::metin(g, "gorusulen"), 300);
    let yazan = ben(c, hesap)?;
    // Görüşmeyi yapan: ad yazılır; büro kullanıcılarından birinin adıyla aynıysa onun kimliği de saklanır.
    let gorusen_ad = kirp(&teb::metin(g, "gorusen"), 200);
    let gorusen_ad = if gorusen_ad.is_empty() { yazan.as_ref().map(|y| y.1.clone()).unwrap_or_default() } else { gorusen_ad };
    let gorusen_id: Option<i64> = if gorusen_ad.is_empty() {
        None
    } else {
        c.query_opt("SELECT id FROM kullanici WHERE aktif AND lower(ad) = lower($1) ORDER BY id LIMIT 1", &[&gorusen_ad])
            .map_err(hata)?
            .map(|s| s.get(0))
    };
    let (yazan_id, yazan_ad) = match yazan {
        Some((id, ad)) => (Some(id), ad),
        None => (None, String::new()),
    };
    // Ödeme sözü ve iş: önce denetlenir (not yazılmadan hata verilsin).
    let odeme = g.get("odeme").filter(|v| v.is_object());
    let odeme_bilgi = match odeme {
        Some(o) => {
            let tarih = tarih_coz(&o["tarih"], "Söz günü")?.ok_or("Ödeme sözünün gününü girin.")?;
            let tutar = tutar_coz(&o["tutar"]).ok_or("Ödeme sözünün tutarını girin (ör. 5.000,00).")?;
            if tutar <= 0.0 || tutar >= 1e12 {
                return Err("Ödeme sözünün tutarı geçersiz.".into());
            }
            Some((tarih, (tutar * 100.0).round() / 100.0, o["sorumlu_id"].as_i64()))
        }
        None => None,
    };
    let is_ = g.get("is").filter(|v| v.is_object());
    let is_bilgi = match is_ {
        Some(i) => {
            let baslik = kirp(i["baslik"].as_str().unwrap_or(""), 300);
            if baslik.is_empty() {
                return Err("Atanacak işin başlığını yazın.".into());
            }
            let son = tarih_coz(&i["son_tarih"], "İşin son günü")?;
            let sablon = i["sablon_id"].as_i64();
            if son.is_none() && sablon.is_none() {
                return Err("Atanacak işin son gününü seçin.".into());
            }
            Some((baslik, son, i["sorumlu_id"].as_i64(), sablon))
        }
        None => None,
    };
    let taraf_id = g["taraf_id"].as_i64();
    // Görüşülen numara: yazıldıysa geçerli olmalı. Görüşülen bu dosyanın bir tarafıysa numara ona da eklenir.
    let telefon = teb::metin(g, "telefon");
    let telefon = if telefon.trim().is_empty() { String::new() } else { crate::taraf_telefon::numara_coz(&telefon)? };
    let taraf_bag: Option<i64> = match g["taraf_bag"].as_i64() {
        Some(b) => c
            .query_opt("SELECT id FROM dosya_taraf WHERE id = $1 AND dosya_id = $2", &[&b, &dosya])
            .map_err(hata)?
            .map(|s| s.get(0)),
        None => None,
    };
    let mut tx = c.transaction().map_err(hata)?;
    let c = &mut tx;
    let id: i64 = c
        .query_one(
            "INSERT INTO iletisim_notu (dosya_id, zaman, sekil, gorusulen, gorusen_id, gorusen_ad, metin, yazan_id, yazan_ad, telefon)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) RETURNING id",
            &[&dosya, &zaman, &sekil, &gorusulen, &gorusen_id, &gorusen_ad, &metin, &yazan_id, &yazan_ad, &telefon],
        )
        .map_err(hata)?
        .get(0);
    let mut telefon_eklendi = false;
    if let (Some(bag), false) = (taraf_bag, telefon.is_empty()) {
        let r = crate::taraf_telefon::ekle(c, bag, &telefon, "", "gorusme", &yazan_ad)?;
        telefon_eklendi = r["yeni"].as_bool().unwrap_or(false);
    }
    let kisi = match hesap.map(str::trim).filter(|h| !h.is_empty()) {
        Some(h) => Some(crate::is_api::kisi_getir(c, h)?),
        None => None,
    };
    let bugun = Local::now().date_naive();
    let ozet: String = metin.chars().take(500).collect();
    let mut odeme_gorev = None;
    if let Some((tarih, tutar, sorumlu)) = odeme_bilgi {
        let sablon: Option<i64> =
            c.query_opt("SELECT id FROM sablon WHERE anahtar = 'h-odeme-sozu' AND aktif", &[]).map_err(hata)?.map(|r| r.get(0));
        let etiket: Option<i64> = c.query_opt("SELECT id FROM etiket WHERE anahtar = 'is-odeme-sozu'", &[]).map_err(hata)?.map(|r| r.get(0));
        let kim = if gorusulen.is_empty() { String::new() } else { format!(" – {gorusulen}") };
        let y = crate::is_veri::YeniGorev {
            baslik: format!("Ödeme sözü: {}{kim}", para_metni(tutar)),
            aciklama: format!("İletişim notundan ({}): {ozet}", zaman.format("%d.%m.%Y %H:%M")),
            sorumlu_id: sorumlu.or(yazan_id),
            son_tarih: Some(tarih),
            dosya_id: Some(dosya),
            taraf_id,
            sablon_id: sablon,
            etiketler: etiket.into_iter().collect(),
            konu: "odeme_sozu".into(),
            ..Default::default()
        };
        let gid = crate::is_veri::gorev_ac(c, kisi.as_ref(), &y, bugun)?;
        c.execute(
            "UPDATE iletisim_notu SET odeme_tarihi = $2, odeme_tutari = ($3::float8)::numeric(14,2), odeme_gorev_id = $4 WHERE id = $1",
            &[&id, &tarih, &tutar, &gid],
        )
        .map_err(hata)?;
        odeme_gorev = Some(gid);
    }
    let mut is_gorev = None;
    if let Some((baslik, son, sorumlu, sablon)) = is_bilgi {
        let y = crate::is_veri::YeniGorev {
            baslik,
            aciklama: format!("İletişim notundan ({}): {ozet}", zaman.format("%d.%m.%Y %H:%M")),
            sorumlu_id: sorumlu.or(yazan_id),
            son_tarih: son,
            dosya_id: Some(dosya),
            taraf_id,
            sablon_id: sablon,
            konu: "iletisim".into(),
            ..Default::default()
        };
        let gid = crate::is_veri::gorev_ac(c, kisi.as_ref(), &y, bugun)?;
        c.execute("UPDATE iletisim_notu SET gorev_id = $2 WHERE id = $1", &[&id, &gid]).map_err(hata)?;
        is_gorev = Some(gid);
    }
    tx.commit().map_err(hata)?;
    Ok(json!({"id": id, "odeme_gorev": odeme_gorev, "gorev": is_gorev, "telefon_eklendi": telefon_eklendi}))
}

/// Gerçek veritabanı üzerinde senaryo; `icra_api::tests` senaryosundan çağrılır.
#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client, dosya: i64) {
    let hesap = Some("not_yazan@buro");
    let o = oku(c, dosya, hesap).unwrap();
    assert!(o["notlar"].as_array().unwrap().is_empty(), "{o}");
    let ben_ad = o["ben"]["ad"].as_str().unwrap().to_string();
    assert_eq!(ben_ad, "not_yazan");
    // Boş not, tanınmayan şekil, bozuk tarih, ileri tarih reddedilir.
    assert!(ekle(c, &json!({"dosya": dosya, "zaman": "2026-11-30T10:00", "metin": "  "}), hesap).is_err());
    assert!(ekle(c, &json!({"dosya": dosya, "zaman": "2026-11-30T10:00", "metin": "x", "sekil": "faks"}), hesap).is_err());
    assert!(ekle(c, &json!({"dosya": dosya, "zaman": "dün", "metin": "x"}), hesap).is_err());
    assert!(ekle(c, &json!({"dosya": dosya, "zaman": "2999-01-01T10:00", "metin": "x"}), hesap).is_err());
    assert!(ekle(c, &json!({"dosya": -1, "zaman": "2026-11-30T10:00", "metin": "x"}), hesap).is_err());
    // Görüşmeyi yapan boşsa notu yazan; büro kullanıcısının adı yazılırsa kimliği bağlanır.
    ekle(c, &json!({"dosya": dosya, "zaman": "2026-11-29T15:30", "metin": "Ödeme sözü verdi.", "gorusulen": "AHMET YILMAZ (borçlu)"}), hesap).unwrap();
    ekle(c, &json!({"dosya": dosya, "zaman": "2026-11-30T09:05", "metin": "Müvekkile bilgi verildi.", "sekil": "eposta",
                    "gorusulen": "X BANKASI A.Ş.", "gorusen": "Dış Stajyer"}), hesap).unwrap();
    let o = oku(c, dosya, hesap).unwrap();
    let n = o["notlar"].as_array().unwrap();
    assert_eq!(n.len(), 2, "{o}");
    assert_eq!(n[0]["zaman"], "30.11.2026 09:05");
    assert_eq!(n[0]["sekil"], "eposta");
    assert_eq!(n[0]["gorusen"], "Dış Stajyer");
    assert_eq!(n[1]["gorusen"], ben_ad.as_str());
    assert_eq!(n[1]["yazan"], ben_ad.as_str());
    assert_eq!(n[1]["sekil"], "telefon");
    let bagli: Option<i64> = c
        .query_one("SELECT gorusen_id FROM iletisim_notu WHERE gorusen_ad = $1", &[&ben_ad])
        .unwrap()
        .get(0);
    assert!(bagli.is_some());
    // Oturumsuz istek: not yine eklenir, yazan boş kalır.
    ekle(c, &json!({"dosya": dosya, "zaman": "2026-11-28T11:00", "metin": "Yerelden."}), None).unwrap();
    assert_eq!(oku(c, dosya, None).unwrap()["ben"], Value::Null);

    // 4. aşama: ödeme sözü (ayrı iş, "Ödeme Sözü" etiketi, son günü söz günü) ve nottan iş. Hatalıysa not da yazılmaz.
    let once: i64 = c.query_one("SELECT count(*) FROM iletisim_notu", &[]).unwrap().get(0);
    assert!(ekle(c, &json!({"dosya": dosya, "zaman": "2026-11-30T10:00", "metin": "Söz", "odeme": {"tarih": "2026-12-05", "tutar": "abc"}}), hesap).is_err());
    assert!(ekle(c, &json!({"dosya": dosya, "zaman": "2026-11-30T10:00", "metin": "Söz", "odeme": {"tutar": "100"}}), hesap).is_err());
    assert!(ekle(c, &json!({"dosya": dosya, "zaman": "2026-11-30T10:00", "metin": "İş", "is": {"baslik": "Ara"}}), hesap).is_err(), "son gün yok");
    let sonra: i64 = c.query_one("SELECT count(*) FROM iletisim_notu", &[]).unwrap().get(0);
    assert_eq!(once, sonra, "hatalı istekte not yazılmaz");
    let r = ekle(c, &json!({"dosya": dosya, "zaman": "2026-11-30T10:15", "metin": "5 Aralık'ta ödeyecek.", "gorusulen": "AHMET YILMAZ (Borçlu)",
                            "odeme": {"tarih": "2026-12-05", "tutar": "12.500,5"},
                            "is": {"baslik": "Borçlu aranacak", "son_tarih": "2026-12-08"}}), hesap).unwrap();
    let og = r["odeme_gorev"].as_i64().expect("ödeme sözü işi");
    let ig = r["gorev"].as_i64().expect("nottan iş");
    let s = c
        .query_one("SELECT baslik, son_tarih::text, konu, dosya_id, (SELECT count(*) FROM gorev_etiket ge JOIN etiket e ON e.id = ge.etiket_id
                            WHERE ge.gorev_id = g.id AND e.anahtar = 'is-odeme-sozu') FROM gorev g WHERE id = $1", &[&og])
        .unwrap();
    assert_eq!(s.get::<_, String>(0), "Ödeme sözü: 12.500,50 TL – AHMET YILMAZ (Borçlu)");
    assert_eq!(s.get::<_, String>(1), "2026-12-05");
    assert_eq!(s.get::<_, String>(2), "odeme_sozu");
    assert_eq!(s.get::<_, Option<i64>>(3), Some(dosya));
    assert_eq!(s.get::<_, i64>(4), 1, "Ödeme Sözü etiketi");
    let konu: String = c.query_one("SELECT konu FROM gorev WHERE id = $1", &[&ig]).unwrap().get(0);
    assert_eq!(konu, "iletisim");
    let o = oku(c, dosya, hesap).unwrap();
    let n0 = &o["notlar"][0];
    assert_eq!(n0["odeme"]["tarih"], "05.12.2026", "{n0}");
    assert_eq!(n0["odeme"]["tutar"], 12500.5);
    assert_eq!(n0["odeme"]["durum"], "acik");
    assert_eq!(n0["is"]["baslik"], "Borçlu aranacak");

    // 12.12.2026: görüşülen numara notta saklanır ve görüşülen tarafa kendiliğinden eklenir (bir kez).
    let bag: i64 = c
        .query_one("SELECT dt.id FROM dosya_taraf dt JOIN taraf t ON t.id = dt.taraf_id WHERE dt.dosya_id = $1 AND dt.rol = 'borclu' ORDER BY dt.id LIMIT 1", &[&dosya])
        .unwrap()
        .get(0);
    assert!(ekle(c, &json!({"dosya": dosya, "zaman": "2026-11-30T11:00", "metin": "x", "telefon": "12ab"}), hesap).is_err(), "bozuk numara");
    let r = ekle(c, &json!({"dosya": dosya, "zaman": "2026-11-30T11:00", "metin": "Aradım, açmadı.", "telefon": "+90 532 123 45 67", "taraf_bag": bag}), hesap).unwrap();
    assert_eq!(r["telefon_eklendi"], true);
    let r = ekle(c, &json!({"dosya": dosya, "zaman": "2026-11-30T11:30", "metin": "Tekrar aradım.", "telefon": "05321234567", "taraf_bag": bag}), hesap).unwrap();
    assert_eq!(r["telefon_eklendi"], false, "aynı numara ikinci kez eklenmez");
    // Başka dosyanın tarafı verilirse numara notta kalır, tarafa eklenmez.
    let r = ekle(c, &json!({"dosya": dosya, "zaman": "2026-11-30T11:40", "metin": "Yanlış bağ.", "telefon": "0532 999 88 77", "taraf_bag": -5}), hesap).unwrap();
    assert_eq!(r["telefon_eklendi"], false);
    assert_eq!(oku(c, dosya, hesap).unwrap()["notlar"][0]["telefon"], "0532 999 88 77");
    let tel = crate::taraf_telefon::dosya_telefonlari(c, dosya).unwrap();
    let liste = &tel[&bag];
    assert_eq!(liste.len(), 1, "{liste:?}");
    assert_eq!((&liste[0]["metin"], &liste[0]["kaynak"], &liste[0]["ekleyen"]), (&json!("0532 123 45 67"), &json!("gorusme"), &json!(ben_ad.as_str())));
    // Elle ekleme: açıklama boşsa yazılır; ulaşılamıyor işareti konur ve kaldırılır.
    let r = crate::taraf_telefon::ekle(c, bag, "0532 123 45 67", "Cep", "elle", "x").unwrap();
    assert_eq!(r["yeni"], false);
    let id = r["id"].as_i64().unwrap();
    crate::taraf_telefon::ekle(c, bag, "0312 444 55 66", "İş", "elle", "x").unwrap();
    crate::taraf_telefon::durum(c, id, true, "Patron").unwrap();
    let tel = crate::taraf_telefon::dosya_telefonlari(c, dosya).unwrap();
    let liste = &tel[&bag];
    assert_eq!(liste.len(), 2);
    assert_eq!(liste[0]["aciklama"], "İş", "ulaşılabilen önce");
    assert_eq!((&liste[1]["aciklama"], &liste[1]["isaretleyen"]), (&json!("Cep"), &json!("Patron")));
    assert!(liste[1]["ulasilamiyor"].is_string());
    crate::taraf_telefon::durum(c, id, false, "Patron").unwrap();
    assert!(crate::taraf_telefon::dosya_telefonlari(c, dosya).unwrap()[&bag].iter().all(|t| t["ulasilamiyor"].is_null()));
    assert!(crate::taraf_telefon::durum(c, -1, true, "x").is_err());

    assert_eq!(tutar_coz(&json!("5.000")), Some(5000.0));
    assert_eq!(tutar_coz(&json!("5000.25")), Some(5000.25));
    assert_eq!(tutar_coz(&json!(" 1.234.567,8 TL")), Some(1234567.8));
    assert_eq!(para_metni(1234567.8), "1.234.567,80 TL");
    assert_eq!(para_metni(5.0), "5,00 TL");
}
