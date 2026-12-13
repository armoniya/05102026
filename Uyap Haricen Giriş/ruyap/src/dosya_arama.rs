//! Ana sayfadan veritabanında dosya arama (1.12.2026): yargı birimi seçilmeden yazılan dosya numarası ve / veya taraf
//! adı, büro veritabanındaki BÜTÜN dosyalarda (her yargı türü, açık ve kapalı) aranır. UYAP'a istek atmaz.
//!
//!   GET  dosya_ara  ?q=  — "2026/1234", "ahmet yılmaz", "2024/9001 gezer" ya da yapıştırılan "İzmir 10. İcra Dairesi 2024/9001"
//!
//! Kurallar: numara varsa yıl + sıra eşleşir; yazılan her kelime dosyanın taraf adlarında ya da mahkeme adında geçmeli
//! (Türkçe harf / büyük-küçük farkı yok). Numara yoksa en az bir kelime bir taraf adında geçmeli (yalnız "icra" yazınca
//! bütün icra dosyaları gelmesin). Taraf adı yalnız taraf bilgisi UYAP'tan alınmış dosyalarda vardır; öteki dosyalar
//! numarayla bulunur. En çok `EN_COK` sonuç; açıklar önce, sonra yeniden eskiye.

use crate::icra_api::{ad_sql, uyap_karti};
use crate::icra_tebligat::tr_kucuk;
use postgres::GenericClient;
use serde_json::{json, Value};
use std::collections::HashMap;

pub const EN_COK: usize = 200;

/// SQL'de Türkçe harfleri ASCII küçük harfe indirir (veritabanının yerel ayarından bağımsız; `tr_kucuk` ile aynı sonuç).
fn norm(x: &str) -> String {
    format!("lower(translate({x}, 'İIıŞşĞğÜüÖöÇç', 'iiissgguuoocc'))")
}

/// Aranan metin → (yıl, sıra) ve kelimeler (harf / rakam dizileri, `tr_kucuk`).
fn ayristir(q: &str) -> (Option<(i32, i32)>, Vec<String>) {
    let re = regex::Regex::new(r"(\d{4})\s*/\s*(\d{1,8})").expect("desen");
    let mut no = None;
    let mut kalan = q.to_string();
    if let Some(m) = re.captures(q) {
        if let (Ok(y), Ok(s)) = (m[1].parse::<i32>(), m[2].parse::<i32>()) {
            no = Some((y, s));
        }
        kalan = q.replacen(&m[0], " ", 1);
    }
    let kelimeler: Vec<String> = tr_kucuk(&kalan)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|k| !k.is_empty())
        .take(8)
        .map(str::to_string)
        .collect();
    (no, kelimeler)
}

pub fn rol_etiketi(kod: &str) -> String {
    if let Some(r) = crate::icra_veri::Rol::coz(kod) {
        return r.etiket().to_string();
    }
    match kod {
        "araci kisi kurum" => "Aracı Kişi / Kurum".into(),
        "diger haciz/rehin alacaklisi" => "Diğer Haciz / Rehin Alacaklısı".into(),
        "sikayet eden" => "Şikayet Eden".into(),
        "supheli" => "Şüpheli".into(),
        "mudahil" => "Müdahil".into(),
        _ => {
            let mut c = kod.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }
    }
}

fn yargi_adi(kod: i16, tur: &str) -> String {
    match kod {
        0 => "Ceza".into(),
        1 => "Hukuk".into(),
        2 => "İcra".into(),
        _ if !tur.trim().is_empty() => tur.trim().to_string(),
        _ => "Diğer".into(),
    }
}

