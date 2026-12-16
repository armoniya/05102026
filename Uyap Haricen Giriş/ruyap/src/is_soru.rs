//! Soru sorarak onaya sunma (12.12.2026; şema 0052).
//!
//! Kullanıcı: "patronuma iş listesinden ya da bir dosyanın içinden iş atayarak bazı sorular sormak istiyorum … menüden
//! onaya sun seçeneği olsun … Bu sorulara onay veren kişi yanıt yazabilsin … iş listesinde onay bekleyenler alt sekmesi
//! gibi sorularım/cevaplarım kısmı olsun."
//!
//! Onay işi bugünkü onay işidir: sorumlusu soran, onaylayıcısı seçilen yönetici, durumu `onayda`. Sorular
//! `gorev_soru`da; yönetici yanıtlarını kaydeder (kısmen de olur), sonra işi bugünkü "Onayla" / "Geri gönder" ile
//! kapatır. Kullanıcı kararları: yalnız yöneticilere sorulur; onay için bütün soruların yanıtlanması gerekmez (ekran
//! uyarır). Soran yanıtı görünce (`gorev_ayrinti`) `goruldu` yazılır; görülmemiş yanıt İş Listesi'nde uyarı ve rozettir.
//!
//! Uçlar (`is_api`): `POST onaya_sun {baslik, aciklama, onaylayici, sorular: [..], son_tarih?, dosya_id?, birim_adi?,
//! dosya_no?}` → `{id}` · `POST soru_yanitla {gorev, yanitlar: [{id, cevap}]}` · `GET sorular?yon=sorduklarim|bana`.
//! UYAP'a istek gitmez.

use chrono::NaiveDate;
use postgres::GenericClient;
use serde_json::{json, Value};

use crate::is_veri::{self as iv, Kisi};

fn hata(e: postgres::Error) -> String {
    match e.as_db_error() {
        Some(d) => format!("veritabanı: {}", d.message()),
        None => format!("veritabanı: {e}"),
    }
}

/// Bir onay işindeki en çok soru sayısı.
pub const EN_COK_SORU: usize = 20;