pub fn ara<C: GenericClient>(c: &mut C, q: &str) -> Result<Value, String> {
    let hata = |e: postgres::Error| format!("veritabanı: {e}");
    let (no, kelimeler) = ayristir(q);
    if no.is_none() && kelimeler.iter().map(|k| k.chars().count()).sum::<usize>() < 3 {
        return Err("Dosya numarasını (2026/1234) ya da en az 3 harfli bir taraf adı yazın.".into());
    }
    let (yil, sira) = (no.map(|x| x.0), no.map(|x| x.1));
    // Taraf adları dosya başına tek metin; numara verilmişse yalnız o numaralı dosyalarınki hesaplanır.
    let sql = format!(
        "WITH td AS (
            SELECT dt.dosya_id, string_agg({ad_n}, ' ') AS ad FROM dosya_taraf dt JOIN taraf t ON t.id = dt.taraf_id
             WHERE $1::int IS NULL OR dt.dosya_id IN (SELECT id FROM dosya WHERE yil = $1 AND sira_no = $2)
             GROUP BY dt.dosya_id)
         SELECT d.id FROM dosya d JOIN birim b ON b.id = d.birim_id LEFT JOIN td ON td.dosya_id = d.id
          WHERE ($1::int IS NULL OR (d.yil = $1 AND d.sira_no = $2))
            AND NOT EXISTS (SELECT 1 FROM unnest($3::text[]) w WHERE (COALESCE(td.ad, '') || ' ' || {birim_n}) NOT LIKE '%' || w || '%')
            AND ($1::int IS NOT NULL OR EXISTS (SELECT 1 FROM unnest($3::text[]) w WHERE td.ad LIKE '%' || w || '%'))
          ORDER BY (d.durum_kod = 0) DESC, d.yil DESC, d.sira_no DESC, d.id DESC
          LIMIT {sinir}",
        ad_n = norm(&ad_sql("t")),
        birim_n = norm("b.ad"),
        sinir = EN_COK + 1
    );
    let mut idler: Vec<i64> = c.query(&sql, &[&yil, &sira, &kelimeler]).map_err(hata)?.iter().map(|s| s.get(0)).collect();
    let fazla = idler.len() > EN_COK;
    idler.truncate(EN_COK);

    // Taraflar (UYAP'taki sırayla) ve vekilleri.
    let mut taraflar: HashMap<i64, Vec<Value>> = HashMap::new();
    let tsql = format!(
        "SELECT dt.dosya_id, dt.rol, {ad},
                COALESCE((SELECT array_agg(btrim(v.ad || ' ' || v.soyad) ORDER BY v.id) FROM dosya_taraf_vekiller dv
                           JOIN vekil v ON v.id = dv.vekil_id WHERE dv.dosyataraf_id = dt.id), '{{}}'),
                dt.uyapta_gorulmedi IS NOT NULL
           FROM dosya_taraf dt JOIN taraf t ON t.id = dt.taraf_id WHERE dt.dosya_id = ANY($1) ORDER BY dt.dosya_id, dt.sira, dt.id",
        ad = ad_sql("t")
    );
    for s in c.query(&tsql, &[&idler]).map_err(hata)? {
        let rol: String = s.get(1);
        taraflar.entry(s.get(0)).or_default().push(json!({
            "rol": rol_etiketi(&rol), "ad": s.get::<_, String>(2), "vekiller": s.get::<_, Vec<String>>(3), "eski": s.get::<_, bool>(4),
        }));
    }
    let dsql = "SELECT d.id, d.yargi_turu, d.dosya_no, d.durum_kod, d.durum, d.tur, b.ad, COALESCE(yb.ad, ''), b.birim_id, b.turu3, d.tur_kod
                  FROM dosya d JOIN birim b ON b.id = d.birim_id
                  LEFT JOIN yargi_birimi yb ON yb.yargi_turu = d.yargi_turu AND yb.kod = b.turu2
                 WHERE d.id = ANY($1)";
    let mut satirlar: HashMap<i64, Value> = HashMap::new();
    for s in c.query(dsql, &[&idler]).map_err(hata)? {
        let id: i64 = s.get(0);
        let yargi: i16 = s.get(1);
        let (dosya_no, durum_kod, durum, tur, mahkeme): (String, i32, String, String, String) = (s.get(2), s.get(3), s.get(4), s.get(5), s.get(6));
        let t = taraflar.remove(&id).unwrap_or_default();
        satirlar.insert(id, json!({
            "id": id, "yargi": yargi_adi(yargi, &tur), "icra": yargi == 2, "birim": s.get::<_, String>(7), "mahkeme": mahkeme,
            "dosya_no": dosya_no, "acik": durum_kod == 0, "durum": if durum.trim().is_empty() { if durum_kod == 0 { "Açık".into() } else { "Kapalı".into() } } else { durum.clone() },
            "tur": tur, "taraf_bilgisi": !t.is_empty(), "taraflar": t,
            "uyap": uyap_karti(&s.get::<_, String>(8), &mahkeme, &dosya_no, s.get(10), &tur, &s.get::<_, String>(9), &durum, durum_kod),
        }));
    }
    let sonuclar: Vec<Value> = idler.iter().filter_map(|id| satirlar.remove(id)).collect();
    Ok(json!({"sonuclar": sonuclar, "fazla": fazla, "no": no.map(|x| format!("{}/{}", x.0, x.1)), "kelimeler": kelimeler}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ayristirma() {
        assert_eq!(ayristir("2026/1234"), (Some((2026, 1234)), vec![]));
        assert_eq!(ayristir("İzmir 10. İcra Dairesi 2024 / 9001"), (Some((2024, 9001)), vec!["izmir".into(), "10".into(), "icra".into(), "dairesi".into()]));
        assert_eq!(ayristir("ŞÜKRÜ Çağlar"), (None, vec!["sukru".to_string(), "caglar".to_string()]));
        assert_eq!(rol_etiketi("borclu"), "Borçlu");
        assert_eq!(rol_etiketi("araci kisi kurum"), "Aracı Kişi / Kurum");
        assert_eq!(rol_etiketi("bilinmeyen rol"), "Bilinmeyen rol");
    }
}