/// Yeni onay işi açar, soruları yazar ve onaya gönderir. İşin kimliğini döner.
pub fn onaya_sun<C: GenericClient>(c: &mut C, k: &Kisi, g: &Value, bugun: NaiveDate) -> Result<i64, String> {
    let baslik: String = g["baslik"].as_str().unwrap_or("").trim().chars().take(300).collect();
    if baslik.is_empty() {
        return Err("Konuyu yazın.".into());
    }
    let aciklama = g["aciklama"].as_str().unwrap_or("").trim().to_string();
    if aciklama.chars().count() > 20_000 {
        return Err("Açıklama çok uzun (en çok 20.000 karakter).".into());
    }
    let sorular: Vec<String> = g["sorular"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    if sorular.len() > EN_COK_SORU {
        return Err(format!("En çok {EN_COK_SORU} soru sorulabilir."));
    }
    if let Some(s) = sorular.iter().find(|s| s.chars().count() > 2000) {
        return Err(format!("Soru çok uzun (en çok 2.000 karakter): {}…", s.chars().take(40).collect::<String>()));
    }
    let onaylayici = g["onaylayici"].as_i64().ok_or("Onaylayacak yöneticiyi seçin.")?;
    if onaylayici == k.id {
        return Err("Kendinize onaya sunamazsınız; başka bir yönetici seçin.".into());
    }
    let yonetici: bool = c
        .query_opt("SELECT rol = 'yonetici' FROM kullanici WHERE id = $1 AND aktif", &[&onaylayici])
        .map_err(hata)?
        .map(|r| r.get(0))
        .ok_or("Seçilen kişi büroda bulunamadı.")?;
    if !yonetici {
        return Err("Yalnız yönetici görevindeki kişilere onaya sunulabilir.".into());
    }
    let son_tarih = iv::tarih_coz(g["son_tarih"].as_str().unwrap_or(""))?.unwrap_or(bugun);
    let dosya_id = g["dosya_id"].as_i64();
    if let Some(d) = dosya_id {
        let var: bool = c.query_one("SELECT EXISTS (SELECT 1 FROM dosya WHERE id = $1)", &[&d]).map_err(hata)?.get(0);
        if !var {
            return Err("Dosya bulunamadı.".into());
        }
    }
    let mut tx = c.transaction().map_err(hata)?;
    let y = iv::YeniGorev {
        baslik,
        aciklama,
        onay_gerekir: true,
        sorumlu_id: Some(k.id),
        son_tarih: Some(son_tarih),
        dosya_id,
        onaylayicilar: vec![onaylayici],
        ..Default::default()
    };
    let id = iv::gorev_ac(&mut tx, Some(k), &y, bugun)?;
    for (i, s) in sorular.iter().enumerate() {
        tx.execute("INSERT INTO gorev_soru (gorev_id, sira, soru) VALUES ($1, $2, $3)", &[&id, &(i as i16), s]).map_err(hata)?;
    }
    iv::durum_degistir(&mut tx, k, id, "onayda", "", "", bugun)?;
    tx.commit().map_err(hata)?;
    Ok(id)
}

/// Onaylayıcının yanıtları. Boş yanıt yanıtı siler. Soran kendi sorusunu yanıtlayamaz.
pub fn yanitla<C: GenericClient>(c: &mut C, k: &Kisi, gorev: i64, yanitlar: &[Value]) -> Result<Value, String> {
    let oz = iv::gorev_ozu(c, gorev)?.ok_or("İş bulunamadı.")?;
    let yt = iv::yetki(c, &oz, k)?;
    if !yt.onaylayabilir || oz.olusturan_id == Some(k.id) {
        return Err("Bu soruları yanıtlama yetkiniz yok.".into());
    }
    if oz.durum == "iptal" {
        return Err("İptal edilmiş işin soruları yanıtlanamaz.".into());
    }
    let ad: String = c
        .query_one("SELECT coalesce(nullif(ad, ''), hesap_adi) FROM kullanici WHERE id = $1", &[&k.id])
        .map_err(hata)?
        .get(0);
    let mut tx = c.transaction().map_err(hata)?;
    let mut degisen = 0;
    for y in yanitlar {
        let id = y["id"].as_i64().ok_or("Soru kimliği geçersiz.")?;
        let cevap = y["cevap"].as_str().unwrap_or("").trim().to_string();
        if cevap.chars().count() > 10_000 {
            return Err("Yanıt çok uzun (en çok 10.000 karakter).".into());
        }
        // Yalnız değişen yanıt yazılır; soran yeni yanıtı yeniden "görülmedi" olarak alır.
        degisen += tx
            .execute(
                "UPDATE gorev_soru SET cevap = $3::text,
                        cevaplayan_id = CASE WHEN $3::text = '' THEN NULL ELSE $4::bigint END,
                        cevaplayan_ad = CASE WHEN $3::text = '' THEN '' ELSE $5::text END,
                        cevap_zamani  = CASE WHEN $3::text = '' THEN NULL ELSE now() END,
                        goruldu = NULL
                  WHERE id = $1 AND gorev_id = $2 AND cevap IS DISTINCT FROM $3::text",
                &[&id, &gorev, &cevap, &k.id, &ad],
            )
            .map_err(hata)?;
    }
    if degisen > 0 {
        iv::olay_yaz(&mut tx, Some(gorev), Some(k.id), "yanit", json!({"sayi": degisen}))?;
    }
    tx.commit().map_err(hata)?;
    Ok(json!({"degisen": degisen}))
}

/// İşin soruları (ayrıntı ve rapor için).
pub fn gorev_sorulari<C: GenericClient>(c: &mut C, gorev: i64) -> Result<Vec<Value>, String> {
    Ok(c
        .query(
            "SELECT id, soru, cevap, cevaplayan_ad, to_char(cevap_zamani, 'DD.MM.YYYY HH24:MI'), goruldu IS NOT NULL
               FROM gorev_soru WHERE gorev_id = $1 ORDER BY sira, id",
            &[&gorev],
        )
        .map_err(hata)?
        .iter()
        .map(|r| {
            json!({"id": r.get::<_, i64>(0), "soru": r.get::<_, String>(1), "cevap": r.get::<_, String>(2),
                   "cevaplayan": r.get::<_, String>(3), "zaman": r.get::<_, Option<String>>(4), "goruldu": r.get::<_, bool>(5)})
        })
        .collect())
}

/// Soran işi açınca yanıtları görmüş sayılır.
pub fn goruldu_yaz<C: GenericClient>(c: &mut C, k: &Kisi, gorev: i64) -> Result<(), String> {
    c.execute(
        "UPDATE gorev_soru s SET goruldu = now() FROM gorev g
          WHERE s.gorev_id = $1 AND g.id = s.gorev_id AND g.olusturan_id = $2 AND s.cevap <> '' AND s.goruldu IS NULL",
        &[&gorev, &k.id],
    )
    .map_err(hata)?;
    Ok(())
}

/// "Sorular ve yanıtlar" sekmesi. `yon`: "sorduklarim" (kişinin sorduğu) ya da "bana" (kişiye sorulan).
pub fn liste<C: GenericClient>(c: &mut C, k: &Kisi, yon: &str) -> Result<Vec<Value>, String> {
    let kosul = if yon == "bana" {
        "g.olusturan_id IS DISTINCT FROM $1 AND EXISTS (SELECT 1 FROM gorev_kisi gk WHERE gk.gorev_id = g.id AND gk.kullanici_id = $1 AND gk.rol = 'onaylayici')"
    } else {
        "g.olusturan_id = $1"
    };
    let sql = format!(
        "SELECT g.id, g.baslik, g.durum, coalesce(g.dosya_no, ''), coalesce(g.birim_adi, ''), g.dosya_id,
                to_char(g.olusturulma, 'DD.MM.YYYY HH24:MI'), g.olusturulma::text,
                coalesce((SELECT string_agg(coalesce(nullif(u.ad, ''), u.hesap_adi), ', ' ORDER BY u.ad) FROM gorev_kisi gk
                           JOIN kullanici u ON u.id = gk.kullanici_id WHERE gk.gorev_id = g.id AND gk.rol = 'onaylayici'), ''),
                coalesce(nullif(o.ad, ''), o.hesap_adi, ''),
                count(s.id), count(s.id) FILTER (WHERE s.cevap <> ''),
                count(s.id) FILTER (WHERE s.cevap <> '' AND s.goruldu IS NULL),
                to_char(max(s.cevap_zamani), 'DD.MM.YYYY HH24:MI'),
                CASE WHEN g.dosya_id IS NULL THEN '' ELSE dosya_taraf_adlari(g.dosya_id, 'alacakli') END,
                CASE WHEN g.dosya_id IS NULL THEN '' ELSE dosya_taraf_adlari(g.dosya_id, 'borclu') END
           FROM gorev g JOIN gorev_soru s ON s.gorev_id = g.id
           LEFT JOIN kullanici o ON o.id = g.olusturan_id
          WHERE {kosul}
          GROUP BY g.id, o.ad, o.hesap_adi
          ORDER BY (g.durum = 'onayda') DESC, g.olusturulma DESC
          LIMIT 300"
    );
    Ok(c
        .query(&sql, &[&k.id])
        .map_err(hata)?
        .iter()
        .map(|r| {
            json!({
                "id": r.get::<_, i64>(0), "baslik": r.get::<_, String>(1), "durum": r.get::<_, String>(2),
                "durum_etiket": iv::etiket(iv::DURUMLAR, &r.get::<_, String>(2)),
                "dosya_no": r.get::<_, String>(3), "birim_adi": r.get::<_, String>(4), "dosya_id": r.get::<_, Option<i64>>(5),
                "zaman": r.get::<_, String>(6), "sira": r.get::<_, String>(7), "onaylayan": r.get::<_, String>(8),
                "soran": r.get::<_, String>(9), "soru": r.get::<_, i64>(10), "yanit": r.get::<_, i64>(11),
                "yeni": r.get::<_, i64>(12), "son_yanit": r.get::<_, Option<String>>(13),
                "alacakli": r.get::<_, String>(14), "borclu": r.get::<_, String>(15),
            })
        })
        .collect())
}

/// Soranın görmediği yanıtlar (özet: rozet ve uyarı). `(sayı, [{id, baslik, cevaplayan, olay}])`; `olay` uyarının
/// tekrarlanmaması için (yeni yanıt = yeni anahtar).
pub fn yeni_yanitlar<C: GenericClient>(c: &mut C, k: &Kisi) -> Result<(i64, Vec<Value>), String> {
    let satirlar = c
        .query(
            "SELECT g.id, g.baslik, string_agg(DISTINCT s.cevaplayan_ad, ', '), count(*), max(s.id) * 1000 + count(*),
                    (sum(count(*)) OVER ())::bigint
               FROM gorev_soru s JOIN gorev g ON g.id = s.gorev_id
              WHERE g.olusturan_id = $1 AND s.cevap <> '' AND s.goruldu IS NULL
              GROUP BY g.id ORDER BY max(s.cevap_zamani) DESC LIMIT 5",
            &[&k.id],
        )
        .map_err(hata)?;
    let toplam = satirlar.first().map(|r| r.get::<_, i64>(5)).unwrap_or(0);
    let liste = satirlar
        .iter()
        .map(|r| {
            json!({"id": r.get::<_, i64>(0), "baslik": r.get::<_, String>(1), "cevaplayan": r.get::<_, Option<String>>(2),
                   "sayi": r.get::<_, i64>(3), "olay": r.get::<_, i64>(4)})
        })
        .collect();
    Ok((toplam, liste))
}

/// Gerçek veritabanı üzerinde senaryo (`veritabani::tests::uctan_uca`).
#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client) {
    let bugun = NaiveDate::from_ymd_opt(2026, 12, 12).unwrap();
    let yon = iv::kullanici_esitle(c, "soru-patron@buro", "Patron Soru", true, true).unwrap();
    let uye = iv::kullanici_esitle(c, "soru-uye@buro", "Üye Soru", false, true).unwrap();
    let diger = iv::kullanici_esitle(c, "soru-diger@buro", "Diğer Üye", false, true).unwrap();
    let ky = Kisi { id: yon, yonetici: true };
    let ku = Kisi { id: uye, yonetici: false };
    let kd = Kisi { id: diger, yonetici: false };
    let govde = |onaylayici: i64, sorular: Value| {
        json!({"baslik": "Haciz için onay", "aciklama": "Borçlunun aracına haciz konacak.", "onaylayici": onaylayici, "sorular": sorular})
    };
    // Yönetici olmayan kişiye, kendine, konusuz ve çok soruyla sunulamaz.
    assert!(onaya_sun(c, &ku, &govde(diger, json!(["?"])), bugun).is_err(), "yönetici değil");
    assert!(onaya_sun(c, &ky, &govde(yon, json!(["?"])), bugun).is_err(), "kendine");
    assert!(onaya_sun(c, &ku, &json!({"baslik": " ", "onaylayici": yon}), bugun).is_err(), "konusuz");
    let cok: Vec<String> = (0..=EN_COK_SORU).map(|i| format!("Soru {i}?")).collect();
    assert!(onaya_sun(c, &ku, &govde(yon, json!(cok)), bugun).is_err(), "çok soru");
    let id = onaya_sun(c, &ku, &govde(yon, json!(["Haciz konsun mu?", "  ", "Masrafı kim öder?"])), bugun).unwrap();
    let oz = iv::gorev_ozu(c, id).unwrap().unwrap();
    assert_eq!((oz.durum.as_str(), oz.onay_gerekir, oz.sorumlu_id), ("onayda", true, Some(uye)));
    let s = gorev_sorulari(c, id).unwrap();
    assert_eq!(s.len(), 2, "boş soru atlanır");
    assert_eq!(s[1]["soru"], "Masrafı kim öder?");
    // Onay bekleyenler (yönetici) ve sekme listeleri.
    let onaylar = iv::gorevler(c, &ky, &iv::Suzgec { gorunum: "onay".into(), sinir: 300, ..Default::default() }, bugun).unwrap();
    assert!(onaylar.iter().any(|g| g["id"] == id));
    let l = liste(c, &ku, "sorduklarim").unwrap();
    assert_eq!((l.len(), &l[0]["soru"], &l[0]["yanit"], &l[0]["onaylayan"]), (1, &json!(2), &json!(0), &json!("Patron Soru")));
    assert_eq!(liste(c, &ky, "bana").unwrap().len(), 1);
    assert!(liste(c, &ky, "sorduklarim").unwrap().is_empty());
    // Soran ve yetkisiz kişi yanıtlayamaz; yönetici kısmen yanıtlar.
    let s0 = s[0]["id"].as_i64().unwrap();
    let s1 = s[1]["id"].as_i64().unwrap();
    assert!(yanitla(c, &ku, id, &[json!({"id": s0, "cevap": "Evet"})]).is_err(), "soran");
    assert!(yanitla(c, &kd, id, &[json!({"id": s0, "cevap": "Evet"})]).is_err(), "yetkisiz");
    assert_eq!(yanitla(c, &ky, id, &[json!({"id": s0, "cevap": "Evet, konsun."}), json!({"id": s1, "cevap": ""})]).unwrap()["degisen"], 1);
    assert_eq!(yanitla(c, &ky, id, &[json!({"id": s0, "cevap": "Evet, konsun."})]).unwrap()["degisen"], 0, "değişmeyen yazılmaz");
    // Soran yeni yanıtı özetten görür; işi açınca görülmüş sayılır.
    let (n, y) = yeni_yanitlar(c, &ku).unwrap();
    assert_eq!((n, &y[0]["id"], &y[0]["cevaplayan"]), (1, &json!(id), &json!("Patron Soru")));
    assert_eq!(liste(c, &ku, "sorduklarim").unwrap()[0]["yeni"], 1);
    // Yönetici işi açınca soranın yanıtı görülmüş sayılmaz.
    let v = iv::gorev_ayrinti(c, &ky, id, bugun).unwrap().unwrap();
    assert_eq!(v["sorular"][0]["cevap"], "Evet, konsun.");
    assert_eq!(yeni_yanitlar(c, &ku).unwrap().0, 1);
    iv::gorev_ayrinti(c, &ku, id, bugun).unwrap().unwrap();
    assert_eq!(yeni_yanitlar(c, &ku).unwrap().0, 0);
    // Yanıt değişirse yeniden yeni sayılır; onaylanınca iş tamamlanır.
    yanitla(c, &ky, id, &[json!({"id": s0, "cevap": "Evet, ama önce sorgu."}), json!({"id": s1, "cevap": "Müvekkil."})]).unwrap();
    assert_eq!(yeni_yanitlar(c, &ku).unwrap().0, 2);
    assert_eq!(iv::durum_degistir(c, &ky, id, "tamamla", "", "", bugun).unwrap().durum, "tamamlandi");
    let l = liste(c, &ku, "sorduklarim").unwrap();
    assert_eq!((&l[0]["durum"], &l[0]["yanit"], &l[0]["yeni"]), (&json!("tamamlandi"), &json!(2), &json!(2)));

    // Yönetici başka yöneticiye sorarsa kendi sorusu onun "onayımı bekleyen" sayısına ve listesine girmez
    // (15.12.2026: soran yöneticiye kendi sorusu için "Onay bekliyor" uyarısı geliyordu); yanıtlayacak olanınkine girer.
    let yon2 = iv::kullanici_esitle(c, "soru-ortak@buro", "Ortak Yönetici", true, true).unwrap();
    let ky2 = Kisi { id: yon2, yonetici: true };
    let onay_sayisi = |c: &mut postgres::Client, k: &Kisi| iv::ozet(c, k, bugun).unwrap()["onay"].as_i64().unwrap();
    let (once_soran, once_yanitlayan) = (onay_sayisi(c, &ky2), onay_sayisi(c, &ky));
    let id2 = onaya_sun(c, &ky2, &govde(yon, json!(["Dava açalım mı?"])), bugun).unwrap();
    assert_eq!((onay_sayisi(c, &ky2), onay_sayisi(c, &ky)), (once_soran, once_yanitlayan + 1));
    let onay_listesi = |c: &mut postgres::Client, k: &Kisi| {
        iv::gorevler(c, k, &iv::Suzgec { gorunum: "onay".into(), sinir: 300, ..Default::default() }, bugun).unwrap()
    };
    assert!(!onay_listesi(c, &ky2).iter().any(|g| g["id"] == id2), "soranın onay listesinde");
    assert!(onay_listesi(c, &ky).iter().any(|g| g["id"] == id2), "yanıtlayanın onay listesinde yok");
    // Sonraki senaryolar onay sayısını mutlak sayar: bekleyen iş bırakılmaz.
    assert_eq!(iv::durum_degistir(c, &ky, id2, "tamamla", "", "", bugun).unwrap().durum, "tamamlandi");
}
